use std::sync::{Arc, Mutex};

use nsh_android_panel::{
    AndroidPanelHost, FakePanelHost, OpenMainAppOptions, Panel, PanelOptions, set_backend,
};
use nsh_core::{JsonValue, fake::Fake};

static TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn fake_host_buffers_multiple_cold_handoffs_in_fifo_order() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    // 1. Cold start: multiple openMainApp calls before main app registers listener
    let item1 = JsonValue::from_iter([("index", JsonValue::from(1))]);
    let item2 = JsonValue::from_iter([("index", JsonValue::from(2))]);
    let item3 = JsonValue::from_iter([("index", JsonValue::from(3))]);

    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(item1.clone()),
        close_panel: Some(false),
    }));
    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(item2.clone()),
        close_panel: Some(false),
    }));
    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(item3.clone()),
        close_panel: Some(false),
    }));

    // Verify queue length via fake state
    let state = fake.call("state", &[]).expect("state");
    assert_eq!(
        state.as_object().unwrap().get("handoffQueueLen"),
        Some(&JsonValue::from(3))
    );

    // 2. Main app mounts and registers listener -> queue is drained in FIFO order
    let received = Arc::new(Mutex::new(Vec::new()));
    let slot = received.clone();
    let stop = fake.listen_handoff(move |data: JsonValue| {
        slot.lock().unwrap().push(data);
    });

    {
        let items = received.lock().unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0], item1);
        assert_eq!(items[1], item2);
        assert_eq!(items[2], item3);
    }

    // Verify queue is now drained
    let state_drained = fake.call("state", &[]).expect("state");
    assert_eq!(
        state_drained.as_object().unwrap().get("handoffQueueLen"),
        Some(&JsonValue::from(0))
    );

    drop(stop);
}

#[test]
fn fake_host_cold_handoff_prevents_duplicate_delivery_to_second_listener() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    let cold_payload = JsonValue::from_iter([("token", JsonValue::from("cold_start_only"))]);
    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(cold_payload.clone()),
        close_panel: Some(true),
    }));

    // First listener registers -> drains buffered cold payload
    let first_received = Arc::new(Mutex::new(Vec::new()));
    let slot1 = first_received.clone();
    let stop1 = fake.listen_handoff(move |data: JsonValue| {
        slot1.lock().unwrap().push(data);
    });

    assert_eq!(first_received.lock().unwrap().len(), 1);
    assert_eq!(first_received.lock().unwrap()[0], cold_payload);

    // Second listener registers later -> should NOT receive the drained cold payload
    let second_received = Arc::new(Mutex::new(Vec::new()));
    let slot2 = second_received.clone();
    let stop2 = fake.listen_handoff(move |data: JsonValue| {
        slot2.lock().unwrap().push(data);
    });

    assert!(second_received.lock().unwrap().is_empty());

    // Warm dispatch -> both active listeners receive the new item
    let warm_payload = JsonValue::from_iter([("token", JsonValue::from("warm_broadcast"))]);
    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(warm_payload.clone()),
        close_panel: Some(false),
    }));

    assert_eq!(first_received.lock().unwrap().len(), 2);
    assert_eq!(first_received.lock().unwrap()[1], warm_payload);
    assert_eq!(second_received.lock().unwrap().len(), 1);
    assert_eq!(second_received.lock().unwrap()[0], warm_payload);

    drop(stop1);
    drop(stop2);
}

