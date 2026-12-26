use nsh_core::element::description::{ExportKind, SetDescription};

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
    assert!(
        description
            .exports_of(ExportKind::Module)
            .any(|name| name == "Panel"),
        "expected Panel module export, got: {:?}",
        description.exports
    );
}

#[test]
fn generated_typescript_declarations_cover_panel_api_and_types() {
    let registry = nsh_android_panel::registry();
    let description = SetDescription::of(&registry).expect("registered native module has metadata");
    let dts = &description.declarations;

    for expected_type in [
        "export interface PanelContext",
        "export type PanelSource",
        "export interface PanelOptions",
        "export interface OpenMainAppOptions",
        "export type BarAppearance",
        "export type SoftInputMode",
    ] {
        assert!(
            dts.contains(expected_type),
            "missing `{expected_type}` in generated declarations:\n{dts}"
        );
    }

    for expected_method in [
        "isSupported(): boolean;",
        "isBlurSupported(): boolean;",
        "parseContext(hostParams?: unknown | null): PanelContext | null;",
        "open(options?: PanelOptions | null): Promise<void>;",
        "close(): Promise<void>;",
        "setBlur(radiusDp: number, durationMs?: number | null): Promise<void>;",
        "unblur(durationMs?: number | null): Promise<void>;",
        "openMainApp(options?: OpenMainAppOptions | null): Promise<void>;",
        "onParamsChange(listener: (params: unknown) => void): () => void;",
        "onBlurChange(listener: (enabled: boolean) => void): () => void;",
        "onMainAppHandoff(listener: (params: unknown) => void): () => void;",
    ] {
        assert!(
            dts.contains(expected_method),
            "missing `{expected_method}` in generated declarations:\n{dts}"
        );
    }

    for expected_field in [
        "blurEnabled: boolean;",
        "blurRadiusDp?: number;",
        "blurInMs?: number;",
        "blurOutMs?: number;",
        "dimAmount?: number;",
        "statusBarAppearance?: BarAppearance;",
        "navigationBarAppearance?: BarAppearance;",
        "softInputMode?: SoftInputMode;",
        "showWhenLocked?: boolean;",
        "closeOnStop?: boolean;",
        "systemTransition?: boolean;",
        "devServerUrl?: string | null;",
        "closePanel?: boolean;",
        "action?: string | null;",
        "text?: string | null;",
        "subject?: string | null;",
    ] {
        assert!(
            dts.contains(expected_field),
            "missing `{expected_field}` in generated declarations:\n{dts}"
        );
    }

    assert!(
        registry
            .fakes()
            .iter()
            .any(|(name, _)| *name == nsh_android_panel::FAKE_NAME),
        "expected fake `{}` to be registered on Registry::fake",
        nsh_android_panel::FAKE_NAME
    );
}
