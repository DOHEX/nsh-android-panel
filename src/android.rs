//! Android platform host adapter and JNI bridge for transparent overlay panel activities.

use std::{
    ffi::c_void,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicPtr, Ordering},
    },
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

// JavaVM vtable indices
const JNI_ATTACH_CURRENT_THREAD_INDEX: usize = 4;
const JNI_DETACH_CURRENT_THREAD_INDEX: usize = 5;
const JNI_GET_ENV_INDEX: usize = 6;

// JNIEnv vtable indices
const JNI_FIND_CLASS_INDEX: usize = 6;
const JNI_EXCEPTION_CLEAR_INDEX: usize = 17;
const JNI_DELETE_LOCAL_REF_INDEX: usize = 23;
const JNI_GET_STATIC_METHOD_ID_INDEX: usize = 113;
const JNI_CALL_STATIC_BOOLEAN_METHOD_INDEX: usize = 117;
const JNI_CALL_STATIC_VOID_METHOD_INDEX: usize = 141;
const JNI_NEW_STRING_UTF_INDEX: usize = 167;
const JNI_GET_STRING_UTF_CHARS_INDEX: usize = 169;
const JNI_RELEASE_STRING_UTF_CHARS_INDEX: usize = 170;
const JNI_GET_JAVA_VM_INDEX: usize = 219;

const JNI_VERSION_1_6: i32 = 0x00010006;
const JNI_OK: i32 = 0;
const JNI_EDETACHED: i32 = -2;

static JAVA_VM: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

unsafe fn store_java_vm_from_env(env: *mut c_void) {
    if env.is_null() {
        return;
    }
    if !JAVA_VM.load(Ordering::Acquire).is_null() {
        return;
    }
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let get_java_vm: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
            std::mem::transmute(*vtable.add(JNI_GET_JAVA_VM_INDEX));
        let mut vm: *mut c_void = std::ptr::null_mut();
        if get_java_vm(env, &mut vm) == JNI_OK && !vm.is_null() {
            JAVA_VM.store(vm, Ordering::Release);
        }
    }
}

struct JniEnvGuard {
    env: *mut c_void,
    should_detach: bool,
}

impl Drop for JniEnvGuard {
    fn drop(&mut self) {
        if self.should_detach {
            let vm = JAVA_VM.load(Ordering::Acquire);
            if !vm.is_null() {
                unsafe {
                    let vtable = *(vm as *mut *mut *const ());
                    let detach: unsafe extern "system" fn(*mut c_void) -> i32 =
                        std::mem::transmute(*vtable.add(JNI_DETACH_CURRENT_THREAD_INDEX));
                    detach(vm);
                }
            }
        }
    }
}

fn get_jni_env() -> Option<JniEnvGuard> {
    let vm = JAVA_VM.load(Ordering::Acquire);
    if vm.is_null() {
        return None;
    }
    unsafe {
        let vtable = *(vm as *mut *mut *const ());
        let get_env: unsafe extern "system" fn(*mut c_void, *mut *mut c_void, i32) -> i32 =
            std::mem::transmute(*vtable.add(JNI_GET_ENV_INDEX));
        let mut env: *mut c_void = std::ptr::null_mut();
        let res = get_env(vm, &mut env, JNI_VERSION_1_6);
        if res == JNI_OK && !env.is_null() {
            return Some(JniEnvGuard {
                env,
                should_detach: false,
            });
        }
        if res == JNI_EDETACHED {
            let attach: unsafe extern "system" fn(
                *mut c_void,
                *mut *mut c_void,
                *mut c_void,
            ) -> i32 = std::mem::transmute(*vtable.add(JNI_ATTACH_CURRENT_THREAD_INDEX));
            let mut env: *mut c_void = std::ptr::null_mut();
            if attach(vm, &mut env, std::ptr::null_mut()) == JNI_OK && !env.is_null() {
                return Some(JniEnvGuard {
                    env,
                    should_detach: true,
                });
            }
        }
    }
    None
}

