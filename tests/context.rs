use nsh_android_panel::{
    BarAppearance, OpenMainAppOptions, PANEL_NAMESPACE_KEY, Panel, PanelContext, PanelError,
    PanelOptions, PanelSource, SoftInputMode, encode_context, encode_into_host_params,
    parse_context,
};
use nsh_core::JsonValue;

fn obj(entries: impl IntoIterator<Item = (&'static str, JsonValue)>) -> JsonValue {
    JsonValue::from_iter(entries)
}

#[test]
fn panel_options_defaults_match_spec() {
    let options = PanelOptions::default();
    assert_eq!(options.params, None);
    assert!(options.blur);
    assert_eq!(options.blur_radius_dp, 32.0);
    assert_eq!(options.blur_in_ms, 300);
    assert_eq!(options.blur_out_ms, 200);
    assert_eq!(options.dim_amount, 0.0);
    assert_eq!(options.status_bar_appearance, BarAppearance::Auto);
    assert_eq!(options.navigation_bar_appearance, BarAppearance::Auto);
    assert_eq!(options.soft_input_mode, SoftInputMode::AdjustResize);
    assert!(!options.show_when_locked);
    assert!(!options.close_on_stop);
    assert!(!options.system_transition);
    assert_eq!(options.dev_server_url, None);
}

#[test]
fn panel_options_normalized_clamps_dim_and_blur_radius() {
    let below = PanelOptions {
        dim_amount: -0.5,
        blur_radius_dp: -10.0,
        ..PanelOptions::default()
    }
    .normalized();
    assert_eq!(below.dim_amount, 0.0);
    assert_eq!(below.blur_radius_dp, 0.0);

    let above = PanelOptions {
        dim_amount: 1.75,
        blur_radius_dp: 24.5,
        ..PanelOptions::default()
    }
    .normalized();
    assert_eq!(above.dim_amount, 1.0);
    assert_eq!(above.blur_radius_dp, 24.5);

    let non_finite = PanelOptions {
        dim_amount: f32::NAN,
        blur_radius_dp: f32::INFINITY,
        ..PanelOptions::default()
    }
    .normalized();
    assert_eq!(non_finite.dim_amount, 0.0);
    assert_eq!(non_finite.blur_radius_dp, 0.0);
}

#[test]
fn open_main_app_options_defaults_match_spec() {
    let options = OpenMainAppOptions::default();
    assert_eq!(options.params, None);
    assert!(options.close_panel);
}

#[test]
fn panel_error_codes_match_nsh_conventions() {
    let unavailable = PanelError::Unavailable;
    assert_eq!(unavailable.code(), "ERR_FEATURE_UNAVAILABLE_ON_PLATFORM");
    assert_eq!(
        unavailable.to_js().code(),
        Some("ERR_FEATURE_UNAVAILABLE_ON_PLATFORM")
    );

    let invalid = PanelError::InvalidArgument("bad value".to_owned());
    assert_eq!(invalid.code(), "ERR_INVALID_ARG_VALUE");
    assert_eq!(invalid.to_js().code(), Some("ERR_INVALID_ARG_VALUE"));

    let host = PanelError::Host("host failure".to_owned());
    assert_eq!(host.code(), "ERR_NSH_HOST_ERROR");
    assert_eq!(host.to_js().code(), Some("ERR_NSH_HOST_ERROR"));
}

#[test]
fn context_encodes_under_reserved_namespace_and_round_trips() {
    assert_eq!(PANEL_NAMESPACE_KEY, "nshPanel");

    let context = PanelContext {
        id: "panel-42".to_owned(),
        source: PanelSource::ProcessText,
        blur_enabled: true,
        params: Some(obj([
            ("id", JsonValue::from("caller-id")),
            ("source", JsonValue::from("caller-source")),
            ("blurEnabled", JsonValue::Bool(false)),
            ("nshPanel", obj([("spoof", JsonValue::Bool(true))])),
            ("query", JsonValue::from("rust")),
        ])),
        action: Some("android.intent.action.PROCESS_TEXT".to_owned()),
        text: Some("hello".to_owned()),
        subject: Some("greeting".to_owned()),
    };

    let encoded = encode_context(&context);
    let root = encoded.as_object().expect("encoded context is an object");
    assert_eq!(root.len(), 1, "only the reserved namespace key is written");

    let ns = root
        .get("nshPanel")
        .and_then(JsonValue::as_object)
        .expect("nshPanel object exists");
    assert_eq!(ns.get("id").and_then(JsonValue::as_str), Some("panel-42"));
    assert_eq!(
        ns.get("source").and_then(JsonValue::as_str),
        Some("processText")
    );
    assert_eq!(
        ns.get("blurEnabled").and_then(JsonValue::as_bool),
        Some(true)
    );
    assert_eq!(
        ns.get("action").and_then(JsonValue::as_str),
        Some("android.intent.action.PROCESS_TEXT")
    );
    assert_eq!(ns.get("text").and_then(JsonValue::as_str), Some("hello"));
    assert_eq!(
        ns.get("subject").and_then(JsonValue::as_str),
        Some("greeting")
    );

    assert_eq!(parse_context(&encoded), Some(context.clone()));
    assert_eq!(Panel::parse_context(&encoded), Some(context));
}

#[test]
fn encode_into_host_params_preserves_sibling_keys_and_isolates_collisions() {
    let existing = obj([
        ("theme", JsonValue::from("dark")),
        ("id", JsonValue::from("top-level-id")),
        ("source", JsonValue::from("top-level-source")),
        ("blurEnabled", JsonValue::Bool(false)),
    ]);
    let context = PanelContext {
        id: "panel-7".to_owned(),
        source: PanelSource::InApp,
        blur_enabled: true,
        params: Some(obj([("screen", JsonValue::from("quick-note"))])),
        action: None,
        text: None,
        subject: None,
    };

    let merged = encode_into_host_params(Some(existing), &context);
    let map = merged.as_object().expect("merged host params is an object");
    assert_eq!(map.get("theme").and_then(JsonValue::as_str), Some("dark"));
    assert_eq!(
        map.get("id").and_then(JsonValue::as_str),
        Some("top-level-id")
    );
    assert_eq!(parse_context(&merged), Some(context));

    let from_non_object = encode_into_host_params(
        Some(JsonValue::from("not-an-object")),
        &PanelContext {
            id: "panel-8".to_owned(),
            source: PanelSource::External,
            blur_enabled: false,
            params: None,
            action: None,
            text: None,
            subject: None,
        },
    );
    assert_eq!(
        parse_context(&from_non_object).map(|c| c.id),
        Some("panel-8".to_owned())
    );
}

#[test]
fn parse_context_ignores_top_level_spoofing_and_malformed_inputs() {
    let spoofed = obj([
        ("id", JsonValue::from("panel-1")),
        ("source", JsonValue::from("inApp")),
        ("blurEnabled", JsonValue::Bool(true)),
        ("params", obj([("foo", JsonValue::from("bar"))])),
        ("action", JsonValue::from("android.intent.action.SEND")),
    ]);
    assert_eq!(parse_context(&spoofed), None);

    let malformed_cases = [
        JsonValue::Null,
        JsonValue::Bool(true),
        JsonValue::from(42),
        JsonValue::from("nshPanel"),
        JsonValue::Array(vec![JsonValue::from("nshPanel")]),
        obj([]),
        obj([("nshPanel", JsonValue::Null)]),
        obj([("nshPanel", JsonValue::from("bad"))]),
        obj([(
            "nshPanel",
            obj([
                ("source", JsonValue::from("inApp")),
                ("blurEnabled", JsonValue::Bool(true)),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from(123)),
                ("source", JsonValue::from("inApp")),
                ("blurEnabled", JsonValue::Bool(true)),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("")),
                ("source", JsonValue::from("inApp")),
                ("blurEnabled", JsonValue::Bool(true)),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("   ")),
                ("source", JsonValue::from("inApp")),
                ("blurEnabled", JsonValue::Bool(true)),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("p1")),
                ("blurEnabled", JsonValue::Bool(true)),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("p1")),
                ("source", JsonValue::from(9)),
                ("blurEnabled", JsonValue::Bool(true)),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("p1")),
                ("source", JsonValue::from("")),
                ("blurEnabled", JsonValue::Bool(true)),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("p1")),
                ("source", JsonValue::from("  ")),
                ("blurEnabled", JsonValue::Bool(true)),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("p1")),
                ("source", JsonValue::from("inApp")),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("p1")),
                ("source", JsonValue::from("inApp")),
                ("blurEnabled", JsonValue::from("yes")),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("p1")),
                ("source", JsonValue::from("inApp")),
                ("blurEnabled", JsonValue::Bool(true)),
                ("action", JsonValue::from(1)),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("p1")),
                ("source", JsonValue::from("inApp")),
                ("blurEnabled", JsonValue::Bool(true)),
                ("text", JsonValue::Bool(false)),
            ]),
        )]),
        obj([(
            "nshPanel",
            obj([
                ("id", JsonValue::from("p1")),
                ("source", JsonValue::from("inApp")),
                ("blurEnabled", JsonValue::Bool(true)),
                ("subject", JsonValue::Array(vec![])),
            ]),
        )]),
    ];

    for case in malformed_cases {
        assert_eq!(
            parse_context(&case),
            None,
            "expected None for malformed input: {case}"
        );
    }
}

