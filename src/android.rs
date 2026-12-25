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

type RustListener<A> = Arc<dyn Fn(A) + Send + Sync + 'static>;

#[derive(Default)]
struct AndroidState {
    current: Option<PanelContext>,
    blur_supported: bool,
    blur_radius_dp: f32,
    params_callbacks: Vec<(u64, Callback<JsonValue>)>,
    params_listeners: Vec<(u64, RustListener<JsonValue>)>,
    blur_callbacks: Vec<(u64, Callback<bool>)>,
    blur_listeners: Vec<(u64, RustListener<bool>)>,
    handoff_callbacks: Vec<(u64, Callback<JsonValue>)>,
    handoff_listeners: Vec<(u64, RustListener<JsonValue>)>,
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

    /// Updates caller parameters on the active panel context.
    pub fn update_params(&self, params: JsonValue) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref mut current) = s.current {
            current.params = if params.is_null() { None } else { Some(params) };
        }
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
        let (callbacks, listeners) = {
            let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (s.params_callbacks.clone(), s.params_listeners.clone())
        };
        for (_, cb) in callbacks {
            cb.post(params.clone());
        }
        for (_, listener) in listeners {
            listener(params.clone());
        }
    }

    /// Dispatches blur change notifications to active listeners.
    pub fn dispatch_blur_change(&self, blur_enabled: bool) {
        let (callbacks, listeners) = {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            s.blur_supported = blur_enabled;
            if let Some(ref mut ctx) = s.current {
                ctx.blur_enabled = blur_enabled && s.blur_radius_dp > 0.0;
            }
            (s.blur_callbacks.clone(), s.blur_listeners.clone())
        };
        for (_, cb) in callbacks {
            cb.post(blur_enabled);
        }
        for (_, listener) in listeners {
            listener(blur_enabled);
        }
    }

    /// Dispatches handoff parameters to registered listeners, or buffers in cold start queue.
    pub fn dispatch_handoff(&self, params: JsonValue) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if s.handoff_callbacks.is_empty() && s.handoff_listeners.is_empty() {
            s.handoff_queue.push(params);
        } else {
            let callbacks = s.handoff_callbacks.clone();
            let listeners = s.handoff_listeners.clone();
            drop(s);
            for (_, cb) in callbacks {
                cb.post(params.clone());
            }
            for (_, listener) in listeners {
                listener(params.clone());
            }
        }
    }

    /// Registers a Rust listener for parameter changes.
    pub fn listen_params(&self, f: impl Fn(JsonValue) + Send + Sync + 'static) -> Stop {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = s.next_id;
        s.next_id += 1;
        s.params_listeners.push((id, Arc::new(f)));
        let weak = Arc::downgrade(&self.state);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.params_listeners.retain(|(i, _)| *i != id);
            }
        })
    }

    /// Registers a Rust listener for main app handoff payloads, draining any queued cold start items.
    pub fn listen_handoff(&self, f: impl Fn(JsonValue) + Send + Sync + 'static) -> Stop {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = s.next_id;
        s.next_id += 1;
        let listener: RustListener<JsonValue> = Arc::new(f);
        s.handoff_listeners.push((id, listener.clone()));
        let queued = std::mem::take(&mut s.handoff_queue);
        drop(s);
        for item in queued {
            listener(item);
        }
        let weak = Arc::downgrade(&self.state);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.handoff_listeners.retain(|(i, _)| *i != id);
            }
        })
    }

    /// Registers a Rust listener for blur changes.
    pub fn listen_blur(&self, f: impl Fn(bool) + Send + Sync + 'static) -> Stop {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = s.next_id;
        s.next_id += 1;
        s.blur_listeners.push((id, Arc::new(f)));
        let weak = Arc::downgrade(&self.state);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.blur_listeners.retain(|(i, _)| *i != id);
            }
        })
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
        if let Some(params) = options.params {
            self.dispatch_handoff(params);
        }
        if options.close_panel() {
            self.close();
        }
    }

    fn on_params_change(&self, listener: Callback<JsonValue>) -> Stop {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = s.next_id;
        s.next_id += 1;
        s.params_callbacks.push((id, listener));
        let weak = Arc::downgrade(&self.state);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.params_callbacks.retain(|(i, _)| *i != id);
            }
        })
    }

    fn on_blur_change(&self, listener: Callback<bool>) -> Stop {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = s.next_id;
        s.next_id += 1;
        s.blur_callbacks.push((id, listener));
        let weak = Arc::downgrade(&self.state);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.blur_callbacks.retain(|(i, _)| *i != id);
            }
        })
    }

    fn on_main_app_handoff(&self, listener: Callback<JsonValue>) -> Stop {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = s.next_id;
        s.next_id += 1;
        s.handoff_callbacks.push((id, listener.clone()));
        let queued = std::mem::take(&mut s.handoff_queue);
        drop(s);
        for item in queued {
            listener.post(item);
        }
        let weak = Arc::downgrade(&self.state);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.handoff_callbacks.retain(|(i, _)| *i != id);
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

/// Helper safely extracting a UTF-8 string from a Java `jstring`.
unsafe fn jstring_to_string(env: *mut c_void, jstr: *mut c_void) -> Option<String> {
    if env.is_null() || jstr.is_null() {
        return None;
    }
    let vtable = *(env as *mut *mut *const ());
    let get_string_utf_chars: unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *mut u8,
    ) -> *const std::ffi::c_char = std::mem::transmute(*vtable.add(169));
    let release_string_utf_chars: unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *const std::ffi::c_char,
    ) = std::mem::transmute(*vtable.add(170));

    let chars = get_string_utf_chars(env, jstr, std::ptr::null_mut());
    if chars.is_null() {
        return None;
    }
    let s = std::ffi::CStr::from_ptr(chars)
        .to_str()
        .ok()
        .map(|s| s.to_string());
    release_string_utf_chars(env, jstr, chars);
    s
}

/// JNI entry point called by `PanelBridge.nativeOnPanelCreated(String, String)`.
#[no_mangle]
pub unsafe extern "C" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnPanelCreated(
    env: *mut c_void,
    _class: *mut c_void,
    _panel_id: *mut c_void,
    context_json: *mut c_void,
) {
    if let Some(json_str) = jstring_to_string(env, context_json) {
        if let Ok(value) = serde_json::from_str::<JsonValue>(&json_str) {
            let ctx = PanelContext::from_host_params(Some(&value));
            android_host().set_current_context(ctx);
        }
    }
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
    env: *mut c_void,
    _class: *mut c_void,
    _panel_id: *mut c_void,
    params_json: *mut c_void,
) {
    if let Some(json_str) = jstring_to_string(env, params_json) {
        let value = serde_json::from_str(&json_str).unwrap_or(JsonValue::Null);
        android_host().update_params(value.clone());
        android_host().dispatch_params(value);
    }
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