unsafe fn string_to_jstring(env: *mut c_void, s: &str) -> *mut c_void {
    if env.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(c_str) = std::ffi::CString::new(s) else {
        return std::ptr::null_mut();
    };
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let new_string_utf: unsafe extern "system" fn(
            *mut c_void,
            *const std::ffi::c_char,
        ) -> *mut c_void = std::mem::transmute(*vtable.add(JNI_NEW_STRING_UTF_INDEX));
        new_string_utf(env, c_str.as_ptr())
    }
}

unsafe fn delete_local_ref(env: *mut c_void, obj: *mut c_void) {
    if env.is_null() || obj.is_null() {
        return;
    }
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let delete: unsafe extern "system" fn(*mut c_void, *mut c_void) =
            std::mem::transmute(*vtable.add(JNI_DELETE_LOCAL_REF_INDEX));
        delete(env, obj);
    }
}

unsafe fn find_bridge_class(env: *mut c_void) -> Option<*mut c_void> {
    let Ok(class_name) = std::ffi::CString::new("io/github/dohex/nsh/panel/PanelBridge") else {
        return None;
    };
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let find_class: unsafe extern "system" fn(
            *mut c_void,
            *const std::ffi::c_char,
        ) -> *mut c_void = std::mem::transmute(*vtable.add(JNI_FIND_CLASS_INDEX));
        let class_obj = find_class(env, class_name.as_ptr());
        if class_obj.is_null() {
            let exception_clear: unsafe extern "system" fn(*mut c_void) =
                std::mem::transmute(*vtable.add(JNI_EXCEPTION_CLEAR_INDEX));
            exception_clear(env);
            None
        } else {
            Some(class_obj)
        }
    }
}

fn jni_is_blur_supported() -> Option<bool> {
    let guard = get_jni_env()?;
    let env = guard.env;
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let clazz = find_bridge_class(env)?;
        let method_name = std::ffi::CString::new("isBlurSupported").ok()?;
        let sig = std::ffi::CString::new("()Z").ok()?;
        let get_method: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *const std::ffi::c_char,
            *const std::ffi::c_char,
        ) -> *mut c_void = std::mem::transmute(*vtable.add(JNI_GET_STATIC_METHOD_ID_INDEX));
        let method_id = get_method(env, clazz, method_name.as_ptr(), sig.as_ptr());
        if method_id.is_null() {
            delete_local_ref(env, clazz);
            return None;
        }
        let call_boolean: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> u8 =
            std::mem::transmute(*vtable.add(JNI_CALL_STATIC_BOOLEAN_METHOD_INDEX));
        let result = call_boolean(env, clazz, method_id);
        delete_local_ref(env, clazz);
        Some(result != 0)
    }
}

fn jni_open_panel(options_json: &str) {
    let Some(guard) = get_jni_env() else { return };
    let env = guard.env;
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let Some(clazz) = find_bridge_class(env) else {
            return;
        };
        let Ok(method_name) = std::ffi::CString::new("openPanel") else {
            delete_local_ref(env, clazz);
            return;
        };
        let Ok(sig) = std::ffi::CString::new("(Ljava/lang/String;)V") else {
            delete_local_ref(env, clazz);
            return;
        };
        let get_method: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *const std::ffi::c_char,
            *const std::ffi::c_char,
        ) -> *mut c_void = std::mem::transmute(*vtable.add(JNI_GET_STATIC_METHOD_ID_INDEX));
        let method_id = get_method(env, clazz, method_name.as_ptr(), sig.as_ptr());
        if !method_id.is_null() {
            let jstr = string_to_jstring(env, options_json);
            let call_void: unsafe extern "system" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut c_void,
            ) = std::mem::transmute(*vtable.add(JNI_CALL_STATIC_VOID_METHOD_INDEX));
            call_void(env, clazz, method_id, jstr);
            delete_local_ref(env, jstr);
        }
        delete_local_ref(env, clazz);
    }
}

