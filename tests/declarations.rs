use nsh_core::element::{declarations, description::SetDescription};

#[test]
fn native_module_registers_with_expected_specifier_and_declarations() {
    let registry = nsh_android_panel::registry();
    assert_eq!(registry.specifier(), Some("nsh-android-panel"));
    assert_eq!(
        registry.undocumented(),
        Vec::<String>::new(),
        "every TSX export must carry a doc comment"
    );

    let description = SetDescription::of(&registry).expect("registered native module has metadata");
    assert_eq!(description.specifier, "nsh-android-panel");

    // Check re-exported public types
    for expected_type in [
        "PanelContext",
        "PanelSource",
        "PanelOptions",
        "OpenMainAppOptions",
        "BarAppearance",
        "SoftInputMode",
        "PanelError",
    ] {
        assert!(
            description
                .reexported_types
                .iter()
                .any(|t| t == expected_type),
            "expected reexported type {expected_type} in {description:?}"
        );
    }

    // Check registered fake host adapter
    let fakes = registry.fakes();
    assert!(
        fakes.iter().any(|(name, _)| *name == "nsh-android-panel"),
        "expected fake registered under nsh-android-panel"
    );

    // Verify TypeScript declarations
    let ts = declarations(&registry, &[]);
    for item in [
        "Panel",
        "isSupported",
        "isBlurSupported",
        "parseContext",
        "open",
        "close",
        "setBlur",
        "unblur",
        "openMainApp",
        "onParamsChange",
        "onBlurChange",
        "onMainAppHandoff",
        "PanelContext",
        "PanelSource",
        "PanelOptions",
        "OpenMainAppOptions",
        "BarAppearance",
        "SoftInputMode",
        "PanelError",
    ] {
        assert!(
            ts.contains(item),
            "missing TypeScript declaration for {item}:\n{ts}"
        );
    }
}
