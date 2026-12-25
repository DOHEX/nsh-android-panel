use std::sync::{Arc, Mutex};

use nsh_android_panel::{
    AndroidPanelHost, BarAppearance, FakePanelHost, Panel, PanelOptions, SoftInputMode,
};
use nsh_core::{JsonValue, fake::Fake};

static TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn blur_state_transitions_on_open_and_close() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    assert_eq!(Panel::current(), None);
    assert!(Panel::is_blur_supported());

    // Open with custom blur radius
    let opts = PanelOptions {
        blur: Some(true),
        blur_radius_dp: Some(48.0),
        blur_in_ms: Some(400),
        blur_out_ms: Some(250),
        ..Default::default()
    };
    assert!(Panel::open(Some(opts)).is_ok());

    let current = Panel::current().expect("session active");
    assert!(current.blur_enabled);

    let state = fake.call("state", &[]).expect("state");
    assert_eq!(state.get("blurRadiusDp"), Some(&JsonValue::from(48.0)));

    // Close session
    Panel::close();
    assert_eq!(Panel::current(), None);

    let closed_state = fake.call("state", &[]).expect("state");
    assert_eq!(
        closed_state.get("blurRadiusDp"),
        Some(&JsonValue::from(0.0))
    );
}

#[test]
fn runtime_set_blur_and_unblur() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    let opts = PanelOptions {
        blur: Some(true),
        blur_radius_dp: Some(32.0),
        ..Default::default()
    };
    assert!(Panel::open(Some(opts)).is_ok());

    let current = Panel::current().expect("session active");
    assert!(current.blur_enabled);

    // Runtime set_blur to 64dp
    Panel::set_blur(64.0, Some(200));
    assert!(Panel::current().unwrap().blur_enabled);
    let state = fake.call("state", &[]).expect("state");
    assert_eq!(state.get("blurRadiusDp"), Some(&JsonValue::from(64.0)));

    // Runtime unblur
    Panel::unblur(Some(150));
    assert!(!Panel::current().unwrap().blur_enabled);
    let state_unblurred = fake.call("state", &[]).expect("state");
    assert_eq!(
        state_unblurred.get("blurRadiusDp"),
        Some(&JsonValue::from(0.0))
    );

    // Runtime re-blur
    Panel::set_blur(24.0, None);
    assert!(Panel::current().unwrap().blur_enabled);
    let state_reblurred = fake.call("state", &[]).expect("state");
    assert_eq!(
        state_reblurred.get("blurRadiusDp"),
        Some(&JsonValue::from(24.0))
    );

    // Negative radius clamped to 0.0
    Panel::set_blur(-10.0, None);
    assert!(!Panel::current().unwrap().blur_enabled);
    let state_neg = fake.call("state", &[]).expect("state");
    assert_eq!(state_neg.get("blurRadiusDp"), Some(&JsonValue::from(0.0)));

    Panel::close();
}

#[test]
fn blur_change_listeners_and_stop_disposal() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    let events = Arc::new(Mutex::new(Vec::new()));
    let slot = events.clone();
    let stop_blur = fake.listen_blur(move |enabled| {
        slot.lock().unwrap().push(enabled);
    });

    // Simulate system battery saver toggles
    fake.call("emitBlurChange", &[JsonValue::Bool(false)])
        .expect("emitBlurChange false");
    fake.call("emitBlurChange", &[JsonValue::Bool(true)])
        .expect("emitBlurChange true");

    {
        let ev = events.lock().unwrap();
        assert_eq!(*ev, vec![false, true]);
    }

    // Unsubscribe listener
    drop(stop_blur);

    // Further events should not be received
    fake.call("emitBlurChange", &[JsonValue::Bool(false)])
        .expect("emitBlurChange false");

    {
        let ev = events.lock().unwrap();
        assert_eq!(*ev, vec![false, true]);
    }
}

