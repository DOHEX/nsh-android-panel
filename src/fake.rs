use std::sync::{Arc, Mutex};

use nsh_core::{
    JsonValue,
    element::{Callback, Stop},
    fake::Fake,
};

use crate::{
    seam::{PanelHost, set_backend},
    types::{OpenMainAppOptions, PanelContext, PanelError, PanelOptions, PanelSource},
};

/// The fake registration identifier for the panel module.
pub const FAKE_NAME: &str = "nsh-android-panel";

/// A thread-safe wrapper around a JS [`Callback`].
///
/// Safety: `Callback::post` schedules asynchronous calls to the engine thread,
/// and is safe to call across thread boundaries.
#[derive(Clone)]
struct ThreadSafeCallback<A>(Callback<A, ()>);

unsafe impl<A> Send for ThreadSafeCallback<A> {}
unsafe impl<A> Sync for ThreadSafeCallback<A> {}

type RustListener<A> = Arc<dyn Fn(A) + Send + Sync + 'static>;

#[derive(Default)]
struct FakeState {
    supported: bool,
    blur_supported: bool,
    current: Option<PanelContext>,
    blur_radius_dp: f32,
    handoff_queue: Vec<JsonValue>,
    handoff_history: Vec<JsonValue>,
    params_callbacks: Vec<(u64, ThreadSafeCallback<JsonValue>)>,
    params_listeners: Vec<(u64, RustListener<JsonValue>)>,
    blur_callbacks: Vec<(u64, ThreadSafeCallback<bool>)>,
    blur_listeners: Vec<(u64, RustListener<bool>)>,
    handoff_callbacks: Vec<(u64, ThreadSafeCallback<JsonValue>)>,
    handoff_listeners: Vec<(u64, RustListener<JsonValue>)>,
    next_id: u64,
}

/// An in-memory fake [`PanelHost`] adapter registered on NSH's fake registry seam.
///
/// Simulates the single-instance Panel Session state machine, blur transitions,
/// re-launch parameter updates, and cold/warm Main App Handoff queueing.
#[derive(Clone)]
pub struct FakePanelHost(Arc<Mutex<FakeState>>);

impl Default for FakePanelHost {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(FakeState {
            supported: true,
            blur_supported: true,
            ..Default::default()
        })))
    }
}

impl FakePanelHost {
    /// Creates a new in-memory fake panel host adapter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a Rust listener for parameter changes on the fake host.
    pub fn listen_params(&self, f: impl Fn(JsonValue) + Send + Sync + 'static) -> Stop {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let id = state.next_id;
        state.next_id += 1;
        state.params_listeners.push((id, Arc::new(f)));

        let weak = Arc::downgrade(&self.0);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.params_listeners.retain(|(i, _)| *i != id);
            }
        })
    }

    /// Registers a Rust listener for blur availability changes on the fake host.
    pub fn listen_blur(&self, f: impl Fn(bool) + Send + Sync + 'static) -> Stop {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let id = state.next_id;
        state.next_id += 1;
        state.blur_listeners.push((id, Arc::new(f)));

        let weak = Arc::downgrade(&self.0);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.blur_listeners.retain(|(i, _)| *i != id);
            }
        })
    }

    /// Registers a Rust listener for main app handoffs on the fake host, immediately
    /// delivering any queued/buffered handoff items.
    pub fn listen_handoff(&self, f: impl Fn(JsonValue) + Send + Sync + 'static) -> Stop {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let id = state.next_id;
        state.next_id += 1;
        let listener = Arc::new(f);
        state.handoff_listeners.push((id, listener.clone()));

        // Drain any buffered cold handoff items to this new listener
        let queued = std::mem::take(&mut state.handoff_queue);
        for item in queued {
            listener(item);
        }

        let weak = Arc::downgrade(&self.0);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.handoff_listeners.retain(|(i, _)| *i != id);
            }
        })
    }

    fn dispatch_params(&self, params: JsonValue) {
        let state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for (_, cb) in &state.params_callbacks {
            cb.0.post(params.clone());
        }
        for (_, listener) in &state.params_listeners {
            listener(params.clone());
        }
    }

    fn dispatch_blur(&self, enabled: bool) {
        let (callbacks, listeners) = {
            let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
            state.blur_supported = enabled;
            let radius = state.blur_radius_dp;
            if let Some(ref mut ctx) = state.current {
                ctx.blur_enabled = enabled && radius > 0.0;
            }
            (state.blur_callbacks.clone(), state.blur_listeners.clone())
        };
        for (_, cb) in &callbacks {
            cb.0.post(enabled);
        }
        for (_, listener) in &listeners {
            listener(enabled);
        }
    }

    fn dispatch_handoff(&self, params: JsonValue) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.handoff_history.push(params.clone());

        if state.handoff_callbacks.is_empty() && state.handoff_listeners.is_empty() {
            // Cold start: buffer in queue until a listener is registered
            state.handoff_queue.push(params);
        } else {
            for (_, cb) in &state.handoff_callbacks {
                cb.0.post(params.clone());
            }
            for (_, listener) in &state.handoff_listeners {
                listener(params.clone());
            }
        }
    }
}

