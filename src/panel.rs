use nsh_core::{
    JsonValue,
    element::{Callback, Stop},
    prelude::*,
};

use crate::{
    seam::backend,
    types::{OpenMainAppOptions, PanelContext, PanelError, PanelOptions},
};

/// Transparent overlay panel activity host with cross-window blur for Android NSH apps.
#[module]
pub struct Panel;

#[module]
impl Panel {
    /// Whether the transparent overlay panel is supported on this platform (Android only).
    pub fn is_supported() -> bool {
        backend().map(|b| b.is_supported()).unwrap_or(false)
    }

    /// Whether native cross-window blur behind the panel window is supported (Android 12+ / API 31+).
    pub fn is_blur_supported() -> bool {
        backend().map(|b| b.is_blur_supported()).unwrap_or(false)
    }

    /// Synchronously parses and decodes the namespaced panel context from host params.
    ///
    /// Reads the reserved `"nshPanel"` key, returning `None` if absent or malformed.
    pub fn parse_context(host_params: Option<JsonValue>) -> Option<PanelContext> {
        PanelContext::from_host_params(host_params.as_ref())
    }

    /// Opens or updates a transparent overlay panel session with the specified options.
    ///
    /// On non-Android targets with no fake installed, fails with [`PanelError::Unavailable`]
    /// (`ERR_FEATURE_UNAVAILABLE_ON_PLATFORM`).
    pub fn open(options: Option<PanelOptions>) -> Result<(), PanelError> {
        if let Some(backend) = backend() {
            backend.open(options.unwrap_or_default())
        } else {
            Err(PanelError::Unavailable)
        }
    }

    /// Closes and finishes the active panel session activity.
    pub fn close() {
        if let Some(backend) = backend() {
            backend.close();
        }
    }

    /// Sets the target cross-window blur radius in density-independent pixels with optional transition duration.
    pub fn set_blur(radius_dp: f32, duration_ms: Option<u32>) {
        if let Some(backend) = backend() {
            backend.set_blur(radius_dp, duration_ms);
        }
    }

    /// Smoothly animates and clears the background cross-window blur radius.
    pub fn unblur(duration_ms: Option<u32>) {
        if let Some(backend) = backend() {
            backend.unblur(duration_ms);
        }
    }

    /// Brings the main application Activity to the foreground and delivers optional handoff parameters.
    pub fn open_main_app(options: Option<OpenMainAppOptions>) {
        if let Some(backend) = backend() {
            backend.open_main_app(options.unwrap_or_default());
        }
    }

    /// Registers a listener invoked when parameters change for the active panel session.
    pub fn on_params_change(listener: Callback<JsonValue>) -> Stop {
        if let Some(backend) = backend() {
            backend.on_params_change(listener)
        } else {
            Stop::default()
        }
    }

    /// Registers a listener invoked when system cross-window blur availability changes.
    pub fn on_blur_change(listener: Callback<bool>) -> Stop {
        if let Some(backend) = backend() {
            backend.on_blur_change(listener)
        } else {
            Stop::default()
        }
    }

    /// Registers a listener on the main application to receive parameter handoffs from panel sessions.
    pub fn on_main_app_handoff(listener: Callback<JsonValue>) -> Stop {
        if let Some(backend) = backend() {
            backend.on_main_app_handoff(listener)
        } else {
            Stop::default()
        }
    }
}

impl Panel {
    /// Returns the active Panel Context if currently running within an active panel session.
    pub fn current() -> Option<PanelContext> {
        backend().and_then(|b| b.current())
    }
}
