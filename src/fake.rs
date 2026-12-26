//! In-memory fake **Panel Host** registered on `Registry::fake` for headless testing.

use std::sync::{Arc, Mutex, MutexGuard};

use nsh_core::{JsonValue, fake::Fake};

use crate::{
    context::encode_context,
    host::{self, PanelFuture, PanelHost},
    types::{OpenMainAppOptions, PanelContext, PanelError, PanelOptions, PanelSource},
};

/// Name under which [`FakePanelHost`] is registered on `Registry::fake`.
pub const FAKE_NAME: &str = "nsh-android-panel/panel";

/// Snapshot of the active **Panel Session** held by [`FakePanelHost`].
#[derive(Debug, Clone, PartialEq)]
pub struct FakeSession {
    /// Current **Panel Context** exposed to `Panel::current()` and `Panel.parseContext`.
    pub context: PanelContext,
    /// Normalized options most recently applied to this session.
    pub options: PanelOptions,
    /// Current effective **Cross-Window Blur** radius in `dp` (`0.0` when disabled or unsupported).
    pub blur_radius_dp: f32,
    /// Duration in milliseconds of the most recent blur change request, if any.
    pub last_blur_duration_ms: Option<u32>,
}

/// Record of a **Main App Handoff** triggered via `Panel.openMainApp`.
#[derive(Debug, Clone, PartialEq)]
pub struct MainAppLaunch {
    /// Optional JSON payload handed off to the main app.
    pub params: Option<JsonValue>,
    /// Whether the launch requested closing the active **Panel Session**.
    pub closed_panel: bool,
}

#[derive(Debug)]
struct FakeState {
    supported: bool,
    blur_supported: bool,
    next_id: u64,
    session: Option<FakeSession>,
    main_app_launches: Vec<MainAppLaunch>,
    open_count: u64,
    close_count: u64,
}

impl Default for FakeState {
    fn default() -> Self {
        Self {
            supported: true,
            blur_supported: true,
            next_id: 1,
            session: None,
            main_app_launches: Vec::new(),
            open_count: 0,
            close_count: 0,
        }
    }
}

/// In-memory fake **Panel Host** simulating a single-instance **Panel Session** lifecycle.
///
/// Registered automatically on `nsh-android-panel`'s `Registry::fake` under [`FAKE_NAME`] so
/// `nsh_testing::Headless` and `nsh test` exercise the public `Panel` interface without an
/// Android device.
#[derive(Clone, Default)]
pub struct FakePanelHost {
    state: Arc<Mutex<FakeState>>,
}

impl FakePanelHost {
    /// Creates a new fake **Panel Host** with platform and **Cross-Window Blur** support enabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Installs this fake host as the process-wide [`PanelHost`] adapter.
    pub fn install_as_host(&self) {
        host::set_host(Some(Arc::new(self.clone())));
    }

    /// Resets all session state, counters, launch history, and queued **Main App Handoff** payloads.
    pub fn reset(&self) {
        *self.lock() = FakeState::default();
        host::reset_events();
    }

    /// Sets whether the fake host reports platform **Panel** support (`isSupported`).
    pub fn set_supported(&self, supported: bool) {
        self.lock().supported = supported;
    }

    /// Sets whether the fake host reports **Cross-Window Blur** support and emits `onBlurChange` when changed.
    pub fn set_blur_supported(&self, blur_supported: bool) {
        let changed = {
            let mut state = self.lock();
            if state.blur_supported == blur_supported {
                false
            } else {
                state.blur_supported = blur_supported;
                if let Some(session) = state.session.as_mut() {
                    if blur_supported && session.options.blur {
                        session.context.blur_enabled = true;
                        session.blur_radius_dp = session.options.blur_radius_dp;
                    } else {
                        session.context.blur_enabled = false;
                        session.blur_radius_dp = 0.0;
                    }
                }
                true
            }
        };
        if changed {
            host::dispatch_blur_change(blur_supported);
        }
    }

