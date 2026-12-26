use std::{path::Path, process::Command};

#[test]
fn cargo_toml_declares_prebuilt_aar_metadata_and_packaging_includes() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cargo_toml =
        std::fs::read_to_string(manifest_dir.join("Cargo.toml")).expect("read Cargo.toml");

    assert!(
        cargo_toml.contains("[package.metadata.nsh.android]"),
        "missing [package.metadata.nsh.android] table"
    );
    assert!(
        cargo_toml.contains(r#"libraries = ["android/prebuilt/nsh-android-panel.aar"]"#),
        "missing prebuilt AAR library declaration"
    );
    for required_include in [
        r#""/android/prebuilt/nsh-android-panel.aar""#,
        r#""/android/src/**/*""#,
        r#""/android/stubs/**/*""#,
        r#""/android/test/**/*""#,
        r#""/android/build.sh""#,
    ] {
        assert!(
            cargo_toml.contains(required_include),
            "Cargo.toml include missing {required_include}"
        );
    }
}

#[test]
fn prebuilt_aar_contains_expected_entries_and_no_stubs() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let aar = manifest_dir.join("android/prebuilt/nsh-android-panel.aar");
    assert!(aar.is_file(), "prebuilt AAR missing at {}", aar.display());

    let output = Command::new("python3")
        .arg("-c")
        .arg(
            r#"
import io, sys, zipfile
with zipfile.ZipFile(sys.argv[1], "r") as zf:
    names = sorted(zf.namelist())
    assert names == [
        "AndroidManifest.xml",
        "R.txt",
        "classes.jar",
        "res/values/themes.xml",
    ], f"unexpected AAR entries: {names}"
    manifest = zf.read("AndroidManifest.xml").decode("utf-8")
    assert 'package="io.github.dohex.nsh.panel"' in manifest
    assert 'android:minSdkVersion="26"' in manifest
    assert 'android:exported="false"' in manifest
    assert 'android:launchMode="singleTask"' in manifest
    assert 'android:taskAffinity="${applicationId}.panel"' in manifest
    assert 'android:excludeFromRecents="true"' in manifest
    assert 'android:theme="@style/NshAndroidPanel.Theme"' in manifest
    assert 'android:configChanges="' in manifest
    assert "fontWeightAdjustment" in manifest
    assert "grammaticalGender" in manifest
    assert "screenOrientation" not in manifest
    r_txt = zf.read("R.txt").decode("utf-8")
    assert "int style NshAndroidPanel_Theme " in r_txt
    themes = zf.read("res/values/themes.xml").decode("utf-8")
    assert 'name="NshAndroidPanel.Theme"' in themes
    assert 'name="android:windowIsTranslucent">true<' in themes
    assert 'name="android:windowBackground">@android:color/transparent<' in themes
    assert 'name="android:backgroundDimEnabled">false<' in themes
    assert 'name="android:windowAnimationStyle">@null<' in themes
    jar_bytes = zf.read("classes.jar")
    with zipfile.ZipFile(io.BytesIO(jar_bytes), "r") as jf:
        jar_names = jf.namelist()
        assert any(n.endswith("/PanelActivity.class") for n in jar_names), jar_names
        assert any(n.endswith("/PanelBridge.class") for n in jar_names), jar_names
        assert not any(n.startswith("com/longbridge/nsh/") for n in jar_names), jar_names
"#,
        )
        .arg(&aar)
        .output()
        .expect("inspect prebuilt AAR with python3");

    assert!(
        output.status.success(),
        "AAR inspection failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
