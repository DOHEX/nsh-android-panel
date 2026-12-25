use nsh_core::element::description::SetDescription;

#[test]
fn native_module_registers_with_expected_specifier() {
    let registry = nsh_android_panel::registry();
    assert_eq!(registry.specifier(), Some("nsh-android-panel"));
    assert_eq!(
        registry.undocumented(),
        Vec::<String>::new(),
        "every TSX export must carry a doc comment"
    );

    let description = SetDescription::of(&registry).expect("registered native module has metadata");
    assert_eq!(description.specifier, "nsh-android-panel");
}
