use nsh_android_panel::{
    BarAppearance, NSH_PANEL_KEY, OpenMainAppOptions, Panel, PanelContext, PanelError,
    PanelOptions, PanelSource, SoftInputMode,
};
use nsh_core::{JsonValue, element::codes};

#[test]
fn parse_context_extracts_valid_namespaced_metadata_and_params() {
    let raw = JsonValue::from_iter([
        (
            NSH_PANEL_KEY,
            JsonValue::from_iter([
                ("id", JsonValue::from("session-42")),
                ("source", JsonValue::from("share")),
                ("blurEnabled", JsonValue::Bool(true)),
                ("action", JsonValue::from("android.intent.action.SEND")),
                ("text", JsonValue::from("shared content")),
                ("subject", JsonValue::from("shared subject")),
                (
                    "params",
                    JsonValue::from_iter([
                        ("customKey", JsonValue::from("customValue")),
                        ("count", JsonValue::from(10)),
                    ]),
                ),
            ]),
        ),
        ("unrelatedTopLevelKey", JsonValue::from("ignored")),
    ]);

    let parsed = Panel::parse_context(Some(raw.clone())).expect("valid context parsed");
    assert_eq!(parsed.id, "session-42");
    assert_eq!(parsed.source, PanelSource::Share);
    assert!(parsed.blur_enabled);
    assert_eq!(parsed.action.as_deref(), Some("android.intent.action.SEND"));
    assert_eq!(parsed.text.as_deref(), Some("shared content"));
    assert_eq!(parsed.subject.as_deref(), Some("shared subject"));

    let params = parsed.params.expect("caller params isolated");
    let obj = params.as_object().expect("params is object");
    assert_eq!(obj.get("customKey"), Some(&JsonValue::from("customValue")));
    assert_eq!(obj.get("count"), Some(&JsonValue::from(10)));
    assert!(!obj.contains_key("id"));
    assert!(!obj.contains_key("source"));
}

#[test]
fn parse_context_handles_missing_or_malformed_nsh_panel_payload() {
    assert_eq!(Panel::parse_context(None), None);
    assert_eq!(Panel::parse_context(Some(JsonValue::Null)), None);
    assert_eq!(Panel::parse_context(Some(JsonValue::Bool(false))), None);
    assert_eq!(Panel::parse_context(Some(JsonValue::from(123))), None);
    assert_eq!(Panel::parse_context(Some(JsonValue::from("text"))), None);
    assert_eq!(Panel::parse_context(Some(JsonValue::Array(vec![]))), None);

    // Empty object or object without nshPanel
    let empty_obj = JsonValue::from_iter([("other", JsonValue::from("value"))]);
    assert_eq!(Panel::parse_context(Some(empty_obj)), None);

    // Malformed nshPanel (not an object)
    let bad_val = JsonValue::from_iter([(NSH_PANEL_KEY, JsonValue::from("not-an-object"))]);
    assert_eq!(Panel::parse_context(Some(bad_val)), None);

    // Missing id in nshPanel
    let missing_id = JsonValue::from_iter([(
        NSH_PANEL_KEY,
        JsonValue::from_iter([("source", JsonValue::from("app"))]),
    )]);
    assert_eq!(Panel::parse_context(Some(missing_id)), None);

    // Non-string id in nshPanel
    let bad_id = JsonValue::from_iter([(
        NSH_PANEL_KEY,
        JsonValue::from_iter([("id", JsonValue::from(999))]),
    )]);
    assert_eq!(Panel::parse_context(Some(bad_id)), None);
}

#[test]
fn parse_context_defaults_source_and_missing_optional_fields() {
    let minimal = JsonValue::from_iter([(
        NSH_PANEL_KEY,
        JsonValue::from_iter([("id", JsonValue::from("session-minimal"))]),
    )]);

    let parsed = Panel::parse_context(Some(minimal)).expect("minimal context parsed");
    assert_eq!(parsed.id, "session-minimal");
    assert_eq!(parsed.source, PanelSource::App);
    assert!(!parsed.blur_enabled);
    assert_eq!(parsed.action, None);
    assert_eq!(parsed.text, None);
    assert_eq!(parsed.subject, None);
    assert_eq!(parsed.params, None);
}

