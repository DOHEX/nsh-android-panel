#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
ANDROID_DIR="$SCRIPT_DIR"
PREBUILT_AAR="$ANDROID_DIR/prebuilt/nsh-android-panel.aar"
RUST_ANDROID_RS="$REPO_ROOT/src/android.rs"

CHECK_MODE=0
if [[ $# -gt 1 ]]; then
  echo "Usage: $0 [--check]" >&2
  exit 2
elif [[ $# -eq 1 ]]; then
  if [[ "$1" == "--check" ]]; then
    CHECK_MODE=1
  else
    echo "Usage: $0 [--check]" >&2
    exit 2
  fi
fi

# --- Locate required host and Android SDK tools ------------------------------

for tool in javac java javap python3; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Missing required tool: $tool" >&2
    exit 1
  fi
done

ANDROID_SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
if [[ ! -d "$ANDROID_SDK" ]]; then
  echo "Android SDK not found at $ANDROID_SDK (set ANDROID_HOME or ANDROID_SDK_ROOT)" >&2
  exit 1
fi

ANDROID_JAR="$(python3 - "$ANDROID_SDK/platforms" <<'PY'
import pathlib, re, sys
root = pathlib.Path(sys.argv[1])
candidates = []
if root.is_dir():
    for entry in root.iterdir():
        jar = entry / "android.jar"
        if jar.is_file():
            m = re.match(r"android-(\d+)(?:\.(\d+))?", entry.name)
            if m:
                candidates.append(((int(m.group(1)), int(m.group(2) or 0)), str(jar)))
if not candidates:
    sys.exit(1)
candidates.sort()
print(candidates[-1][1])
PY
)" || {
  echo "No platforms/android-*/android.jar found under $ANDROID_SDK" >&2
  exit 1
}

BUILD_TOOLS_DIR="$(python3 - "$ANDROID_SDK/build-tools" <<'PY'
import pathlib, re, sys
root = pathlib.Path(sys.argv[1])
candidates = []
if root.is_dir():
    for entry in root.iterdir():
        if (entry / "aapt2").is_file() and (entry / "d8").is_file():
            nums = tuple(int(p) for p in re.findall(r"\d+", entry.name))
            if nums:
                candidates.append((nums, str(entry)))
if not candidates:
    sys.exit(1)
candidates.sort()
print(candidates[-1][1])
PY
)" || {
  echo "No build-tools/* directory with aapt2 and d8 found under $ANDROID_SDK" >&2
  exit 1
}

AAPT2="$BUILD_TOOLS_DIR/aapt2"
D8="$BUILD_TOOLS_DIR/d8"

TMP_ROOT="$(mktemp -d)"
trap 'rm -rf "$TMP_ROOT"' EXIT

# --- Pure-JDK unit tests (no android.jar on classpath) -----------------------

run_pure_jdk_tests() {
  local out_dir="$TMP_ROOT/pure-jdk-tests"
  mkdir -p "$out_dir"

  javac --release 11 -Xlint:all -Werror -d "$out_dir" \
    "$ANDROID_DIR/src/main/java/io/github/dohex/nsh/panel/PanelSessionRegistry.java" \
    "$ANDROID_DIR/src/main/java/io/github/dohex/nsh/panel/PanelOptionsCodec.java" \
    "$ANDROID_DIR/test/io/github/dohex/nsh/panel/"*.java

  java -ea -cp "$out_dir" io.github.dohex.nsh.panel.PanelSessionRegistryTest
  java -ea -cp "$out_dir" io.github.dohex.nsh.panel.PanelOptionsCodecTest
}

# --- Build one deterministic AAR into target_dir -----------------------------

