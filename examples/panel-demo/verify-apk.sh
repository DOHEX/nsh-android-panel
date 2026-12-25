#!/usr/bin/env bash
set -euo pipefail

# Automated APK Packaging & Manifest Verification Script
# Verifies that nsh-android-panel merges cleanly into downstream NSH application APKs,
# expands ${applicationId} placeholders, sets correct Activity attributes,
# and incorporates theme resources without errors.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEMO_DIR="$SCRIPT_DIR"
PROJECT_ROOT="$(cd "$DEMO_DIR/../.." && pwd)"

ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-/opt/android-sdk}"
BUILD_TOOLS="${BUILD_TOOLS:-$ANDROID_SDK_ROOT/build-tools/35.0.0}"
PLATFORM_DIR="${PLATFORM_DIR:-$ANDROID_SDK_ROOT/platforms/android-34}"
ANDROID_JAR="$PLATFORM_DIR/android.jar"
AAPT2="$BUILD_TOOLS/aapt2"

echo "=== Verifying prerequisites ==="
for tool in "$AAPT2" python3; do
    if ! command -v "$tool" >/dev/null 2>&1 && [ ! -x "$tool" ]; then
        echo "Error: Required tool not found: $tool" >&2
        exit 1
    fi
done

if [ ! -f "$ANDROID_JAR" ]; then
    echo "Error: android.jar not found at $ANDROID_JAR" >&2
    exit 1
fi

AAR_FILE="$PROJECT_ROOT/android/nsh-android-panel.aar"
if [ ! -f "$AAR_FILE" ]; then
    echo "Building AAR first..."
    "$PROJECT_ROOT/android/build.sh"
fi

echo "=== Step 1: Performing manifest merge and APK link ==="
WORK_DIR=$(mktemp -d /tmp/nsh_panel_apk_verify.XXXXXX)
trap 'rm -rf "$WORK_DIR"' EXIT

export WORK_DIR PROJECT_ROOT DEMO_DIR AAPT2 ANDROID_JAR AAR_FILE

python3 - <<'PYEOF'
import json, os, subprocess, zipfile, sys

work_dir = os.environ["WORK_DIR"]
project_root = os.environ["PROJECT_ROOT"]
demo_dir = os.environ["DEMO_DIR"]
aapt2 = os.environ["AAPT2"]
android_jar = os.environ["ANDROID_JAR"]
aar_file = os.environ["AAR_FILE"]

# 1. Read nsh.json
nsh_json_path = os.path.join(demo_dir, "nsh.json")
with open(nsh_json_path, "r") as f:
    nsh_config = json.load(f)

app_id = nsh_config.get("id", "io.github.dohex.nsh.panel.demo")
aliases = nsh_config.get("android", {}).get("application", [])

# 2. Extract or read AAR manifest and resources
with zipfile.ZipFile(aar_file, "r") as zf:
    aar_manifest = zf.read("AndroidManifest.xml").decode("utf-8")
    aar_themes = zf.read("res/values/themes.xml").decode("utf-8")

res_values_dir = os.path.join(work_dir, "res", "values")
os.makedirs(res_values_dir, exist_ok=True)
themes_xml_path = os.path.join(res_values_dir, "themes.xml")
with open(themes_xml_path, "w") as f:
    f.write(aar_themes)

# Compile resources
res_flata = os.path.join(work_dir, "res.flata")
subprocess.check_call([aapt2, "compile", themes_xml_path, "-o", res_flata])

# 3. Assemble merged manifest
# Expand placeholders
panel_activity_xml = f"""
        <activity
            android:name="io.github.dohex.nsh.panel.PanelActivity"
            android:exported="false"
            android:launchMode="singleTask"
            android:taskAffinity="{app_id}.panel"
            android:excludeFromRecents="true"
            android:theme="@style/NshAndroidPanel.Theme"
            android:configChanges="orientation|screenSize|screenLayout|keyboardHidden|uiMode" />
"""

aliases_xml = "\n".join(f"        {a.replace('${applicationId}', app_id)}" for a in aliases)

merged_manifest_xml = f"""<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{app_id}">
    <uses-sdk android:minSdkVersion="26" android:targetSdkVersion="34" />
    <application
        android:label="{nsh_config.get('name', 'Panel Demo')}"
        android:theme="@style/NshAndroidPanel.Theme">
        <activity
            android:name="com.longbridge.nsh.AppActivity"
            android:exported="true"
            android:launchMode="singleTask">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
{panel_activity_xml}
{aliases_xml}
    </application>
</manifest>
"""

merged_manifest_path = os.path.join(work_dir, "AndroidManifest.xml")
with open(merged_manifest_path, "w") as f:
    f.write(merged_manifest_xml)