#[test]
fn panel_context_to_host_params_roundtrips() {
    let ctx = PanelContext {
        id: "session-roundtrip".into(),
        source: PanelSource::Tile,
        blur_enabled: true,
        action: Some("android.service.quicksettings.action.QS_TILE_PREFERENCES".into()),
        text: None,
        subject: None,
        params: Some(JsonValue::from_iter([("key", JsonValue::from("val"))])),
    };

    let encoded = ctx.to_host_params();
    let decoded = PanelContext::from_host_params(Some(&encoded)).expect("decoded context");
    assert_eq!(ctx, decoded);
}

#[test]
fn panel_options_defaults_match_spec() {
    let opts = PanelOptions::default();
    assert_eq!(opts.params, None);
    assert_eq!(opts.blur(), true);
    assert_eq!(opts.blur_radius_dp(), 32.0);
    assert_eq!(opts.blur_in_ms(), 300);
    assert_eq!(opts.blur_out_ms(), 200);
    assert_eq!(opts.dim_amount(), 0.0);
    assert_eq!(opts.status_bar_appearance(), BarAppearance::Auto);
    assert_eq!(opts.navigation_bar_appearance(), BarAppearance::Auto);
    assert_eq!(opts.soft_input_mode(), SoftInputMode::AdjustResize);
    assert_eq!(opts.show_when_locked(), false);
    assert_eq!(opts.close_on_stop(), false);
    assert_eq!(opts.system_transition(), false);
    assert_eq!(opts.dev_server_url, None);

    // Clamping of dim_amount
    let clamped_low = PanelOptions {
        dim_amount: Some(-0.5),
        ..Default::default()
    };
    assert_eq!(clamped_low.dim_amount(), 0.0);

    let clamped_high = PanelOptions {
        dim_amount: Some(1.5),
        ..Default::default()
    };
    assert_eq!(clamped_high.dim_amount(), 1.0);
}

#[test]
fn open_main_app_options_defaults_match_spec() {
    let opts = OpenMainAppOptions::default();
    assert_eq!(opts.params, None);
    assert_eq!(opts.close_panel(), true);

    let custom = OpenMainAppOptions {
        params: Some(JsonValue::from("hello")),
        close_panel: Some(false),
    };
    assert_eq!(custom.close_panel(), false);
}

#[test]
fn panel_error_unavailable_code_matches_platform_constant() {
    let err = PanelError::Unavailable;
    assert_eq!(err.code(), Some(codes::UNAVAILABLE));
    assert_eq!(err.code(), Some("ERR_FEATURE_UNAVAILABLE_ON_PLATFORM"));

    let failed = PanelError::Failed("something broke".into());
    assert_eq!(failed.code(), None);
    assert_eq!(failed.message(), "something broke");
}

#[test]
fn parse_context_attributes_external_sources_and_intent_metadata() {
    for (source_str, expected_variant) in [
        ("processText", PanelSource::ProcessText),
        ("share", PanelSource::Share),
        ("send", PanelSource::Share),
        ("alias", PanelSource::Alias),
        ("external", PanelSource::External),
        ("notification", PanelSource::Notification),
        ("tile", PanelSource::Tile),
        ("app", PanelSource::App),
    ] {
        let raw = JsonValue::from_iter([(
            NSH_PANEL_KEY,
            JsonValue::from_iter([
                ("id", JsonValue::from("session-test")),
                ("source", JsonValue::from(source_str)),
                (
                    "action",
                    JsonValue::from("android.intent.action.PROCESS_TEXT"),
                ),
                ("text", JsonValue::from("highlighted text")),
            ]),
        )]);

        let parsed = Panel::parse_context(Some(raw)).expect("valid context");
        assert_eq!(parsed.source, expected_variant);
        assert_eq!(
            parsed.action.as_deref(),
            Some("android.intent.action.PROCESS_TEXT")
        );
        assert_eq!(parsed.text.as_deref(), Some("highlighted text"));
    }
}
