use std::sync::{Arc, Mutex};

use nsh_android_panel::{
    FakePanelHost, NSH_PANEL_KEY, OpenMainAppOptions, Panel, PanelOptions, PanelSource,
};
use nsh_core::{JsonValue, fake::Fake};

static TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn example_app_main_app_and_panel_lifecycle_end_to_end() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    // 1. Initial launch as Main App (no host.params)
    let initial_context = Panel::parse_context(None);
    assert_eq!(initial_context, None, "null host.params routes to Main App");
    assert_eq!(Panel::current(), None);
    assert!(Panel::is_supported());
    assert!(Panel::is_blur_supported());

    // Main App registers listener for future handoffs from panel sessions
    let received_handoffs = Arc::new(Mutex::new(Vec::new()));
    let slot = received_handoffs.clone();
    let _stop_handoff = fake.listen_handoff(move |data: JsonValue| {
        slot.lock().unwrap().push(data);
    });

    // 2. Main App triggers panel open with custom options
    let open_opts = PanelOptions {
        params: Some(JsonValue::from_iter([(
            "note",
            JsonValue::from("Hello from Main App"),
        )])),
        blur: Some(true),
        blur_radius_dp: Some(32.0),
        blur_in_ms: Some(300),
        blur_out_ms: Some(200),
        dim_amount: Some(0.1),
        ..Default::default()
    };
    assert!(Panel::open(Some(open_opts)).is_ok());

    let current = Panel::current().expect("session is active");
    assert_eq!(current.source, PanelSource::App);
    assert!(current.blur_enabled);
    assert_eq!(
        current.params,
        Some(JsonValue::from_iter([(
            "note",
            JsonValue::from("Hello from Main App")
        )]))
    );

    // 3. Panel session hears live parameter updates (onNewIntent re-launch)
    let params_updates = Arc::new(Mutex::new(Vec::new()));
    let p_slot = params_updates.clone();
    let _stop_params = fake.listen_params(move |new_params: JsonValue| {
        p_slot.lock().unwrap().push(new_params);
    });

    let re_launch_opts = PanelOptions {
        params: Some(JsonValue::from_iter([(
            "note",
            JsonValue::from("Updated from singleTask re-launch"),
        )])),
        ..Default::default()
    };
    assert!(Panel::open(Some(re_launch_opts)).is_ok());

    {
        let updates = params_updates.lock().unwrap();
        assert_eq!(updates.len(), 1);
        assert_eq!(
            updates[0],
            JsonValue::from_iter([("note", JsonValue::from("Updated from singleTask re-launch"))])
        );
    }

    // 4. Panel session hears live blur availability changes
    let blur_changes = Arc::new(Mutex::new(Vec::new()));
    let b_slot = blur_changes.clone();
    let _stop_blur = fake.listen_blur(move |blur_available: bool| {
        b_slot.lock().unwrap().push(blur_available);
    });

    fake.call("setBlurSupported", &[JsonValue::Bool(false)])
        .expect("setBlurSupported");
    {
        let changes = blur_changes.lock().unwrap();
        assert_eq!(changes.as_slice(), &[false]);
    }

    // Panel adjusts blur dynamically
    Panel::set_blur(64.0, Some(250));

    // 5. Panel session performs Main App Handoff
    let handoff_payload = JsonValue::from_iter([
        ("fromPanelId", JsonValue::from(current.id.clone())),
        (
            "data",
            JsonValue::from_iter([("result", JsonValue::from("completed"))]),
        ),
    ]);

    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(handoff_payload.clone()),
        close_panel: Some(true),
    }));

    // Panel is closed
    assert_eq!(Panel::current(), None);

    // Main App listener immediately received the handoff payload
    {
        let handoffs = received_handoffs.lock().unwrap();
        assert_eq!(handoffs.len(), 1);
        assert_eq!(handoffs[0], handoff_payload);
    }
}

#[test]
fn example_app_external_intent_first_frame_routing_and_dismiss_animation() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    // App launched externally via ACTION_PROCESS_TEXT activity-alias
    let host_params = JsonValue::from_iter([(
        NSH_PANEL_KEY,
        JsonValue::from_iter([
            ("id", JsonValue::from("external-session-99")),
            ("source", JsonValue::from("processText")),
            ("blurEnabled", JsonValue::Bool(true)),
            (
                "action",
                JsonValue::from("android.intent.action.PROCESS_TEXT"),
            ),
            ("text", JsonValue::from("Highlighted search term")),
            ("subject", JsonValue::from("Process Text Selection")),
            (
                "params",
                JsonValue::from_iter([("targetLanguage", JsonValue::from("es"))]),
            ),
        ]),
    )]);

    // Synchronous first-frame routing
    let context = Panel::parse_context(Some(host_params)).expect("routed to Panel on first frame");
    assert_eq!(context.id, "external-session-99");
    assert_eq!(context.source, PanelSource::ProcessText);
    assert!(context.blur_enabled);
    assert_eq!(
        context.action.as_deref(),
        Some("android.intent.action.PROCESS_TEXT")
    );
    assert_eq!(context.text.as_deref(), Some("Highlighted search term"));
    assert_eq!(context.subject.as_deref(), Some("Process Text Selection"));

    // Sheet dismiss animation sequence: unblur followed by close
    Panel::unblur(Some(200));
    Panel::close();
    assert_eq!(Panel::current(), None);
}