    /// Opens or re-launches the single-instance **Panel Session** as if triggered by an external `Intent`.
    pub fn open_external(
        &self,
        source: PanelSource,
        params: Option<JsonValue>,
        action: Option<String>,
        text: Option<String>,
        subject: Option<String>,
        options: PanelOptions,
    ) -> PanelContext {
        let normalized = options.normalized();
        let (context, relaunched_params) = {
            let mut state = self.lock();
            state.open_count += 1;
            let blur_enabled = normalized.blur && state.blur_supported;
            let blur_radius_dp = if blur_enabled {
                normalized.blur_radius_dp
            } else {
                0.0
            };

            if let Some(session) = state.session.as_mut() {
                session.context.source = source;
                session.context.blur_enabled = blur_enabled;
                session.context.params = params.clone();
                session.context.action = action;
                session.context.text = text;
                session.context.subject = subject;
                session.options = normalized;
                session.blur_radius_dp = blur_radius_dp;
                session.last_blur_duration_ms = Some(session.options.blur_in_ms);
                (
                    session.context.clone(),
                    Some(params.unwrap_or(JsonValue::Null)),
                )
            } else {
                let id = format!("panel-{}", state.next_id);
                state.next_id += 1;
                let context = PanelContext {
                    id,
                    source,
                    blur_enabled,
                    params,
                    action,
                    text,
                    subject,
                };
                let blur_in_ms = normalized.blur_in_ms;
                state.session = Some(FakeSession {
                    context: context.clone(),
                    options: normalized,
                    blur_radius_dp,
                    last_blur_duration_ms: Some(blur_in_ms),
                });
                (context, None)
            }
        };

        if let Some(updated_params) = relaunched_params {
            host::dispatch_params_change(updated_params);
        }
        context
    }

    /// Returns a snapshot of the active **Panel Session**, if any.
    pub fn session(&self) -> Option<FakeSession> {
        self.lock().session.clone()
    }

    /// Returns the active **Panel Context** encoded under the reserved `nshPanel` key, if any.
    pub fn host_params(&self) -> Option<JsonValue> {
        self.lock()
            .session
            .as_ref()
            .map(|session| encode_context(&session.context))
    }

    /// Returns all recorded **Main App Handoff** launches in order.
    pub fn main_app_launches(&self) -> Vec<MainAppLaunch> {
        self.lock().main_app_launches.clone()
    }

    /// Returns how many times the **Panel** has been opened or re-launched.
    pub fn open_count(&self) -> u64 {
        self.lock().open_count
    }

    /// Returns how many times an active **Panel Session** has been closed.
    pub fn close_count(&self) -> u64 {
        self.lock().close_count
    }

    fn lock(&self) -> MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn state_json(&self) -> JsonValue {
        let state = self.lock();
        let session = match &state.session {
            None => JsonValue::Null,
            Some(session) => JsonValue::from_iter([
                ("id", JsonValue::from(session.context.id.clone())),
                (
                    "source",
                    JsonValue::from(session.context.source.as_str().to_owned()),
                ),
                ("blurEnabled", JsonValue::Bool(session.context.blur_enabled)),
                (
                    "blurRadiusDp",
                    JsonValue::from(f64::from(session.blur_radius_dp)),
                ),
                (
                    "lastBlurDurationMs",
                    session
                        .last_blur_duration_ms
                        .map_or(JsonValue::Null, JsonValue::from),
                ),
                (
                    "params",
                    session.context.params.clone().unwrap_or(JsonValue::Null),
                ),
                (
                    "action",
                    session
                        .context
                        .action
                        .clone()
                        .map_or(JsonValue::Null, JsonValue::from),
                ),
                (
                    "text",
                    session
                        .context
                        .text
                        .clone()
                        .map_or(JsonValue::Null, JsonValue::from),
                ),
                (
                    "subject",
                    session
                        .context
                        .subject
                        .clone()
                        .map_or(JsonValue::Null, JsonValue::from),
                ),
            ]),
        };
        let launches = JsonValue::Array(
            state
                .main_app_launches
                .iter()
                .map(|launch| {
                    JsonValue::from_iter([
                        ("params", launch.params.clone().unwrap_or(JsonValue::Null)),
                        ("closedPanel", JsonValue::Bool(launch.closed_panel)),
                    ])
                })
                .collect(),
        );
        JsonValue::from_iter([
            ("supported", JsonValue::Bool(state.supported)),
            ("blurSupported", JsonValue::Bool(state.blur_supported)),
            ("openCount", JsonValue::from(state.open_count)),
            ("closeCount", JsonValue::from(state.close_count)),
            ("session", session),
            ("mainAppLaunches", launches),
        ])
    }
}

