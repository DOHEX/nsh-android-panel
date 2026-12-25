//! Android platform host adapter and JNI bridge for transparent overlay panel activities.

use std::{
    ffi::c_void,
    sync::{Arc, Mutex, OnceLock},
};

use nsh_core::{
    JsonValue,
    element::{Callback, Stop},
};

use crate::{
    seam::PanelHost,
    types::{OpenMainAppOptions, PanelContext, PanelError, PanelOptions, PanelSource},
};

static ANDROID_HOST: OnceLock<Arc<AndroidPanelHost>> = OnceLock::new();

/// Returns the singleton instance of the Android panel host adapter.
pub fn android_host() -> Arc<AndroidPanelHost> {
    ANDROID_HOST
        .get_or_init(|| Arc::new(AndroidPanelHost::new()))
        .clone()
}

#[derive(Default)]
struct AndroidState {
    current: Option<PanelContext>,
    blur_supported: bool,
    blur_radius_dp: f32,
    params_listeners: Vec<(u64, Callback<JsonValue>)>,
    blur_listeners: Vec<(u64, Callback<bool>)>,
    handoff_listeners: Vec<(u64, Callback<JsonValue>)>,
    handoff_queue: Vec<JsonValue>,
    next_id: u64,
}

/// The platform host adapter implementation for Android transparent overlay panel Activities.
#[derive(Clone)]
pub struct AndroidPanelHost {
    state: Arc<Mutex<AndroidState>>,
}

impl Default for AndroidPanelHost {
    fn default() -> Self {
        Self::new()
    }
}

impl AndroidPanelHost {
    /// Creates a new Android panel host adapter.
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(AndroidState {
                blur_supported: true,
                blur_radius_dp: 32.0,
                ..Default::default()
            })),
        }
    }

    /// Sets the active panel context from native JNI startup.
    pub fn set_current_context(&self, context: Option<PanelContext>) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.current = context;
    }

    /// Returns the current blur radius in DP tracked by the Android host.
    pub fn blur_radius_dp(&self) -> f32 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .blur_radius_dp
    }

    /// Dispatches updated parameters received from onNewIntent to active listeners.
    pub fn dispatch_params(&self, params: JsonValue) {
        let listeners = {
            let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            s.params_listeners.clone()
        };
        for (_, cb) in listeners {
            cb.post(params.clone());
        }
    }

    /// Dispatches blur change notifications to active listeners.
    pub fn dispatch_blur_change(&self, blur_enabled: bool) {
        let listeners = {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            s.blur_supported = blur_enabled;
            if let Some(ref mut ctx) = s.current {
                ctx.blur_enabled = blur_enabled && s.blur_radius_dp > 0.0;
            }
            s.blur_listeners.clone()
        };
        for (_, cb) in listeners {
            cb.post(blur_enabled);
        }
    }
}

impl PanelHost for AndroidPanelHost {
    fn is_supported(&self) -> bool {
        true
    }

    fn is_blur_supported(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .blur_supported
    }

    fn open(&self, options: PanelOptions) -> Result<(), PanelError> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = format!("panel-{}", s.next_id);
        s.next_id += 1;
        let blur_enabled = options.blur() && s.blur_supported;
        s.blur_radius_dp = if blur_enabled {
            options.blur_radius_dp()
        } else {
            0.0
        };
        let ctx = PanelContext {
            id,
            source: PanelSource::App,
            blur_enabled,
            action: None,
            text: None,
            subject: None,
            params: options.params,
        };
        s.current = Some(ctx);
        Ok(())
    }

    fn close(&self) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.current = None;
        s.blur_radius_dp = 0.0;
    }

    fn set_blur(&self, radius_dp: f32, _duration_ms: Option<u32>) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let clamped = radius_dp.max(0.0);
        s.blur_radius_dp = clamped;
        if let Some(ref mut ctx) = s.current {
            ctx.blur_enabled = clamped > 0.0 && s.blur_supported;
        }
    }

    fn unblur(&self, _duration_ms: Option<u32>) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.blur_radius_dp = 0.0;
        if let Some(ref mut ctx) = s.current {
            ctx.blur_enabled = false;
        }
    }

    fn open_main_app(&self, options: OpenMainAppOptions) {
        if options.close_panel() {
            self.close();
        }
        if let Some(params) = options.params {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if s.handoff_listeners.is_empty() {
                s.handoff_queue.push(params);
            } else {
                for (_, cb) in &s.handoff_listeners {
                    cb.post(params.clone());
                }
            }
        }
    }

    fn on_params_change(&self, listener: Callback<JsonValue>) -> Stop {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = s.next_id;
        s.next_id += 1;
        s.params_listeners.push((id, listener));
        let weak = Arc::downgrade(&self.state);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.params_listeners.retain(|(i, _)| *i != id);
            }
        })
    }

    fn on_blur_change(&self, listener: Callback<bool>) -> Stop {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = s.next_id;
        s.next_id += 1;
        s.blur_listeners.push((id, listener));
        let weak = Arc::downgrade(&self.state);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.blur_listeners.retain(|(i, _)| *i != id);
            }
        })
    }

    fn on_main_app_handoff(&self, listener: Callback<JsonValue>) -> Stop {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = s.next_id;
        s.next_id += 1;
        s.handoff_listeners.push((id, listener.clone()));
        let queued = std::mem::take(&mut s.handoff_queue);
        for item in queued {
            listener.post(item);
        }
        let weak = Arc::downgrade(&self.state);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.handoff_listeners.retain(|(i, _)| *i != id);
            }
        })
    }

    fn current(&self) -> Option<PanelContext> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current
            .clone()
    }
}

// JNI bridge exports matching io.github.dohex.nsh.panel.PanelBridge

/// JNI entry point called by `PanelBridge.nativeOnPanelCreated(String, String)`.
#[no_mangle]
pub unsafe extern "C" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnPanelCreated(
    _env: *mut c_void,
    _class: *mut c_void,
    _panel_id: *mut c_void,
    _context_json: *mut c_void,
) {
}

/// JNI entry point called by `PanelBridge.nativeOnPanelDestroyed(String)`.
#[no_mangle]
pub unsafe extern "C" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnPanelDestroyed(
    _env: *mut c_void,
    _class: *mut c_void,
    _panel_id: *mut c_void,
) {
    android_host().set_current_context(None);
}

/// JNI entry point called by `PanelBridge.nativeOnParamsChanged(String, String)`.
#[no_mangle]
pub unsafe extern "C" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnParamsChanged(
    _env: *mut c_void,
    _class: *mut c_void,
    _panel_id: *mut c_void,
    _params_json: *mut c_void,
) {
}

/// JNI entry point called by `PanelBridge.nativeOnBlurChanged(boolean)`.
#[no_mangle]
pub unsafe extern "C" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnBlurChanged(
    _env: *mut c_void,
    _class: *mut c_void,
    blur_enabled: u8,
) {
    android_host().dispatch_blur_change(blur_enabled != 0);
}