build_aar() {
  local work_dir="$1"
  local out_aar="$2"
  local stubs_dir="$work_dir/stubs-classes"
  local classes_dir="$work_dir/classes"
  local dex_dir="$work_dir/dex"
  local res_zip="$work_dir/res.zip"
  local linked_apk="$work_dir/linked.apk"
  local r_txt="$work_dir/R.txt"
  local classes_jar="$work_dir/classes.jar"

  mkdir -p "$stubs_dir" "$classes_dir" "$dex_dir" "$(dirname "$out_aar")"

  javac --release 11 -classpath "$ANDROID_JAR" -d "$stubs_dir" \
    "$ANDROID_DIR/stubs/com/longbridge/nsh/"*.java

  javac --release 11 -Xlint:all -Werror \
    -classpath "$ANDROID_JAR:$stubs_dir" \
    -d "$classes_dir" \
    "$ANDROID_DIR/src/main/java/io/github/dohex/nsh/panel/"*.java

  # Deterministic classes.jar containing only io/github/dohex/nsh/panel/*.class
  python3 - "$classes_dir" "$classes_jar" <<'PY'
import pathlib, sys, zipfile

classes_dir = pathlib.Path(sys.argv[1])
out_jar = pathlib.Path(sys.argv[2])
FIXED_TIME = (2020, 1, 1, 0, 0, 0)

def write_entry(zf: zipfile.ZipFile, name: str, data: bytes) -> None:
    info = zipfile.ZipInfo(filename=name, date_time=FIXED_TIME)
    info.compress_type = zipfile.ZIP_DEFLATED
    info.create_system = 3  # Unix
    info.external_attr = 0o100644 << 16
    info.extra = b""
    zf.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)

class_files = sorted(
    p for p in classes_dir.rglob("*.class")
    if p.is_file()
)
for p in class_files:
    rel = p.relative_to(classes_dir).as_posix()
    if rel.startswith("com/longbridge/nsh/"):
        raise SystemExit(f"stub class leaked into classes.jar: {rel}")

with zipfile.ZipFile(out_jar, "w") as zf:
    write_entry(zf, "META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\r\n\r\n")
    for p in class_files:
        rel = p.relative_to(classes_dir).as_posix()
        write_entry(zf, rel, p.read_bytes())
PY

  # Verify DEX compatibility for minSdkVersion 26
  "$D8" --min-api 26 --lib "$ANDROID_JAR" --classpath "$stubs_dir" \
    --output "$dex_dir" "$classes_jar"
  if [[ ! -f "$dex_dir/classes.dex" ]]; then
    echo "d8 did not emit classes.dex" >&2
    exit 1
  fi

  # Validate resources and manifest via aapt2
  "$AAPT2" compile -o "$res_zip" --dir "$ANDROID_DIR/src/main/res"
  "$AAPT2" link \
    --min-sdk-version 26 \
    -I "$ANDROID_JAR" \
    --manifest "$ANDROID_DIR/src/main/AndroidManifest.xml" \
    -o "$linked_apk" \
    --output-text-symbols "$r_txt" \
    "$res_zip"

  if ! grep -q '^int style NshAndroidPanel_Theme ' "$r_txt"; then
    echo "R.txt missing expected style symbol NshAndroidPanel_Theme" >&2
    cat "$r_txt" >&2
    exit 1
  fi

  local xmltree
  xmltree="$("$AAPT2" dump xmltree "$linked_apk" --file AndroidManifest.xml)"
  python3 - "$xmltree" <<'PY'
import sys

tree = sys.argv[1]
required = [
    'package="io.github.dohex.nsh.panel"',
    'minSdkVersion(0x0101020c)=26',
    'android:theme(0x01010000)=@0x7f010000',
    'android:name(0x01010003)="io.github.dohex.nsh.panel.PanelActivity"',
    'android:exported(0x01010010)=false',
    'android:taskAffinity(0x01010012)="${applicationId}.panel"',
    'android:excludeFromRecents(0x01010017)=true',
    'android:launchMode(0x0101001d)=2',
    'android:configChanges(0x0101001f)=',
]
for needle in required:
    if needle not in tree:
        raise SystemExit(f"Merged manifest validation failed; missing: {needle}\n{tree}")
