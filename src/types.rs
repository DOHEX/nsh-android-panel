use std::fmt;

use nsh_core::{
    JsonValue,
    element::{
        DECLARATIONS, JsError, JsHost, JsIn, JsKind, JsObject, JsOwned, PropEnum, PropError,
        TsTypes, codes,
    },
};
use serde::{Deserialize, Serialize};

/// The reserved host parameter namespace key for panel metadata and caller parameters.
pub const NSH_PANEL_KEY: &str = "nshPanel";

/// Status bar and navigation bar icon appearance.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarAppearance {
    /// Automatically adapt bar appearance to match dark or light theme.
    #[default]
    Auto,
    /// Force light icons and text on dark system bars.
    Light,
    /// Force dark icons and text on light system bars.
    Dark,
}

/// Soft input keyboard adjustment mode for the panel window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SoftInputMode {
    /// Resize the window contents so nothing is obscured by the keyboard.
    #[default]
    AdjustResize,
    /// Pan the window contents to keep the focused view visible.
    AdjustPan,
    /// Leave window sizing and position unchanged when keyboard appears.
    AdjustNothing,
}

impl PropEnum for SoftInputMode {
    fn js_name(&self) -> &'static str {
        match self {
            Self::AdjustResize => "adjustResize",
            Self::AdjustPan => "adjustPan",
            Self::AdjustNothing => "adjustNothing",
        }
    }
}

impl nsh_core::element::JsValue for SoftInputMode {
    fn ts_type(types: &mut TsTypes) -> String {
        if DECLARATIONS {
            // Also declare PanelError in module types so it appears in generated TypeScript declarations
            <PanelError as nsh_core::element::JsValue>::ts_type(types);
            types.declare("SoftInputMode", |_| {
                "/** Soft input keyboard adjustment mode for the panel window. */\nexport type SoftInputMode = \"adjustResize\" | \"adjustPan\" | \"adjustNothing\";".to_owned()
            })
        } else {
            String::new()
        }
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        match value.as_string().as_deref() {
            Some("adjustResize") => Ok(Self::AdjustResize),
            Some("adjustPan") => Ok(Self::AdjustPan),
            Some("adjustNothing") => Ok(Self::AdjustNothing),
            _ => Err(value.expected("one of \"adjustResize\" | \"adjustPan\" | \"adjustNothing\"")),
        }
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        let name = <Self as PropEnum>::js_name(self);
        host.new_string(name).map(|raw| JsOwned::new(host, raw))
    }
}

/// The origin that launched or invoked the panel session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PanelSource {
    /// Launched programmatically from within the host app.
    #[default]
    App,
    /// Launched via an external intent.
    External,
    /// Launched from a system notification.
    Notification,
    /// Launched from a Quick Settings tile.
    Tile,
    /// Launched from the Android share sheet (`ACTION_SEND`).
    Share,
    /// Launched from floating text selection (`ACTION_PROCESS_TEXT`).
    ProcessText,
    /// Launched from an Android Activity alias entry point.
    Alias,
}

impl PanelSource {
    /// Parses a panel source string into the corresponding enum variant.
    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "external" => Self::External,
            "notification" => Self::Notification,
            "tile" => Self::Tile,
            "share" | "send" => Self::Share,
            "processText" => Self::ProcessText,
            "alias" => Self::Alias,
            _ => Self::App,
        }
    }

    /// Returns the string representation of this panel source.
    pub fn as_str(&self) -> &'static str {
        <Self as PropEnum>::js_name(self)
    }
}

/// Options configuring a transparent overlay panel session.
#[derive(Debug, Clone, Default, PartialEq, JsObject, Serialize, Deserialize)]
#[prop(exact)]
#[serde(rename_all = "camelCase")]
pub struct PanelOptions {
    /// Optional caller-supplied parameters passed into the panel context.
    pub params: Option<JsonValue>,
    /// Whether background cross-window blur is enabled. Defaults to `true`.
    pub blur: Option<bool>,
    /// Target blur radius in density-independent pixels. Defaults to `32.0`.
    pub blur_radius_dp: Option<f32>,
    /// In-animation duration for cross-window blur in milliseconds. Defaults to `300`.
    pub blur_in_ms: Option<u32>,
    /// Out-animation duration for cross-window blur in milliseconds. Defaults to `200`.
    pub blur_out_ms: Option<u32>,
    /// Dim amount behind the panel window from 0.0 to 1.0. Defaults to `0.0`.
    pub dim_amount: Option<f32>,
    /// Status bar icon appearance (`auto`, `light`, or `dark`). Defaults to `auto`.
    pub status_bar_appearance: Option<BarAppearance>,
    /// Navigation bar icon appearance (`auto`, `light`, or `dark`). Defaults to `auto`.
    pub navigation_bar_appearance: Option<BarAppearance>,
    /// Window soft input adjustment mode. Defaults to `adjustResize`.
    pub soft_input_mode: Option<SoftInputMode>,
    /// Whether the panel can display over the keyguard/lockscreen. Defaults to `false`.
    pub show_when_locked: Option<bool>,
    /// Whether to finish and close the panel when the activity is stopped. Defaults to `false`.
    pub close_on_stop: Option<bool>,
    /// Whether to use default Android system activity transitions. Defaults to `false`.
    pub system_transition: Option<bool>,
    /// Optional WebSocket dev server URL override for hot reloading in development.
    pub dev_server_url: Option<String>,
}