#[test]
fn system_policy_toggle_adapts_current_panel_blur() {
    let _lock = TEST_LOCK.lock().unwrap();
    let fake = Arc::new(FakePanelHost::default());
    fake.install();

    let opts = PanelOptions {
        blur: Some(true),
        blur_radius_dp: Some(32.0),
        ..Default::default()
    };
    assert!(Panel::open(Some(opts)).is_ok());
    assert!(Panel::current().unwrap().blur_enabled);

    // System disables cross-window blur (e.g. Battery Saver turned on)
    fake.call("setBlurSupported", &[JsonValue::Bool(false)])
        .expect("setBlurSupported false");
    assert!(!Panel::is_blur_supported());
    assert!(!Panel::current().unwrap().blur_enabled);

    // System re-enables cross-window blur (e.g. Battery Saver turned off)
    fake.call("setBlurSupported", &[JsonValue::Bool(true)])
        .expect("setBlurSupported true");
    assert!(Panel::is_blur_supported());
    assert!(Panel::current().unwrap().blur_enabled);

    Panel::close();
}

#[test]
fn window_options_defaults_and_normalization() {
    let default_opts = PanelOptions::default();
    assert!(default_opts.blur());
    assert_eq!(default_opts.blur_radius_dp(), 32.0);
    assert_eq!(default_opts.blur_in_ms(), 300);
    assert_eq!(default_opts.blur_out_ms(), 200);
    assert_eq!(default_opts.dim_amount(), 0.0);
    assert_eq!(default_opts.status_bar_appearance(), BarAppearance::Auto);
    assert_eq!(
        default_opts.navigation_bar_appearance(),
        BarAppearance::Auto
    );
    assert_eq!(default_opts.soft_input_mode(), SoftInputMode::AdjustResize);
    assert!(!default_opts.show_when_locked());
    assert!(!default_opts.close_on_stop());
    assert!(!default_opts.system_transition());

    // Custom options with clamped dim_amount
    let custom = PanelOptions {
        dim_amount: Some(1.8), // Clamped to 1.0
        blur: Some(false),
        status_bar_appearance: Some(BarAppearance::Light),
        navigation_bar_appearance: Some(BarAppearance::Dark),
        soft_input_mode: Some(SoftInputMode::AdjustPan),
        show_when_locked: Some(true),
        close_on_stop: Some(true),
        system_transition: Some(true),
        ..Default::default()
    };
    assert_eq!(custom.dim_amount(), 1.0);
    assert!(!custom.blur());
    assert_eq!(custom.status_bar_appearance(), BarAppearance::Light);
    assert_eq!(custom.navigation_bar_appearance(), BarAppearance::Dark);
    assert_eq!(custom.soft_input_mode(), SoftInputMode::AdjustPan);
    assert!(custom.show_when_locked());
    assert!(custom.close_on_stop());
    assert!(custom.system_transition());
}

#[test]
fn android_panel_host_direct_state_and_blur_controls() {
    use nsh_android_panel::PanelHost;

    let host = AndroidPanelHost::new();
    assert!(host.is_supported());
    assert!(host.is_blur_supported());
    assert_eq!(host.blur_radius_dp(), 32.0);
    assert_eq!(host.current(), None);

    // Open session
    let opts = PanelOptions {
        blur: Some(true),
        blur_radius_dp: Some(40.0),
        ..Default::default()
    };
    assert!(host.open(opts).is_ok());

    let ctx = host.current().expect("session active");
    assert!(ctx.blur_enabled);
    assert_eq!(host.blur_radius_dp(), 40.0);

    // Runtime set_blur
    host.set_blur(60.0, Some(200));
    assert_eq!(host.blur_radius_dp(), 60.0);
    assert!(host.current().unwrap().blur_enabled);

    // Runtime unblur
    host.unblur(Some(100));
    assert_eq!(host.blur_radius_dp(), 0.0);
    assert!(!host.current().unwrap().blur_enabled);

    // System policy toggle
    host.dispatch_blur_change(false);
    assert!(!host.is_blur_supported());

    host.dispatch_blur_change(true);
    assert!(host.is_blur_supported());

    // Close session
    host.close();
    assert_eq!(host.current(), None);
    assert_eq!(host.blur_radius_dp(), 0.0);
}
