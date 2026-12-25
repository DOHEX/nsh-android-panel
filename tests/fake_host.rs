use std::sync::{Arc, Mutex};

use nsh_android_panel::{FakePanelHost, OpenMainAppOptions, Panel, PanelOptions, PanelSource};
use nsh_core::{JsonValue, fake::Fake};

static TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn fake_host_installs_and_reports_capabilities() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    assert!(Panel::is_supported());
    assert!(Panel::is_blur_supported());
    assert_eq!(Panel::current(), None);
}

#[test]
fn fake_host_manages_single_instance_session_lifecycle() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    assert_eq!(Panel::current(), None);

    // Open initial panel session
    let opts = PanelOptions {
        params: Some(JsonValue::from_iter([(
            "launchKey",
            JsonValue::from("value1"),
        )])),
        blur: Some(true),
        blur_radius_dp: Some(40.0),
        ..Default::default()
    };
    assert!(Panel::open(Some(opts)).is_ok());

    let current = Panel::current().expect("session is active");
    assert_eq!(current.source, PanelSource::App);
    assert!(current.blur_enabled);
    assert_eq!(
        current.params,
        Some(JsonValue::from_iter([(
            "launchKey",
            JsonValue::from("value1")
        )]))
    );

    // Track parameter changes on re-launch
    let received_params = Arc::new(Mutex::new(Vec::new()));
    let slot = received_params.clone();
    let stop_params = fake.listen_params(move |args: JsonValue| {
        slot.lock().unwrap().push(args);
    });

    // Re-launch with new parameters (singleTask onNewIntent update)
    let update_opts = PanelOptions {
        params: Some(JsonValue::from_iter([(
            "launchKey",
            JsonValue::from("value2"),
        )])),
        ..Default::default()
    };
    assert!(Panel::open(Some(update_opts)).is_ok());

    // Verify parameter change delivery
    {
        let params = received_params.lock().unwrap();
        assert_eq!(params.len(), 1);
        assert_eq!(
            params[0],
            JsonValue::from_iter([("launchKey", JsonValue::from("value2"))])
        );
    }

    // Verify Panel::current() updated
    let updated_current = Panel::current().expect("session is active");
    assert_eq!(
        updated_current.params,
        Some(JsonValue::from_iter([(
            "launchKey",
            JsonValue::from("value2")
        )]))
    );

    // Blur adjustments
    Panel::set_blur(64.0, Some(200));
    Panel::unblur(Some(100));

    // Close session
    Panel::close();
    assert_eq!(Panel::current(), None);

    // Stop listener
    drop(stop_params);
}

#[test]
fn fake_host_buffers_cold_handoff_and_delivers_warm_handoff() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    // 1. Cold start handoff: open_main_app called when NO listeners exist
    let handoff_data_1 = JsonValue::from_iter([("item", JsonValue::from("cold-1"))]);
    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(handoff_data_1.clone()),
        close_panel: Some(true),
    }));

    // Register listener after cold start -> pending buffered queue is drained immediately
    let received = Arc::new(Mutex::new(Vec::new()));
    let slot = received.clone();
    let stop_handoff = fake.listen_handoff(move |data: JsonValue| {
        slot.lock().unwrap().push(data);
    });

    {
        let items = received.lock().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0], handoff_data_1);
    }

    // 2. Warm handoff: open_main_app called while listener is actively registered
    let handoff_data_2 = JsonValue::from_iter([("item", JsonValue::from("warm-2"))]);
    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(handoff_data_2.clone()),
        close_panel: Some(false),
    }));

    {
        let items = received.lock().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[1], handoff_data_2);
    }

    // Clean up
    drop(stop_handoff);
}

#[test]
fn fake_host_handles_blur_availability_transitions() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    let blur_events = Arc::new(Mutex::new(Vec::new()));
    let slot = blur_events.clone();
    let stop_blur = fake.listen_blur(move |enabled: bool| {
        slot.lock().unwrap().push(enabled);
    });

    // Call fake method to change blur availability
    fake.call("setBlurSupported", &[JsonValue::Bool(false)])
        .expect("setBlurSupported");
    assert!(!Panel::is_blur_supported());

    fake.call("setBlurSupported", &[JsonValue::Bool(true)])
        .expect("setBlurSupported");
    assert!(Panel::is_blur_supported());

    {
        let events = blur_events.lock().unwrap();
        assert_eq!(*events, vec![false, true]);
    }

    drop(stop_blur);
}

#[test]
fn fake_host_scripting_via_fake_call_interface() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    // Query state
    let state = fake.call("state", &[]).expect("state");
    let obj = state.as_object().expect("state object");
    assert_eq!(obj.get("isOpen"), Some(&JsonValue::Bool(false)));
    assert_eq!(obj.get("isSupported"), Some(&JsonValue::Bool(true)));

    // Open via fake
    fake.call("open", &[]).expect("open");
    let state_opened = fake.call("state", &[]).expect("state opened");
    assert_eq!(
        state_opened.as_object().unwrap().get("isOpen"),
        Some(&JsonValue::Bool(true))
    );

    // Close via fake
    fake.call("close", &[]).expect("close");
    let state_closed = fake.call("state", &[]).expect("state closed");
    assert_eq!(
        state_closed.as_object().unwrap().get("isOpen"),
        Some(&JsonValue::Bool(false))
    );
}
