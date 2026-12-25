#!/usr/bin/env bash
set -euo pipefail

# Deterministic build script for nsh-android-panel.aar
#
# Usage:
#   ./android/build.sh          Build deterministic nsh-android-panel.aar
#   ./android/build.sh --check  Build, verify byte-reproducibility and verify JNI signatures

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
ANDROID_DIR="$SCRIPT_DIR"
AAR_OUTPUT="$ANDROID_DIR/nsh-android-panel.aar"

ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-/opt/android-sdk}"
BUILD_TOOLS="${BUILD_TOOLS:-$ANDROID_SDK_ROOT/build-tools/35.0.0}"
PLATFORM_DIR="${PLATFORM_DIR:-$ANDROID_SDK_ROOT/platforms/android-34}"
ANDROID_JAR="$PLATFORM_DIR/android.jar"

AAPT2="$BUILD_TOOLS/aapt2"
D8="$BUILD_TOOLS/d8"

CHECK_MODE=0
for arg in "$@"; do
    case "$arg" in
        --check)
            CHECK_MODE=1
            ;;
        --help|-h)
            echo "Usage: $0 [--check]"
            echo "  --check   Verify byte-reproducibility and JNI signatures"
            exit 0
            ;;
        *)
            echo "Unknown argument: $arg" >&2
            exit 1
            ;;
    esac
done

# Verify prerequisites
for tool in javac java javap "$AAPT2" "$D8"; do
    if ! command -v "$tool" >/dev/null 2>&1 && [ ! -x "$tool" ]; then
        echo "Error: Required tool not found: $tool" >&2
        exit 1
    fi
done

if [ ! -f "$ANDROID_JAR" ]; then
    echo "Error: android.jar not found at $ANDROID_JAR" >&2
    exit 1
fi

echo "=== Step 1: Running pure-JDK unit tests ==="
UNIT_TEST_DIR=$(mktemp -d /tmp/nsh_unit_tests.XXXXXX)
trap 'rm -rf "$UNIT_TEST_DIR"' EXIT

javac --release 11 -d "$UNIT_TEST_DIR" \
    "$ANDROID_DIR/src/main/java/io/github/dohex/nsh/panel/PanelSessionRegistry.java" \
    "$ANDROID_DIR/src/main/java/io/github/dohex/nsh/panel/PanelOptionsHelper.java" \
    "$ANDROID_DIR/src/main/java/io/github/dohex/nsh/panel/PanelHandoffQueue.java" \
    "$ANDROID_DIR/tests/io/github/dohex/nsh/panel/PanelSessionRegistryTest.java" \
    "$ANDROID_DIR/tests/io/github/dohex/nsh/panel/PanelOptionsHelperTest.java" \
    "$ANDROID_DIR/tests/io/github/dohex/nsh/panel/PanelParamsHandoffTest.java" \
    "$ANDROID_DIR/tests/io/github/dohex/nsh/panel/PanelExternalIntentTest.java" \
    "$ANDROID_DIR/tests/io/github/dohex/nsh/panel/RunAllTests.java"

java -cp "$UNIT_TEST_DIR" io.github.dohex.nsh.panel.RunAllTests
echo "Pure-JDK unit tests passed cleanly."

