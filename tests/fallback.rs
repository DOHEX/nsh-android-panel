use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

use nsh_android_panel::{
    OpenMainAppOptions, Panel, PanelContext, PanelError, PanelOptions, PanelSource, encode_context,
};
use nsh_core::JsonValue;

fn block_on_ready<F: Future>(future: F) -> F::Output {
    let mut cx = Context::from_waker(Waker::noop());
    match pin!(future).poll(&mut cx) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("fallback future unexpectedly remained pending"),
    }
}

#[test]
fn non_android_default_reports_unsupported_and_no_active_context() {
    assert!(!Panel::is_supported());
    assert!(!Panel::is_blur_supported());
    assert_eq!(Panel::current(), None);
}

#[test]
fn parse_context_works_as_pure_function_without_host() {
    let context = PanelContext {
        id: "panel-pure".to_owned(),
        source: PanelSource::InApp,
        blur_enabled: false,
        params: Some(JsonValue::from_iter([("k", JsonValue::from("v"))])),
        action: None,
        text: None,
        subject: None,
    };
    let encoded = encode_context(&context);
    assert_eq!(Panel::parse_context(&encoded), Some(context));
}

#[test]
fn open_returns_unavailable_error_with_standard_code() {
    let err = block_on_ready(Panel::open(PanelOptions::default()))
        .expect_err("open must fail when no Panel Host is available");
    assert_eq!(err, PanelError::Unavailable);
    assert_eq!(err.code(), "ERR_FEATURE_UNAVAILABLE_ON_PLATFORM");
    assert_eq!(
        err.to_js().code(),
        Some("ERR_FEATURE_UNAVAILABLE_ON_PLATFORM")
    );
}

#[test]
fn window_controls_degrade_safely_to_no_ops() {
    assert_eq!(block_on_ready(Panel::close()), Ok(()));
    assert_eq!(block_on_ready(Panel::set_blur(24.0, Some(150))), Ok(()));
    assert_eq!(block_on_ready(Panel::unblur(None)), Ok(()));
    assert_eq!(
        block_on_ready(Panel::open_main_app(OpenMainAppOptions::default())),
        Ok(())
    );
}

#[test]
fn subscriptions_return_valid_stop_handles_when_unsupported() {
    let stop_params = Panel::on_params_change(|_| {});
    let stop_blur = Panel::on_blur_change(|_| {});
    let stop_handoff = Panel::on_main_app_handoff(|_| {});
    drop(stop_params);
    drop(stop_blur);
    drop(stop_handoff);
}