impl PanelOptions {
    /// Whether blur is enabled, defaulting to `true`.
    pub fn blur(&self) -> bool {
        self.blur.unwrap_or(true)
    }

    /// Blur radius in density-independent pixels, defaulting to `32.0`.
    pub fn blur_radius_dp(&self) -> f32 {
        self.blur_radius_dp.unwrap_or(32.0)
    }

    /// Blur in-animation duration in milliseconds, defaulting to `300`.
    pub fn blur_in_ms(&self) -> u32 {
        self.blur_in_ms.unwrap_or(300)
    }

    /// Blur out-animation duration in milliseconds, defaulting to `200`.
    pub fn blur_out_ms(&self) -> u32 {
        self.blur_out_ms.unwrap_or(200)
    }

    /// Dim amount behind the window, clamped between `0.0` and `1.0`, defaulting to `0.0`.
    pub fn dim_amount(&self) -> f32 {
        self.dim_amount.unwrap_or(0.0).clamp(0.0, 1.0)
    }

    /// Status bar appearance, defaulting to [`BarAppearance::Auto`].
    pub fn status_bar_appearance(&self) -> BarAppearance {
        self.status_bar_appearance.unwrap_or_default()
    }

    /// Navigation bar appearance, defaulting to [`BarAppearance::Auto`].
    pub fn navigation_bar_appearance(&self) -> BarAppearance {
        self.navigation_bar_appearance.unwrap_or_default()
    }

    /// Soft input adjustment mode, defaulting to [`SoftInputMode::AdjustResize`].
    pub fn soft_input_mode(&self) -> SoftInputMode {
        self.soft_input_mode.unwrap_or_default()
    }

    /// Whether to show the panel when the device is locked, defaulting to `false`.
    pub fn show_when_locked(&self) -> bool {
        self.show_when_locked.unwrap_or(false)
    }

    /// Whether to finish and close the panel when stopped, defaulting to `false`.
    pub fn close_on_stop(&self) -> bool {
        self.close_on_stop.unwrap_or(false)
    }

    /// Whether to use default system Activity transitions, defaulting to `false`.
    pub fn system_transition(&self) -> bool {
        self.system_transition.unwrap_or(false)
    }
}

/// Options for opening or handing off focus to the main application Activity.
#[derive(Debug, Clone, Default, PartialEq, JsObject, Serialize, Deserialize)]
#[prop(exact)]
#[serde(rename_all = "camelCase")]
pub struct OpenMainAppOptions {
    /// Optional parameters to deliver to active main application listeners.
    pub params: Option<JsonValue>,
    /// Whether to close the active panel session when opening the main app. Defaults to `true`.
    pub close_panel: Option<bool>,
}

impl OpenMainAppOptions {
    /// Whether to close the panel session, defaulting to `true`.
    pub fn close_panel(&self) -> bool {
        self.close_panel.unwrap_or(true)
    }
}

/// Active panel session context passed to the panel window on launch.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[prop(exact)]
#[serde(rename_all = "camelCase")]
pub struct PanelContext {
    /// Unique identifier for this panel session.
    pub id: String,
    /// The entry point origin that launched this panel session.
    pub source: PanelSource,
    /// Whether cross-window blur is supported and enabled for this session.
    pub blur_enabled: bool,
    /// Optional external intent action (e.g. `android.intent.action.SEND`).
    pub action: Option<String>,
    /// Optional text payload extracted from external intent extras.
    pub text: Option<String>,
    /// Optional subject payload extracted from external intent extras.
    pub subject: Option<String>,
    /// Caller-supplied parameters isolated from framework metadata.
    pub params: Option<JsonValue>,
}