#[test]
fn fake_host_stop_handles_cleanly_unregister_listeners() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    // Test handoff Stop cleanup
    let handoff_items = Arc::new(Mutex::new(Vec::new()));
    let handoff_slot = handoff_items.clone();
    let stop_handoff = fake.listen_handoff(move |val| {
        handoff_slot.lock().unwrap().push(val);
    });

    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(JsonValue::from("msg1")),
        close_panel: Some(false),
    }));
    assert_eq!(handoff_items.lock().unwrap().len(), 1);

    // Dispose stop handle
    drop(stop_handoff);

    // Subsequent handoff must not be delivered to unregistered listener
    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(JsonValue::from("msg2")),
        close_panel: Some(false),
    }));
    assert_eq!(
        handoff_items.lock().unwrap().len(),
        1,
        "unregistered handoff listener must not receive subsequent events"
    );

    // Test params Stop cleanup
    Panel::open(Some(PanelOptions::default())).expect("open panel");

    let param_items = Arc::new(Mutex::new(Vec::new()));
    let param_slot = param_items.clone();
    let stop_params = fake.listen_params(move |val| {
        param_slot.lock().unwrap().push(val);
    });

    // Re-launch with new params
    Panel::open(Some(PanelOptions {
        params: Some(JsonValue::from("param1")),
        ..Default::default()
    }))
    .expect("update panel");
    assert_eq!(param_items.lock().unwrap().len(), 1);

    // Dispose params stop handle
    drop(stop_params);

    // Subsequent update must not be delivered to unregistered listener
    Panel::open(Some(PanelOptions {
        params: Some(JsonValue::from("param2")),
        ..Default::default()
    }))
    .expect("update panel again");
    assert_eq!(
        param_items.lock().unwrap().len(),
        1,
        "unregistered params listener must not receive subsequent events"
    );
}

#[test]
fn android_host_buffers_cold_handoff_and_dispatches_warm_handoff() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let host = Arc::new(AndroidPanelHost::new());
    set_backend(Some(host.clone()));

    // 1. Cold start buffering in Rust static memory
    let data1 = JsonValue::from_iter([("coldKey", JsonValue::from("coldVal1"))]);
    let data2 = JsonValue::from_iter([("coldKey", JsonValue::from("coldVal2"))]);

    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(data1.clone()),
        close_panel: Some(false),
    }));
    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(data2.clone()),
        close_panel: Some(false),
    }));

    // Register listener after cold start -> drains queue in FIFO order
    let received = Arc::new(Mutex::new(Vec::new()));
    let slot = received.clone();
    let stop = host.listen_handoff(move |data| {
        slot.lock().unwrap().push(data);
    });

    {
        let items = received.lock().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0], data1);
        assert_eq!(items[1], data2);
    }

    // Warm dispatch -> immediate delivery
    let data3 = JsonValue::from_iter([("warmKey", JsonValue::from("warmVal3"))]);
    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(data3.clone()),
        close_panel: Some(false),
    }));

    {
        let items = received.lock().unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[2], data3);
    }

    // Dispose stop handle
    drop(stop);

    // Further dispatch is not delivered to stopped listener
    let data4 = JsonValue::from_iter([("dropped", JsonValue::Bool(true))]);
    Panel::open_main_app(Some(OpenMainAppOptions {
        params: Some(data4),
        close_panel: Some(false),
    }));
    assert_eq!(received.lock().unwrap().len(), 3);
}

#[test]
fn android_host_param_updates_and_stop_disposal() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let host = Arc::new(AndroidPanelHost::new());
    set_backend(Some(host.clone()));

    let received = Arc::new(Mutex::new(Vec::new()));
    let slot = received.clone();
    let stop = host.listen_params(move |data| {
        slot.lock().unwrap().push(data);
    });

    let p1 = JsonValue::from_iter([("step", JsonValue::from(1))]);
    host.update_params(p1.clone());
    host.dispatch_params(p1.clone());

    assert_eq!(received.lock().unwrap().len(), 1);
    assert_eq!(received.lock().unwrap()[0], p1);

    // Stop listener
    drop(stop);

    let p2 = JsonValue::from_iter([("step", JsonValue::from(2))]);
    host.update_params(p2.clone());
    host.dispatch_params(p2);

    assert_eq!(
        received.lock().unwrap().len(),
        1,
        "stopped listener must not receive subsequent updates"
    );
}