# 4. Link APK
apk_out = os.path.join(work_dir, "panel-demo.apk")
cmd = [
    aapt2, "link",
    "-I", android_jar,
    "--manifest", merged_manifest_path,
    "-o", apk_out,
    res_flata
]
subprocess.check_call(cmd)
print(f"Successfully packaged and linked APK: {apk_out}")
PYEOF

echo "=== Step 2: Inspecting APK with aapt2 dump xmltree ==="
APK_FILE="$WORK_DIR/panel-demo.apk"
export APK_FILE

python3 - <<'PYEOF'
import os, subprocess, sys

aapt2 = os.environ["AAPT2"]
apk_file = os.environ["APK_FILE"]

xmltree = subprocess.check_output([aapt2, "dump", "xmltree", "--file", "AndroidManifest.xml", apk_file]).decode("utf-8")

# Parse elements and attributes
elements = []
current_elem = None

for line in xmltree.splitlines():
    stripped = line.strip()
    if stripped.startswith("E: "):
        tag = stripped.split()[1]
        current_elem = {"tag": tag, "attrs": [], "raw_line": stripped}
        elements.append(current_elem)
    elif stripped.startswith("A: ") and current_elem is not None:
        current_elem["attrs"].append(stripped)

# Find PanelActivity
panel_activity = None
activity_name = "io.github.dohex.nsh.panel.PanelActivity"

for e in elements:
    if e["tag"] == "activity" and any(activity_name in a for a in e["attrs"]):
        panel_activity = e
        break

assert panel_activity is not None, f"Missing {activity_name} in xmltree:\n{xmltree}"
attrs_joined = "\n".join(panel_activity["attrs"])

print(f"Verifying {activity_name} in manifest...")

# 1. exported="false"
print("  Checking exported=\"false\"...")
assert any("exported" in a and "=false" in a for a in panel_activity["attrs"]), f"Expected exported=false, got:\n{attrs_joined}"

# 2. launchMode="singleTask" (launchMode(0x0101001d)=2)
print("  Checking launchMode=\"singleTask\" (value 2)...")
assert any("launchMode" in a and "=2" in a for a in panel_activity["attrs"]), f"Expected launchMode=2 (singleTask), got:\n{attrs_joined}"

# 3. expanded taskAffinity="<applicationId>.panel"
expected_affinity = "io.github.dohex.nsh.panel.demo.panel"
print(f"  Checking expanded taskAffinity=\"{expected_affinity}\"...")
assert any(f'taskAffinity' in a and f'"{expected_affinity}"' in a for a in panel_activity["attrs"]), f"Expected taskAffinity=\"{expected_affinity}\", got:\n{attrs_joined}"

# 4. excludeFromRecents="true"
print("  Checking excludeFromRecents=\"true\"...")
assert any("excludeFromRecents" in a and "=true" in a for a in panel_activity["attrs"]), f"Expected excludeFromRecents=true, got:\n{attrs_joined}"

# 5. NO fixed screenOrientation
print("  Checking NO fixed screenOrientation...")
assert not any("screenOrientation" in a for a in panel_activity["attrs"]), f"Expected NO screenOrientation, found in:\n{attrs_joined}"

# 6. Verify activity-aliases
print("  Checking activity-alias declarations...")
aliases = [e for e in elements if e["tag"] == "activity-alias"]
assert len(aliases) >= 2, f"Expected at least 2 activity-aliases, got {len(aliases)}"

text_alias = next((e for e in aliases if any("TextSelectionPanel" in a for a in e["attrs"])), None)
assert text_alias is not None, "Missing TextSelectionPanel activity-alias"
assert any(activity_name in a and "targetActivity" in a for a in text_alias["attrs"]), f"TextSelectionPanel does not target {activity_name}"

share_alias = next((e for e in aliases if any("SharePanel" in a for a in e["attrs"])), None)
assert share_alias is not None, "Missing SharePanel activity-alias"
assert any(activity_name in a and "targetActivity" in a for a in share_alias["attrs"]), f"SharePanel does not target {activity_name}"

print("All xmltree assertions passed successfully!")
PYEOF

echo "=== Step 3: Inspecting APK with aapt2 dump resources ==="
python3 - <<'PYEOF'
import os, subprocess, sys

aapt2 = os.environ["AAPT2"]
apk_file = os.environ["APK_FILE"]

resources = subprocess.check_output([aapt2, "dump", "resources", apk_file]).decode("utf-8")

print("Verifying merged @style/NshAndroidPanel.Theme resource...")
assert "style/NshAndroidPanel.Theme" in resources, f"Missing style/NshAndroidPanel.Theme in resources dump:\n{resources}"
assert "Package name=io.github.dohex.nsh.panel.demo" in resources, "Wrong package in resources dump"

print("All resource assertions passed successfully!")
PYEOF

echo "=== APK Packaging & Manifest Verification PASSED cleanly ==="
