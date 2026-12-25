use nsh_android_panel::{Panel, PanelError, PanelOptions};
use nsh_core::element::codes;

#[test]
fn non_android_fallback_without_fake_degrades_safely() {
    // Ensure no fake/backend is installed
    nsh_android_panel::set_backend(None);

    assert_eq!(Panel::is_supported(), false);
    assert_eq!(Panel::is_blur_supported(), false);
    assert_eq!(Panel::current(), None);

    // open fails with PanelError::Unavailable
    match Panel::open(None) {
        Err(PanelError::Unavailable) => {}
        other => panic!("expected Err(PanelError::Unavailable), got {other:?}"),
    }

    match Panel::open(Some(PanelOptions::default())) {
        Err(err) => {
            assert_eq!(err, PanelError::Unavailable);
            assert_eq!(err.code(), Some(codes::UNAVAILABLE));
            assert_eq!(err.code(), Some("ERR_FEATURE_UNAVAILABLE_ON_PLATFORM"));
        }
        Ok(()) => panic!("open should fail without backend"),
    }

    // Window controls degrade safely as no-ops
    Panel::close();
    Panel::set_blur(48.0, Some(200));
    Panel::unblur(Some(100));
    Panel::open_main_app(None);

    // Subscriptions degrade safely returning valid Stop handles
    let stop_params = Panel::on_params_change(Default::default());
    let stop_blur = Panel::on_blur_change(Default::default());
    let stop_handoff = Panel::on_main_app_handoff(Default::default());

    // Disposing stop handles is safe and does not panic
    drop(stop_params);
    drop(stop_blur);
    drop(stop_handoff);
}