fn jni_close_panel() {
    let Some(guard) = get_jni_env() else { return };
    let env = guard.env;
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let Some(clazz) = find_bridge_class(env) else {
            return;
        };
        let Ok(method_name) = std::ffi::CString::new("closePanel") else {
            delete_local_ref(env, clazz);
            return;
        };
        let Ok(sig) = std::ffi::CString::new("()V") else {
            delete_local_ref(env, clazz);
            return;
        };
        let get_method: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *const std::ffi::c_char,
            *const std::ffi::c_char,
        ) -> *mut c_void = std::mem::transmute(*vtable.add(JNI_GET_STATIC_METHOD_ID_INDEX));
        let method_id = get_method(env, clazz, method_name.as_ptr(), sig.as_ptr());
        if !method_id.is_null() {
            let call_void: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) =
                std::mem::transmute(*vtable.add(JNI_CALL_STATIC_VOID_METHOD_INDEX));
            call_void(env, clazz, method_id);
        }
        delete_local_ref(env, clazz);
    }
}

fn jni_set_blur(radius_dp: f32, duration_ms: Option<u32>) {
    let Some(guard) = get_jni_env() else { return };
    let env = guard.env;
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let Some(clazz) = find_bridge_class(env) else {
            return;
        };
        let Ok(method_name) = std::ffi::CString::new("setBlur") else {
            delete_local_ref(env, clazz);
            return;
        };
        let get_method: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *const std::ffi::c_char,
            *const std::ffi::c_char,
        ) -> *mut c_void = std::mem::transmute(*vtable.add(JNI_GET_STATIC_METHOD_ID_INDEX));

        match duration_ms {
            Some(ms) => {
                let Ok(sig) = std::ffi::CString::new("(FI)V") else {
                    delete_local_ref(env, clazz);
                    return;
                };
                let method_id = get_method(env, clazz, method_name.as_ptr(), sig.as_ptr());
                if !method_id.is_null() {
                    let call_void: unsafe extern "system" fn(
                        *mut c_void,
                        *mut c_void,
                        *mut c_void,
                        f32,
                        i32,
                    ) = std::mem::transmute(*vtable.add(JNI_CALL_STATIC_VOID_METHOD_INDEX));
                    call_void(env, clazz, method_id, radius_dp, ms as i32);
                }
            }
            None => {
                let Ok(sig) = std::ffi::CString::new("(F)V") else {
                    delete_local_ref(env, clazz);
                    return;
                };
                let method_id = get_method(env, clazz, method_name.as_ptr(), sig.as_ptr());
                if !method_id.is_null() {
                    let call_void: unsafe extern "system" fn(
                        *mut c_void,
                        *mut c_void,
                        *mut c_void,
                        f32,
                    ) = std::mem::transmute(*vtable.add(JNI_CALL_STATIC_VOID_METHOD_INDEX));
                    call_void(env, clazz, method_id, radius_dp);
                }
            }
        }
        delete_local_ref(env, clazz);
    }
}

fn jni_unblur(duration_ms: Option<u32>) {
    let Some(guard) = get_jni_env() else { return };
    let env = guard.env;
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let Some(clazz) = find_bridge_class(env) else {
            return;
        };
        let Ok(method_name) = std::ffi::CString::new("unblur") else {
            delete_local_ref(env, clazz);
            return;
        };
        let get_method: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *const std::ffi::c_char,
            *const std::ffi::c_char,
        ) -> *mut c_void = std::mem::transmute(*vtable.add(JNI_GET_STATIC_METHOD_ID_INDEX));

        match duration_ms {
            Some(ms) => {
                let Ok(sig) = std::ffi::CString::new("(I)V") else {
                    delete_local_ref(env, clazz);
                    return;
                };
                let method_id = get_method(env, clazz, method_name.as_ptr(), sig.as_ptr());
                if !method_id.is_null() {
                    let call_void: unsafe extern "system" fn(
                        *mut c_void,
                        *mut c_void,
                        *mut c_void,
                        i32,
                    ) = std::mem::transmute(*vtable.add(JNI_CALL_STATIC_VOID_METHOD_INDEX));
                    call_void(env, clazz, method_id, ms as i32);
                }
            }
            None => {
                let Ok(sig) = std::ffi::CString::new("()V") else {
                    delete_local_ref(env, clazz);
                    return;
                };
                let method_id = get_method(env, clazz, method_name.as_ptr(), sig.as_ptr());
                if !method_id.is_null() {
                    let call_void: unsafe extern "system" fn(
                        *mut c_void,
                        *mut c_void,
                        *mut c_void,
                    ) = std::mem::transmute(*vtable.add(JNI_CALL_STATIC_VOID_METHOD_INDEX));
                    call_void(env, clazz, method_id);
                }
            }
        }
        delete_local_ref(env, clazz);
    }
}

