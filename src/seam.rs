use std::sync::{Arc, RwLock};

use nsh_core::{
    JsonValue,
    element::{Callback, Stop},
};

use crate::types::{OpenMainAppOptions, PanelContext, PanelError, PanelOptions};

/// The platform host adapter trait for transparent overlay panel activities.
pub trait PanelHost: Send + Sync {
    /// Whether the transparent overlay panel is supported on this platform.
    fn is_supported(&self) -> bool;

    /// Whether native cross-window blur behind the panel window is supported.
    fn is_blur_supported(&self) -> bool;

    /// Opens or updates a transparent overlay panel session with the specified options.
    fn open(&self, options: PanelOptions) -> Result<(), PanelError>;

    /// Closes and finishes the active panel session activity.
    fn close(&self);

    /// Sets the target cross-window blur radius in density-independent pixels with optional duration.
    fn set_blur(&self, radius_dp: f32, duration_ms: Option<u32>);

    /// Smoothly animates and clears the background cross-window blur radius.
    fn unblur(&self, duration_ms: Option<u32>);

    /// Brings the main application Activity to the foreground and delivers optional handoff parameters.
    fn open_main_app(&self, options: OpenMainAppOptions);

    /// Registers a listener invoked when parameters change for the active panel session.
    fn on_params_change(&self, listener: Callback<JsonValue>) -> Stop;

    /// Registers a listener invoked when system cross-window blur availability changes.
    fn on_blur_change(&self, listener: Callback<bool>) -> Stop;

    /// Registers a listener on the main application to receive parameter handoffs from panel sessions.
    fn on_main_app_handoff(&self, listener: Callback<JsonValue>) -> Stop;

    /// Returns the active Panel Context if currently running within an active panel session.
    fn current(&self) -> Option<PanelContext>;
}

/// Process-wide slot holding the active platform host adapter.
static BACKEND: RwLock<Option<Arc<dyn PanelHost>>> = RwLock::new(None);

/// Answers every Panel operation with `backend` from now on (`None` restores non-Android fallback).
pub fn set_backend(backend: Option<Arc<dyn PanelHost>>) {
    *BACKEND.write().unwrap_or_else(|e| e.into_inner()) = backend;
}

/// Returns the currently installed platform host adapter, if any.
pub fn backend() -> Option<Arc<dyn PanelHost>> {
    BACKEND.read().unwrap_or_else(|e| e.into_inner()).clone()
}