if "screenOrientation" in tree:
    raise SystemExit(f"PanelActivity must not declare screenOrientation:\n{tree}")
PY

  # Package deterministic AAR
  python3 - "$ANDROID_DIR" "$r_txt" "$classes_jar" "$out_aar" <<'PY'
import pathlib, sys, zipfile

android_dir = pathlib.Path(sys.argv[1])
r_txt = pathlib.Path(sys.argv[2])
classes_jar = pathlib.Path(sys.argv[3])
out_aar = pathlib.Path(sys.argv[4])
FIXED_TIME = (2020, 1, 1, 0, 0, 0)

entries = [
    ("AndroidManifest.xml", (android_dir / "src/main/AndroidManifest.xml").read_bytes()),
    ("R.txt", r_txt.read_bytes()),
    ("classes.jar", classes_jar.read_bytes()),
    ("res/values/themes.xml", (android_dir / "src/main/res/values/themes.xml").read_bytes()),
]
entries.sort(key=lambda pair: pair[0])

with zipfile.ZipFile(out_aar, "w") as zf:
    for name, data in entries:
        info = zipfile.ZipInfo(filename=name, date_time=FIXED_TIME)
        info.compress_type = zipfile.ZIP_DEFLATED
        info.create_system = 3
        info.external_attr = 0o100644 << 16
        info.extra = b""
        zf.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
PY
}

# --- Verify exact javap vs Rust JNI signature alignment ----------------------

verify_jni_signatures() {
  local work_dir="$1"
  local classes_dir="$work_dir/classes"
  local stubs_dir="$work_dir/stubs-classes"
  local javap_out="$work_dir/javap.txt"

  javap -s -p -cp "$classes_dir:$ANDROID_JAR:$stubs_dir" io.github.dohex.nsh.panel.PanelBridge > "$javap_out"

  python3 - "$javap_out" "$RUST_ANDROID_RS" <<'PY'
import pathlib, re, sys

javap_text = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
rust_text = pathlib.Path(sys.argv[2]).read_text(encoding="utf-8")

# Parse methods and descriptors from javap -s -p output
java_static = {}
java_native = {}
lines = [line.rstrip() for line in javap_text.splitlines()]
i = 0
while i < len(lines):
    line = lines[i].strip()
    m = re.match(r"^(?:(public|private|protected)\s+)?((?:static|final|native|\s)+)?([^\s(]+)\s+([A-Za-z0-9_$]+)\([^)]*\);$", line)
    if m and i + 1 < len(lines):
        mods = (m.group(2) or "").split()
        name = m.group(4)
        desc_line = lines[i + 1].strip()
        dm = re.match(r"^descriptor:\s*(\S+)$", desc_line)
        if dm:
            desc = dm.group(1)
            if "native" in mods:
                java_native[name] = desc
            elif "static" in mods and m.group(1) == "public":
                java_static[name] = desc
            i += 2
            continue
    i += 1

# 1. Every JNI_METHOD_* constant in src/android.rs must match a public static method in javap
rust_consts = re.findall(
    r'const\s+JNI_METHOD_[A-Z0-9_]+\s*:\s*\(&str,\s*&str\)\s*=\s*\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,?\s*\);',
    rust_text,
    flags=re.MULTILINE | re.DOTALL,
)
if not rust_consts:
    raise SystemExit("No JNI_METHOD_* constants found in src/android.rs")

rust_static_names = {name for name, _ in rust_consts}
if set(java_static.keys()) != rust_static_names:
    raise SystemExit(
        f"Public static method set mismatch between PanelBridge.java ({sorted(java_static)}) "
        f"and src/android.rs JNI_METHOD_* constants ({sorted(rust_static_names)})"
    )
for name, desc in rust_consts:
    if java_static[name] != desc:
        raise SystemExit(f"JNI descriptor mismatch for PanelBridge.{name}: rust={desc} java={java_static[name]}")

# 2. Every native method in javap must have a 1-to-1 matching extern "system" fn in src/android.rs
def rust_type_to_jni(ty: str) -> str:
    ty = ty.strip()
    if ty == "" or ty == "()":
        return "V"
    mapping = {
        "JString<'_>": "Ljava/lang/String;",
        "JObject<'_>": "Ljava/lang/Object;",
        "jboolean": "Z",
        "jint": "I",
        "jlong": "J",
        "jfloat": "F",
        "jdouble": "D",
    }
    if ty not in mapping:
        raise SystemExit(f"Unsupported Rust JNI parameter/return type in signature verifier: {ty!r}")
    return mapping[ty]

rust_natives = {}
for m in re.finditer(
    r'extern\s+"system"\s+fn\s+Java_io_github_dohex_nsh_panel_PanelBridge_([A-Za-z0-9_]+)\s*\((.*?)\)\s*(?:->\s*([^{]+))?\s*\{',
    rust_text,
    flags=re.DOTALL,
):
    name = m.group(1)
    params_raw = m.group(2)
    ret_raw = (m.group(3) or "").strip()
    params = []
    for part in params_raw.split(","):
        part = part.strip()
        if not part:
            continue
        _, ty = part.split(":", 1)
        params.append(ty.strip())
    if len(params) < 2:
        raise SystemExit(f"Rust JNI export {name} must accept at least (JNIEnv, JClass)")
    sig = "(" + "".join(rust_type_to_jni(t) for t in params[2:]) + ")" + rust_type_to_jni(ret_raw)
    rust_natives[name] = sig

if set(java_native.keys()) != set(rust_natives.keys()):
    raise SystemExit(
        f"Native method set mismatch between PanelBridge.java ({sorted(java_native)}) "
        f"and src/android.rs ({sorted(rust_natives)})"
    )
for name, java_desc in sorted(java_native.items()):
    rust_desc = rust_natives[name]
    if java_desc != rust_desc:
        raise SystemExit(f"Native JNI signature mismatch for {name}: java={java_desc} rust={rust_desc}")

print(f"JNI signature alignment: ok ({len(rust_consts)} static, {len(rust_natives)} native)")
PY
}