fn jni_open_main_app(close_panel: bool) {
    let Some(guard) = get_jni_env() else { return };
    let env = guard.env;
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let Some(clazz) = find_bridge_class(env) else {
            return;
        };
        let Ok(method_name) = std::ffi::CString::new("openMainApp") else {
            delete_local_ref(env, clazz);
            return;
        };
        let Ok(sig) = std::ffi::CString::new("(Z)V") else {
            delete_local_ref(env, clazz);
            return;
        };
        let get_method: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *const std::ffi::c_char,
            *const std::ffi::c_char,
        ) -> *mut c_void = std::mem::transmute(*vtable.add(JNI_GET_STATIC_METHOD_ID_INDEX));
        let method_id = get_method(env, clazz, method_name.as_ptr(), sig.as_ptr());
        if !method_id.is_null() {
            let call_void: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void, u8) =
                std::mem::transmute(*vtable.add(JNI_CALL_STATIC_VOID_METHOD_INDEX));
            call_void(env, clazz, method_id, if close_panel { 1 } else { 0 });
        }
        delete_local_ref(env, clazz);
    }
}

type RustListener<A> = Arc<dyn Fn(A) + Send + Sync + 'static>;

#[derive(Clone)]
struct ThreadSafeCallback<A>(Callback<A>);

unsafe impl<A> Send for ThreadSafeCallback<A> {}
unsafe impl<A> Sync for ThreadSafeCallback<A> {}

#[derive(Default)]
struct AndroidState {
    current: Option<PanelContext>,
    blur_supported: bool,
    blur_radius_dp: f32,
    params_callbacks: Vec<(u64, ThreadSafeCallback<JsonValue>)>,
    params_listeners: Vec<(u64, RustListener<JsonValue>)>,
    blur_callbacks: Vec<(u64, ThreadSafeCallback<bool>)>,
    blur_listeners: Vec<(u64, RustListener<bool>)>,
    handoff_callbacks: Vec<(u64, ThreadSafeCallback<JsonValue>)>,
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

    /// Updates all payload fields on the active panel context on re-launch.
    pub fn update_payload(
        &self,
        source: PanelSource,
        action: Option<String>,
        text: Option<String>,
        subject: Option<String>,
        params: Option<JsonValue>,
    ) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref mut current) = s.current {
            current.source = source;
            current.action = action;
            current.text = text;
            current.subject = subject;
            current.params = params;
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
            cb.0.post(params.clone());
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
            let radius = s.blur_radius_dp;
            if let Some(ref mut ctx) = s.current {
                ctx.blur_enabled = blur_enabled && radius > 0.0;
            }
            (s.blur_callbacks.clone(), s.blur_listeners.clone())
        };
        for (_, cb) in callbacks {
            cb.0.post(blur_enabled);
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
                cb.0.post(params.clone());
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
        if let Some(supported) = jni_is_blur_supported() {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            s.blur_supported = supported;
            return supported;
        }
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .blur_supported
    }

    fn open(&self, options: PanelOptions) -> Result<(), PanelError> {
        let options_json =
            serde_json::to_string(&options).map_err(|e| PanelError::Failed(e.to_string()))?;
        jni_open_panel(&options_json);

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
        jni_close_panel();
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.current = None;
        s.blur_radius_dp = 0.0;
    }

    fn set_blur(&self, radius_dp: f32, duration_ms: Option<u32>) {
        jni_set_blur(radius_dp, duration_ms);
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let clamped = radius_dp.max(0.0);
        s.blur_radius_dp = clamped;
        let blur_supported = s.blur_supported;
        if let Some(ref mut ctx) = s.current {
            ctx.blur_enabled = clamped > 0.0 && blur_supported;
        }
    }

    fn unblur(&self, duration_ms: Option<u32>) {
        jni_unblur(duration_ms);
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.blur_radius_dp = 0.0;
        if let Some(ref mut ctx) = s.current {
            ctx.blur_enabled = false;
        }
    }

    fn open_main_app(&self, options: OpenMainAppOptions) {
        let close = options.close_panel();
        if let Some(params) = options.params {
            self.dispatch_handoff(params);
        }
        jni_open_main_app(close);
        if close {
            self.close();
        }
    }

    fn on_params_change(&self, listener: Callback<JsonValue>) -> Stop {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = s.next_id;
        s.next_id += 1;
        s.params_callbacks.push((id, ThreadSafeCallback(listener)));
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
        s.blur_callbacks.push((id, ThreadSafeCallback(listener)));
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
        s.handoff_callbacks
            .push((id, ThreadSafeCallback(listener.clone())));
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
    unsafe {
        let vtable = *(env as *mut *mut *const ());
        let get_string_utf_chars: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *mut u8,
        ) -> *const std::ffi::c_char =
            std::mem::transmute(*vtable.add(JNI_GET_STRING_UTF_CHARS_INDEX));
        let release_string_utf_chars: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *const std::ffi::c_char,
        ) = std::mem::transmute(*vtable.add(JNI_RELEASE_STRING_UTF_CHARS_INDEX));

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
}