#[test]
fn panel_source_round_trips_known_and_custom_variants() {
    let known = [
        (PanelSource::InApp, "inApp"),
        (PanelSource::External, "external"),
        (PanelSource::ProcessText, "processText"),
        (PanelSource::Share, "share"),
        (PanelSource::Tile, "tile"),
        (PanelSource::Notification, "notification"),
        (PanelSource::Shortcut, "shortcut"),
    ];
    for (variant, wire) in known {
        assert_eq!(variant.as_str(), wire);
        assert_eq!(variant.to_string(), wire);
        assert_eq!(PanelSource::parse(wire), Some(variant));
    }

    let custom = PanelSource::Custom("assistantWidget".to_owned());
    assert_eq!(custom.as_str(), "assistantWidget");
    assert_eq!(PanelSource::parse("assistantWidget"), Some(custom));
    assert_eq!(PanelSource::parse(""), None);
    assert_eq!(PanelSource::parse("   "), None);
}

#[test]
fn context_preserves_explicit_null_params_on_round_trip() {
    let context = PanelContext {
        id: "panel-null".to_owned(),
        source: PanelSource::InApp,
        blur_enabled: true,
        params: Some(JsonValue::Null),
        action: None,
        text: None,
        subject: None,
    };
    let encoded = encode_context(&context);
    assert_eq!(parse_context(&encoded), Some(context));
}