impl PanelHost for FakePanelHost {
    fn is_supported(&self) -> bool {
        self.lock().supported
    }

    fn is_blur_supported(&self) -> bool {
        let state = self.lock();
        state.supported && state.blur_supported
    }

    fn current(&self) -> Option<PanelContext> {
        self.lock()
            .session
            .as_ref()
            .map(|session| session.context.clone())
    }

    fn open(&self, options: PanelOptions) -> PanelFuture {
        let normalized = options.normalized();
        let outcome = {
            let mut state = self.lock();
            if !state.supported {
                Err(PanelError::Unavailable)
            } else {
                state.open_count += 1;
                let blur_enabled = normalized.blur && state.blur_supported;
                let blur_radius_dp = if blur_enabled {
                    normalized.blur_radius_dp
                } else {
                    0.0
                };
                let params = normalized.params.clone();
                if let Some(session) = state.session.as_mut() {
                    session.context.source = PanelSource::InApp;
                    session.context.blur_enabled = blur_enabled;
                    session.context.params = params.clone();
                    session.context.action = None;
                    session.context.text = None;
                    session.context.subject = None;
                    session.options = normalized;
                    session.blur_radius_dp = blur_radius_dp;
                    session.last_blur_duration_ms = Some(session.options.blur_in_ms);
                    Ok(Some(params.unwrap_or(JsonValue::Null)))
                } else {
                    let id = format!("panel-{}", state.next_id);
                    state.next_id += 1;
                    let blur_in_ms = normalized.blur_in_ms;
                    state.session = Some(FakeSession {
                        context: PanelContext {
                            id,
                            source: PanelSource::InApp,
                            blur_enabled,
                            params,
                            action: None,
                            text: None,
                            subject: None,
                        },
                        options: normalized,
                        blur_radius_dp,
                        last_blur_duration_ms: Some(blur_in_ms),
                    });
                    Ok(None)
                }
            }
        };

        match outcome {
            Ok(Some(updated_params)) => {
                host::dispatch_params_change(updated_params);
                Box::pin(std::future::ready(Ok(())))
            }
            Ok(None) => Box::pin(std::future::ready(Ok(()))),
            Err(error) => Box::pin(std::future::ready(Err(error))),
        }
    }

    fn close(&self) -> PanelFuture {
        let mut state = self.lock();
        if state.supported && state.session.take().is_some() {
            state.close_count += 1;
        }
        Box::pin(std::future::ready(Ok(())))
    }

    fn set_blur(&self, radius_dp: f32, duration_ms: Option<u32>) -> PanelFuture {
        let clamped = crate::types::clamp_non_negative(radius_dp);
        let mut state = self.lock();
        if state.supported {
            let blur_supported = state.blur_supported;
            if let Some(session) = state.session.as_mut() {
                if blur_supported {
                    session.blur_radius_dp = clamped;
                    session.context.blur_enabled = clamped > 0.0;
                } else {
                    session.blur_radius_dp = 0.0;
                    session.context.blur_enabled = false;
                }
                session.last_blur_duration_ms = duration_ms.or(Some(session.options.blur_in_ms));
            }
        }
        Box::pin(std::future::ready(Ok(())))
    }