# Helper function to assemble AAR deterministically into a given target path
build_aar() {
    local target_aar="$1"
    local work_dir="$2"

    local stub_classes="$work_dir/stub-classes"
    local classes_dir="$work_dir/classes"
    local dex_dir="$work_dir/dex"
    local res_compiled="$work_dir/res.flata"
    local r_txt_out="$work_dir/R.txt"
    local linked_apk="$work_dir/linked.apk"
    local classes_jar="$work_dir/classes.jar"
    local aar_staging="$work_dir/aar-staging"

    mkdir -p "$stub_classes" "$classes_dir" "$dex_dir" "$aar_staging"

    # 1. Compile stubs
    javac --release 11 -cp "$ANDROID_JAR" \
        -d "$stub_classes" \
        "$ANDROID_DIR/compile-stubs/com/longbridge/nsh/NshView.java"

    # 2. Compile main Java sources
    javac --release 11 -cp "$ANDROID_JAR:$stub_classes" \
        -d "$classes_dir" \
        "$ANDROID_DIR/src/main/java/io/github/dohex/nsh/panel/"*.java

    # 3. Validate & compile resources with aapt2
    "$AAPT2" compile "$ANDROID_DIR/res/values/themes.xml" -o "$res_compiled"

    "$AAPT2" link -I "$ANDROID_JAR" \
        --manifest "$ANDROID_DIR/AndroidManifest.xml" \
        --output-text-symbols "$r_txt_out" \
        -o "$linked_apk" \
        "$res_compiled"

    # 4. Verify DEX compatibility with d8 --min-api 26
    "$D8" --min-api 26 \
        --lib "$ANDROID_JAR" \
        --classpath "$stub_classes" \
        --output "$dex_dir" \
        "$classes_dir/io/github/dohex/nsh/panel/"*.class

    if [ ! -f "$dex_dir/classes.dex" ]; then
        echo "Error: d8 did not produce classes.dex" >&2
        exit 1
    fi

    # 5. Assemble classes.jar deterministically
    python3 - <<PYEOF
import zipfile, os

classes_dir = "$classes_dir"
out_jar = "$classes_jar"

entries = []
for root, dirs, files in os.walk(classes_dir):
    for f in sorted(files):
        if f.endswith(".class"):
            full = os.path.join(root, f)
            rel = os.path.relpath(full, classes_dir)
            entries.append((rel, full))

entries.sort(key=lambda x: x[0])

with zipfile.ZipFile(out_jar, 'w', compression=zipfile.ZIP_DEFLATED) as zf:
    for rel_path, full_path in entries:
        with open(full_path, 'rb') as fp:
            data = fp.read()
        zinfo = zipfile.ZipInfo(rel_path, (2026, 1, 1, 0, 0, 0))
        zinfo.external_attr = 0o644 << 16
        zf.writestr(zinfo, data)
PYEOF

    # 6. Stage AAR files
    cp "$ANDROID_DIR/AndroidManifest.xml" "$aar_staging/AndroidManifest.xml"
    cp "$classes_jar" "$aar_staging/classes.jar"
    cp "$ANDROID_DIR/R.txt" "$aar_staging/R.txt"
    mkdir -p "$aar_staging/res/values"
    cp "$ANDROID_DIR/res/values/themes.xml" "$aar_staging/res/values/themes.xml"

    # 7. Assemble AAR archive deterministically
    python3 - <<PYEOF
import zipfile, os

staging_dir = "$aar_staging"
out_aar = "$target_aar"

entries = []
for root, dirs, files in os.walk(staging_dir):
    for f in sorted(files):
        full = os.path.join(root, f)
        rel = os.path.relpath(full, staging_dir)
        entries.append((rel, full))

entries.sort(key=lambda x: x[0])

with zipfile.ZipFile(out_aar, 'w', compression=zipfile.ZIP_DEFLATED) as zf:
    for rel_path, full_path in entries:
        with open(full_path, 'rb') as fp:
            data = fp.read()
        zinfo = zipfile.ZipInfo(rel_path, (2026, 1, 1, 0, 0, 0))
        zinfo.external_attr = 0o644 << 16
        zf.writestr(zinfo, data)
PYEOF
}

echo "=== Step 2: Assembling deterministic AAR ==="
BUILD_WORK1=$(mktemp -d /tmp/nsh_aar_build1.XXXXXX)
build_aar "$AAR_OUTPUT" "$BUILD_WORK1"
SHA1=$(sha256sum "$AAR_OUTPUT" | cut -d' ' -f1)
echo "Built $AAR_OUTPUT (SHA256: $SHA1)"

if [ "$CHECK_MODE" -eq 1 ]; then
    echo "=== Step 3: Verifying byte-reproducibility (--check) ==="
    BUILD_WORK2=$(mktemp -d /tmp/nsh_aar_build2.XXXXXX)
    CHECK_AAR="/tmp/nsh_aar_check_$$.aar"
    build_aar "$CHECK_AAR" "$BUILD_WORK2"
    SHA2=$(sha256sum "$CHECK_AAR" | cut -d' ' -f1)
    rm -f "$CHECK_AAR"
    rm -rf "$BUILD_WORK2"

    if [ "$SHA1" != "$SHA2" ]; then
        echo "Error: AAR build is not byte-reproducible! ($SHA1 vs $SHA2)" >&2
        exit 1
    fi
    echo "Byte-reproducibility verified: exact SHA256 match ($SHA1)."

    echo "=== Step 4: Verifying JNI method signatures (--check) ==="
    # Extract native methods from PanelBridge using javap -s
    JAVAP_OUT=$(javap -s -cp "$BUILD_WORK1/classes" io.github.dohex.nsh.panel.PanelBridge)
    RUST_ANDROID_RS="$PROJECT_ROOT/src/android.rs"

    if [ ! -f "$RUST_ANDROID_RS" ]; then
        echo "Error: Rust Android adapter not found at $RUST_ANDROID_RS" >&2
        exit 1
    fi

    python3 - <<PYEOF
import sys, re

javap_out = """$JAVAP_OUT"""
with open("$RUST_ANDROID_RS", "r") as f:
    rust_content = f.read()

# Pattern for native method in javap:
# public static native void nativeOnPanelCreated(java.lang.String, java.lang.String);
#   descriptor: (Ljava/lang/String;Ljava/lang/String;)V
pattern = re.compile(r'public\s+static\s+native\s+\w+\s+(\w+)\([^)]*\);\s+descriptor:\s+([^\s]+)')
matches = pattern.findall(javap_out)

if not matches:
    print("Error: No native methods found in PanelBridge javap output!", file=sys.stderr)
    sys.exit(1)

for method_name, descriptor in matches:
    expected_symbol = f"Java_io_github_dohex_nsh_panel_PanelBridge_{method_name}"
    if expected_symbol not in rust_content:
        print(f"Error: JNI symbol {expected_symbol} not found in src/android.rs!", file=sys.stderr)
        sys.exit(1)
    print(f"  Verified JNI hook: {expected_symbol} -> {descriptor}")

print("All JNI method signatures verified successfully.")
PYEOF
fi

rm -rf "$BUILD_WORK1"
echo "AAR pipeline completed successfully."