impl PanelHost for FakePanelHost {
    fn is_supported(&self) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).supported
    }

    fn is_blur_supported(&self) -> bool {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .blur_supported
    }

    fn open(&self, options: PanelOptions) -> Result<(), PanelError> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !state.supported {
            return Err(PanelError::Unavailable);
        }

        let blur_enabled = options.blur() && state.blur_supported;
        if let Some(ref mut current) = state.current {
            // Single-instance re-launch update
            current.params = options.params.clone();
            current.blur_enabled = blur_enabled;
            if blur_enabled {
                state.blur_radius_dp = options.blur_radius_dp();
            } else {
                state.blur_radius_dp = 0.0;
            }
            drop(state);
            self.dispatch_params(options.params.unwrap_or(JsonValue::Null));
        } else {
            // Initial launch
            let context = PanelContext {
                id: "fake-panel-session-1".into(),
                source: PanelSource::App,
                blur_enabled,
                action: None,
                text: None,
                subject: None,
                params: options.params.clone(),
            };
            state.current = Some(context);
            if blur_enabled {
                state.blur_radius_dp = options.blur_radius_dp();
            } else {
                state.blur_radius_dp = 0.0;
            }
        }

        Ok(())
    }

    fn close(&self) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.current = None;
        state.blur_radius_dp = 0.0;
    }

    fn set_blur(&self, radius_dp: f32, _duration_ms: Option<u32>) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let clamped = radius_dp.max(0.0);
        state.blur_radius_dp = clamped;
        let blur_supported = state.blur_supported;
        if let Some(ref mut ctx) = state.current {
            ctx.blur_enabled = clamped > 0.0 && blur_supported;
        }
    }

    fn unblur(&self, _duration_ms: Option<u32>) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.blur_radius_dp = 0.0;
        if let Some(ref mut ctx) = state.current {
            ctx.blur_enabled = false;
        }
    }

    fn open_main_app(&self, options: OpenMainAppOptions) {
        let close = options.close_panel();
        if let Some(params) = options.params {
            self.dispatch_handoff(params);
        }

        if close {
            let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
            state.current = None;
            state.blur_radius_dp = 0.0;
        }
    }

    fn on_params_change(&self, listener: Callback<JsonValue>) -> Stop {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let id = state.next_id;
        state.next_id += 1;
        state
            .params_callbacks
            .push((id, ThreadSafeCallback(listener)));

        let weak = Arc::downgrade(&self.0);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.params_callbacks.retain(|(i, _)| *i != id);
            }
        })
    }

    fn on_blur_change(&self, listener: Callback<bool>) -> Stop {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let id = state.next_id;
        state.next_id += 1;
        state
            .blur_callbacks
            .push((id, ThreadSafeCallback(listener)));

        let weak = Arc::downgrade(&self.0);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.blur_callbacks.retain(|(i, _)| *i != id);
            }
        })
    }

    fn on_main_app_handoff(&self, listener: Callback<JsonValue>) -> Stop {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let id = state.next_id;
        state.next_id += 1;
        state
            .handoff_callbacks
            .push((id, ThreadSafeCallback(listener.clone())));

        // Drain any buffered cold handoff items to this new listener
        let queued = std::mem::take(&mut state.handoff_queue);
        for item in queued {
            listener.post(item);
        }

        let weak = Arc::downgrade(&self.0);
        Stop::new(move || {
            if let Some(state) = weak.upgrade() {
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.handoff_callbacks.retain(|(i, _)| *i != id);
            }
        })
    }

    fn current(&self) -> Option<PanelContext> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current
            .clone()
    }
}

impl Fake for FakePanelHost {
    fn install(&self) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        *state = FakeState {
            supported: true,
            blur_supported: true,
            ..FakeState::default()
        };
        drop(state);
        set_backend(Some(Arc::new(self.clone())));
    }

    fn call(&self, method: &str, args: &[JsonValue]) -> Result<JsonValue, String> {
        match method {
            "state" => {
                let state = self.0.lock().unwrap_or_else(|e| e.into_inner());
                let mut map = serde_json::Map::new();
                map.insert("isOpen".into(), JsonValue::Bool(state.current.is_some()));
                map.insert("isSupported".into(), JsonValue::Bool(state.supported));
                map.insert(
                    "isBlurSupported".into(),
                    JsonValue::Bool(state.blur_supported),
                );
                map.insert(
                    "blurRadiusDp".into(),
                    JsonValue::from(state.blur_radius_dp as f64),
                );
                map.insert(
                    "handoffQueueLen".into(),
                    JsonValue::from(state.handoff_queue.len()),
                );
                map.insert(
                    "current".into(),
                    state
                        .current
                        .as_ref()
                        .map(|c| c.to_host_params())
                        .unwrap_or(JsonValue::Null),
                );
                Ok(JsonValue::Object(map))
            }
            "setSupported" => {
                let val = args.first().and_then(JsonValue::as_bool).unwrap_or(true);
                self.0.lock().unwrap_or_else(|e| e.into_inner()).supported = val;
                Ok(JsonValue::Null)
            }
            "setBlurSupported" => {
                let val = args.first().and_then(JsonValue::as_bool).unwrap_or(true);
                self.0
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .blur_supported = val;
                self.dispatch_blur(val);
                Ok(JsonValue::Null)
            }
            "emitParamsChange" => {
                let val = args.first().cloned().unwrap_or(JsonValue::Null);
                self.dispatch_params(val);
                Ok(JsonValue::Null)
            }
            "emitBlurChange" => {
                let val = args.first().and_then(JsonValue::as_bool).unwrap_or(true);
                self.dispatch_blur(val);
                Ok(JsonValue::Null)
            }
            "open" => {
                let options = args
                    .first()
                    .and_then(|v| serde_json::from_value::<PanelOptions>(v.clone()).ok())
                    .unwrap_or_default();
                self.open(options).map_err(|e| e.to_string())?;
                Ok(JsonValue::Null)
            }
            "close" => {
                self.close();
                Ok(JsonValue::Null)
            }
            "handoffs" => {
                let history = self
                    .0
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .handoff_history
                    .clone();
                Ok(JsonValue::Array(history))
            }
            _ => Err(format!(
                "the fake {FAKE_NAME:?} has no method {method:?} (state, setSupported, setBlurSupported, emitParamsChange, emitBlurChange, open, close, handoffs)"
            )),
        }
    }
}