    fn unblur(&self, duration_ms: Option<u32>) -> PanelFuture {
        let mut state = self.lock();
        if state.supported
            && let Some(session) = state.session.as_mut()
        {
            session.blur_radius_dp = 0.0;
            session.context.blur_enabled = false;
            session.last_blur_duration_ms = duration_ms.or(Some(session.options.blur_out_ms));
        }
        Box::pin(std::future::ready(Ok(())))
    }

    fn open_main_app(&self, options: OpenMainAppOptions) -> PanelFuture {
        let handoff = {
            let mut state = self.lock();
            if !state.supported {
                None
            } else {
                let closed_panel = if options.close_panel && state.session.take().is_some() {
                    state.close_count += 1;
                    true
                } else {
                    false
                };
                state.main_app_launches.push(MainAppLaunch {
                    params: options.params.clone(),
                    closed_panel,
                });
                options.params
            }
        };

        if let Some(params) = handoff {
            host::dispatch_main_app_handoff(params);
        }
        Box::pin(std::future::ready(Ok(())))
    }
}

fn require_bool(args: &[JsonValue], index: usize, label: &str) -> Result<bool, String> {
    args.get(index)
        .and_then(JsonValue::as_bool)
        .ok_or_else(|| format!("{label} must be a boolean"))
}

fn optional_string_field(
    object: &nsh_core::element::__private::JsonMap<String, JsonValue>,
    key: &str,
) -> Result<Option<String>, String> {
    match object.get(key) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(format!("`{key}` must be a string")),
    }
}

impl Fake for FakePanelHost {
    fn install(&self) {
        self.reset();
        self.install_as_host();
    }

    fn call(&self, method: &str, args: &[JsonValue]) -> Result<JsonValue, String> {
        match method {
            "state" => Ok(self.state_json()),
            "setSupported" => {
                let supported = require_bool(args, 0, "supported")?;
                self.set_supported(supported);
                Ok(JsonValue::Null)
            }
            "setBlurSupported" => {
                let blur_supported = require_bool(args, 0, "blurSupported")?;
                self.set_blur_supported(blur_supported);
                Ok(JsonValue::Null)
            }
            "emitParams" => {
                let params = args.first().cloned().unwrap_or(JsonValue::Null);
                if let Some(session) = self.lock().session.as_mut() {
                    session.context.params = if params.is_null() {
                        None
                    } else {
                        Some(params.clone())
                    };
                }
                host::dispatch_params_change(params);
                Ok(JsonValue::Null)
            }
            "openExternal" => {
                let payload = args
                    .first()
                    .and_then(JsonValue::as_object)
                    .ok_or("openExternal expects an object argument")?;
                let source = match optional_string_field(payload, "source")? {
                    Some(raw) => PanelSource::parse(&raw)
                        .ok_or_else(|| format!("invalid PanelSource `{raw}`"))?,
                    None => PanelSource::External,
                };
                let params = payload.get("params").filter(|v| !v.is_null()).cloned();
                let action = optional_string_field(payload, "action")?;
                let text = optional_string_field(payload, "text")?;
                let subject = optional_string_field(payload, "subject")?;
                let context = self.open_external(
                    source,
                    params,
                    action,
                    text,
                    subject,
                    PanelOptions::default(),
                );
                Ok(encode_context(&context))
            }
            "close" => {
                let mut state = self.lock();
                if state.supported && state.session.take().is_some() {
                    state.close_count += 1;
                }
                Ok(JsonValue::Null)
            }
            "hostParams" => Ok(self.host_params().unwrap_or(JsonValue::Null)),
            "reset" => {
                self.reset();
                Ok(JsonValue::Null)
            }
            _ => Err(format!(
                "the fake {FAKE_NAME:?} has no method {method:?} \
                 (state, setSupported, setBlurSupported, emitParams, openExternal, close, hostParams, reset)"
            )),
        }
    }
}