impl PanelContext {
    /// Decodes a namespaced [`PanelContext`] from raw host parameters.
    ///
    /// Looks for the reserved [`NSH_PANEL_KEY`] (`"nshPanel"`) object in `host_params`.
    /// Returns `None` if `host_params` is absent, not an object, or if `"nshPanel"`
    /// is missing, malformed, or missing a valid `id`.
    pub fn from_host_params(host_params: Option<&JsonValue>) -> Option<Self> {
        let root = host_params?.as_object()?;
        let panel = root.get(NSH_PANEL_KEY)?.as_object()?;

        let id = match panel.get("id") {
            Some(JsonValue::String(s)) if !s.is_empty() => s.clone(),
            _ => return None,
        };

        let source = match panel.get("source") {
            Some(JsonValue::String(s)) => PanelSource::from_str_lossy(s),
            _ => PanelSource::App,
        };

        let blur_enabled = match panel.get("blurEnabled") {
            Some(JsonValue::Bool(b)) => *b,
            _ => false,
        };

        let action = match panel.get("action") {
            Some(JsonValue::String(s)) => Some(s.clone()),
            _ => None,
        };

        let text = match panel.get("text") {
            Some(JsonValue::String(s)) => Some(s.clone()),
            _ => None,
        };

        let subject = match panel.get("subject") {
            Some(JsonValue::String(s)) => Some(s.clone()),
            _ => None,
        };

        let params = match panel.get("params") {
            Some(JsonValue::Null) | None => None,
            Some(val) => Some(val.clone()),
        };

        Some(Self {
            id,
            source,
            blur_enabled,
            action,
            text,
            subject,
            params,
        })
    }

    /// Encodes this [`PanelContext`] under the reserved [`NSH_PANEL_KEY`] in a JSON object.
    pub fn to_host_params(&self) -> JsonValue {
        let mut panel = serde_json::Map::new();
        panel.insert("id".into(), JsonValue::String(self.id.clone()));
        panel.insert(
            "source".into(),
            JsonValue::String(self.source.as_str().into()),
        );
        panel.insert("blurEnabled".into(), JsonValue::Bool(self.blur_enabled));

        if let Some(ref action) = self.action {
            panel.insert("action".into(), JsonValue::String(action.clone()));
        }
        if let Some(ref text) = self.text {
            panel.insert("text".into(), JsonValue::String(text.clone()));
        }
        if let Some(ref subject) = self.subject {
            panel.insert("subject".into(), JsonValue::String(subject.clone()));
        }
        if let Some(ref params) = self.params {
            panel.insert("params".into(), params.clone());
        }

        let mut root = serde_json::Map::new();
        root.insert(NSH_PANEL_KEY.into(), JsonValue::Object(panel));
        JsonValue::Object(root)
    }
}

/// An error returned by Panel operations or indicating feature unavailability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "message", rename_all = "camelCase")]
pub enum PanelError {
    /// The panel feature or operation is unavailable on this platform.
    Unavailable,
    /// An operation failed with a descriptive message.
    Failed(String),
}

impl PanelError {
    /// The machine-readable error code, if any.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            Self::Unavailable => Some(codes::UNAVAILABLE),
            Self::Failed(_) => None,
        }
    }

    /// The human-readable error message.
    pub fn message(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for PanelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => write!(f, "panel is unavailable on this platform"),
            Self::Failed(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for PanelError {}

impl From<PanelError> for JsError {
    fn from(error: PanelError) -> Self {
        match error {
            PanelError::Unavailable => {
                JsError::Error(error.to_string()).with_code(codes::UNAVAILABLE)
            }
            PanelError::Failed(msg) => JsError::Error(msg),
        }
    }
}

impl nsh_core::element::JsValue for PanelError {
    fn ts_type(types: &mut TsTypes) -> String {
        if DECLARATIONS {
            types.declare("PanelError", |_| {
                "/** An error thrown by Panel operations or indicating feature unavailability. */\nexport interface PanelError {\n  /** A stable machine-readable error code. */\n  code?: string;\n  /** A human-readable description of what failed. */\n  message: string;\n}".to_owned()
            })
        } else {
            String::new()
        }
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        if value.kind() != JsKind::Object {
            return Err(value.expected("an object"));
        }
        let code = value.field("code")?.get().as_string();
        if code.as_deref() == Some(codes::UNAVAILABLE) {
            Ok(Self::Unavailable)
        } else {
            let message = value
                .field("message")?
                .get()
                .as_string()
                .unwrap_or_default();
            Ok(Self::Failed(message))
        }
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        let owned = JsOwned::new(host, host.new_object()?);
        match self {
            Self::Unavailable => {
                let code_val = host.new_string(codes::UNAVAILABLE)?;
                host.set_field(owned.get().raw(), "code", code_val)?;
                let msg_val = host.new_string(&self.to_string())?;
                host.set_field(owned.get().raw(), "message", msg_val)?;
            }
            Self::Failed(msg) => {
                let msg_val = host.new_string(msg)?;
                host.set_field(owned.get().raw(), "message", msg_val)?;
            }
        }
        Ok(owned)
    }
}
