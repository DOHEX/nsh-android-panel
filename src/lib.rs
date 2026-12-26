#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

#[cfg(any(target_os = "android", test))]
mod android;
mod context;
mod fake;
mod host;
mod js;
mod types;

use std::sync::Arc;

use nsh_core::{JsonValue, element::Stop, prelude::*};

pub use self::{
    context::{PANEL_NAMESPACE_KEY, encode_context, encode_into_host_params, parse_context},
    fake::{FAKE_NAME, FakePanelHost, FakeSession, MainAppLaunch},
    host::{PanelFuture, PanelHost, PanelResult, set_host},
    types::{
        BarAppearance, DEFAULT_BLUR_IN_MS, DEFAULT_BLUR_OUT_MS, DEFAULT_BLUR_RADIUS_DP,
        DEFAULT_DIM_AMOUNT, OpenMainAppOptions, PanelContext, PanelError, PanelOptions,
        PanelSource, SoftInputMode,
    },
};

/// Cross-platform entry point for inspecting and controlling a transparent **Panel Host**.
pub struct Panel;

impl Panel {
    /// Returns whether presenting a **Panel** is supported on the current target.
    pub fn is_supported() -> bool {
        host::current_host().is_supported()
    }

    /// Returns whether **Cross-Window Blur** is currently supported and enabled.
    pub fn is_blur_supported() -> bool {
        host::current_host().is_blur_supported()
    }

    /// Parses a **Panel Context** from `host_params` under [`PANEL_NAMESPACE_KEY`].
    pub fn parse_context(host_params: &JsonValue) -> Option<PanelContext> {
        context::parse_context(host_params)
    }

    /// Encodes `context` under [`PANEL_NAMESPACE_KEY`].
    pub fn encode_context(context: &PanelContext) -> JsonValue {
        context::encode_context(context)
    }

    /// Returns the active **Panel Context** for the current **Panel Session**, if any.
    pub fn current() -> Option<PanelContext> {
        host::current_host().current()
    }

    /// Opens a **Panel Session**, or re-launches and updates the active one.
    pub async fn open(options: PanelOptions) -> PanelResult {
        host::current_host().open(options.normalized()).await
    }

    /// Closes the active **Panel Session** (no-op when unsupported or already closed).
    pub async fn close() -> PanelResult {
        host::current_host().close().await
    }

    /// Animates **Cross-Window Blur** behind the active **Panel** to `radius_dp`.
    pub async fn set_blur(radius_dp: f32, duration_ms: Option<u32>) -> PanelResult {
        let clamped = types::clamp_non_negative(radius_dp);
        host::current_host().set_blur(clamped, duration_ms).await
    }

    /// Clears **Cross-Window Blur** behind the active **Panel**.
    pub async fn unblur(duration_ms: Option<u32>) -> PanelResult {
        host::current_host().unblur(duration_ms).await
    }

    /// Launches the primary application Activity and optionally queues a **Main App Handoff**.
    pub async fn open_main_app(options: OpenMainAppOptions) -> PanelResult {
        host::current_host().open_main_app(options).await
    }

    /// Subscribes to updated caller `params` when an active **Panel Session** is re-launched.
    pub fn on_params_change(listener: impl Fn(JsonValue) + 'static) -> Stop {
        host::subscribe_rust(host::EventKind::ParamsChange, move |event| {
            if let host::PanelEvent::ParamsChange(params) = event {
                listener(params);
            }
        })
    }

    /// Subscribes to live **Cross-Window Blur** availability changes.
    pub fn on_blur_change(listener: impl Fn(bool) + 'static) -> Stop {
        host::subscribe_rust(host::EventKind::BlurChange, move |event| {
            if let host::PanelEvent::BlurChange(enabled) = event {
                listener(enabled);
            }
        })
    }

    /// Subscribes to **Main App Handoff** payloads (draining queued cold-start payloads in order).
    pub fn on_main_app_handoff(listener: impl Fn(JsonValue) + 'static) -> Stop {
        host::subscribe_rust(host::EventKind::MainAppHandoff, move |event| {
            if let host::PanelEvent::MainAppHandoff(params) = event {
                listener(params);
            }
        })
    }
}

#[native_module("nsh-android-panel")]
fn native(registry: &mut Registry) {
    registry
        .module::<js::PanelModule>()
        .fake(FAKE_NAME, Arc::new(FakePanelHost::new()));
}