# --- Main --------------------------------------------------------------------

run_pure_jdk_tests

BUILD_ONE_DIR="$TMP_ROOT/build-1"
AAR_ONE="$BUILD_ONE_DIR/nsh-android-panel.aar"
build_aar "$BUILD_ONE_DIR" "$AAR_ONE"
verify_jni_signatures "$BUILD_ONE_DIR"

if [[ "$CHECK_MODE" -eq 1 ]]; then
  BUILD_TWO_DIR="$TMP_ROOT/build-2"
  AAR_TWO="$BUILD_TWO_DIR/nsh-android-panel.aar"
  build_aar "$BUILD_TWO_DIR" "$AAR_TWO"

  if ! cmp -s "$AAR_ONE" "$AAR_TWO"; then
    echo "AAR reproducibility check failed: two fresh builds differ" >&2
    exit 1
  fi
  if [[ ! -f "$PREBUILT_AAR" ]]; then
    echo "Prebuilt AAR missing at $PREBUILT_AAR (run ./android/build.sh to generate)" >&2
    exit 1
  fi
  if ! cmp -s "$AAR_ONE" "$PREBUILT_AAR"; then
    echo "Prebuilt AAR at $PREBUILT_AAR is out of date (run ./android/build.sh to regenerate)" >&2
    exit 1
  fi
  echo "AAR reproducibility check: ok ($(sha256sum "$PREBUILT_AAR" | awk '{print $1}'))"
else
  mkdir -p "$(dirname "$PREBUILT_AAR")"
  cp "$AAR_ONE" "$PREBUILT_AAR"
  echo "Built $PREBUILT_AAR ($(sha256sum "$PREBUILT_AAR" | awk '{print $1}'))"
fi