/// JNI entry point called by `PanelBridge.nativeOnPanelCreated(String, String)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnPanelCreated(
    env: *mut c_void,
    _class: *mut c_void,
    _panel_id: *mut c_void,
    context_json: *mut c_void,
) {
    unsafe { store_java_vm_from_env(env) };
    if let Some(json_str) = unsafe { jstring_to_string(env, context_json) }
        && let Ok(value) = serde_json::from_str::<JsonValue>(&json_str)
    {
        let ctx = PanelContext::from_host_params(Some(&value));
        android_host().set_current_context(ctx);
    }
}

/// JNI entry point called by `PanelBridge.nativeOnPanelDestroyed(String)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnPanelDestroyed(
    env: *mut c_void,
    _class: *mut c_void,
    _panel_id: *mut c_void,
) {
    unsafe { store_java_vm_from_env(env) };
    android_host().set_current_context(None);
}

/// JNI entry point called by `PanelBridge.nativeOnParamsChanged(String, String)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnParamsChanged(
    env: *mut c_void,
    _class: *mut c_void,
    _panel_id: *mut c_void,
    params_json: *mut c_void,
) {
    unsafe { store_java_vm_from_env(env) };
    if let Some(json_str) = unsafe { jstring_to_string(env, params_json) } {
        let value = serde_json::from_str(&json_str).unwrap_or(JsonValue::Null);
        android_host().update_params(value.clone());
        android_host().dispatch_params(value);
    }
}

/// JNI entry point called by `PanelBridge.nativeOnPayloadChanged(String, String, String, String, String, String)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnPayloadChanged(
    env: *mut c_void,
    _class: *mut c_void,
    _panel_id: *mut c_void,
    source_str: *mut c_void,
    action_str: *mut c_void,
    text_str: *mut c_void,
    subject_str: *mut c_void,
    params_json: *mut c_void,
) {
    unsafe { store_java_vm_from_env(env) };
    let source = unsafe { jstring_to_string(env, source_str) }
        .map(|s| PanelSource::from_str_lossy(&s))
        .unwrap_or(PanelSource::App);
    let action = unsafe { jstring_to_string(env, action_str) };
    let text = unsafe { jstring_to_string(env, text_str) };
    let subject = unsafe { jstring_to_string(env, subject_str) };
    let params_val = unsafe { jstring_to_string(env, params_json) }
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|v: &JsonValue| !v.is_null());

    android_host().update_payload(source, action, text, subject, params_val.clone());
    let dispatched = params_val.unwrap_or(JsonValue::Null);
    android_host().dispatch_params(dispatched);
}

/// JNI entry point called by `PanelBridge.nativeOnBlurChanged(boolean)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnBlurChanged(
    env: *mut c_void,
    _class: *mut c_void,
    blur_enabled: u8,
) {
    unsafe { store_java_vm_from_env(env) };
    android_host().dispatch_blur_change(blur_enabled != 0);
}
