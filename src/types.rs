//! Public data model, options, defaults, and error types for `nsh-android-panel`.

use std::fmt;

use nsh_core::{
    JsonValue,
    element::{JsHost, JsIn, JsOwned, JsValue, PropError, TsTypes, codes},
    prelude::*,
};

/// Default **Cross-Window Blur** radius in density-independent pixels (`dp`).
pub const DEFAULT_BLUR_RADIUS_DP: f32 = 32.0;
/// Default duration in milliseconds for animating **Cross-Window Blur** in.
pub const DEFAULT_BLUR_IN_MS: u32 = 300;
/// Default duration in milliseconds for animating **Cross-Window Blur** out.
pub const DEFAULT_BLUR_OUT_MS: u32 = 200;
/// Default native window dim amount (`0.0`, no dimming).
pub const DEFAULT_DIM_AMOUNT: f32 = 0.0;

/// System bar icon appearance for a **Panel Host** window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PropEnum)]
pub enum BarAppearance {
    /// Match the system or app appearance automatically.
    #[default]
    Auto,
    /// Render light system bar icons (for dark backgrounds).
    Light,
    /// Render dark system bar icons (for light backgrounds).
    Dark,
}

/// Soft keyboard adjustment mode for a **Panel Host** window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PropEnum)]
pub enum SoftInputMode {
    /// Resize the **Panel** window so content stays visible above the keyboard.
    #[default]
    AdjustResize,
    /// Pan the **Panel** window so the focused field stays visible.
    AdjustPan,
    /// Do not resize or pan the **Panel** window when the keyboard opens.
    AdjustNothing,
}

/// Origin that launched a **Panel Session**.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub enum PanelSource {
    /// Launched from inside the host app via `Panel.open`.
    #[default]
    InApp,
    /// Launched via an external `Intent` without a more specific source.
    External,
    /// Launched via an `ACTION_PROCESS_TEXT` entry point.
    ProcessText,
    /// Launched via an `ACTION_SEND` entry point.
    Share,
    /// Launched via a Quick Settings tile.
    Tile,
    /// Launched via a notification action or tap.
    Notification,
    /// Launched via a launcher shortcut.
    Shortcut,
    /// Launched via an app-defined custom source identifier.
    Custom(String),
}

impl PanelSource {
    /// Returns the canonical wire string for this source.
    pub fn as_str(&self) -> &str {
        match self {
            Self::InApp => "inApp",
            Self::External => "external",
            Self::ProcessText => "processText",
            Self::Share => "share",
            Self::Tile => "tile",
            Self::Notification => "notification",
            Self::Shortcut => "shortcut",
            Self::Custom(value) => value.as_str(),
        }
    }

    /// Parses a wire string into a [`PanelSource`], rejecting empty or whitespace-only values.
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.trim().is_empty() {
            return None;
        }
        Some(match raw {
            "inApp" => Self::InApp,
            "external" => Self::External,
            "processText" => Self::ProcessText,
            "share" => Self::Share,
            "tile" => Self::Tile,
            "notification" => Self::Notification,
            "shortcut" => Self::Shortcut,
            other => Self::Custom(other.to_owned()),
        })
    }
}

impl fmt::Display for PanelSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl JsValue for PanelSource {
    fn ts_type(types: &mut TsTypes) -> String {
        types.declare("PanelSource", |_| {
            "/** Origin that launched a **Panel Session**. */\n\
             export type PanelSource = \"inApp\" | \"external\" | \"processText\" | \"share\" | \"tile\" | \"notification\" | \"shortcut\" | (string & {});"
                .to_owned()
        })
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        let raw = value
            .as_string()
            .ok_or_else(|| value.expected("a non-empty PanelSource string"))?;
        Self::parse(&raw).ok_or_else(|| PropError("expected a non-empty PanelSource string".into()))
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        Ok(JsOwned::new(host, host.new_string(self.as_str())?))
    }
}

/// Framework metadata and caller payload for an active **Panel Session**.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PanelContext {
    /// Unique identifier for the current **Panel Session**.
    pub id: String,
    /// Origin that launched this **Panel Session**.
    pub source: PanelSource,
    /// Whether **Cross-Window Blur** is currently enabled for this **Panel Session**.
    pub blur_enabled: bool,
    /// Arbitrary caller-provided JSON payload isolated from framework fields.
    #[prop(skip_none)]
    pub params: Option<JsonValue>,
    /// Optional external Android `Intent` action string.
    #[prop(skip_none)]
    pub action: Option<String>,
    /// Optional extracted plain-text payload from an external `Intent`.
    #[prop(skip_none)]
    pub text: Option<String>,
    /// Optional extracted subject string from an external `Intent`.
    #[prop(skip_none)]
    pub subject: Option<String>,
}

/// Visual, **Cross-Window Blur**, and lifecycle options when opening a **Panel Session**.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PanelOptions {
    /// Arbitrary caller-provided JSON payload delivered to the **Panel**.
    pub params: Option<JsonValue>,
    /// Whether to enable **Cross-Window Blur** when supported by the device (`true`).
    #[prop(default = true)]
    pub blur: bool,
    /// Target **Cross-Window Blur** radius in `dp` (`32.0`).
    #[prop(default = DEFAULT_BLUR_RADIUS_DP)]
    pub blur_radius_dp: f32,
    /// Duration in milliseconds to animate **Cross-Window Blur** in (`300`).
    #[prop(default = DEFAULT_BLUR_IN_MS)]
    pub blur_in_ms: u32,
    /// Duration in milliseconds to animate **Cross-Window Blur** out (`200`).
    #[prop(default = DEFAULT_BLUR_OUT_MS)]
    pub blur_out_ms: u32,
    /// Native window dim amount behind the **Panel**, clamped to `0.0..=1.0` (`0.0`).
    #[prop(default = DEFAULT_DIM_AMOUNT)]
    pub dim_amount: f32,
    /// Status bar icon appearance (`"auto"`).
    #[prop(default)]
    pub status_bar_appearance: BarAppearance,
    /// Navigation bar icon appearance (`"auto"`).
    #[prop(default)]
    pub navigation_bar_appearance: BarAppearance,
    /// Soft keyboard adjustment mode (`"adjustResize"`).
    #[prop(default)]
    pub soft_input_mode: SoftInputMode,
    /// Whether the **Panel** may appear over the lock screen (`false`).
    #[prop(default = false)]
    pub show_when_locked: bool,
    /// Whether to finish the **Panel Session** when the Activity stops (`false`).
    #[prop(default = false)]
    pub close_on_stop: bool,
    /// Whether to keep Android's default Activity open/close transition (`false`).
    #[prop(default = false)]
    pub system_transition: bool,
    /// Optional dev-server WebSocket URL override for TSX development mode.
    pub dev_server_url: Option<String>,
}

impl Default for PanelOptions {
    fn default() -> Self {
        Self {
            params: None,
            blur: true,
            blur_radius_dp: DEFAULT_BLUR_RADIUS_DP,
            blur_in_ms: DEFAULT_BLUR_IN_MS,
            blur_out_ms: DEFAULT_BLUR_OUT_MS,
            dim_amount: DEFAULT_DIM_AMOUNT,
            status_bar_appearance: BarAppearance::Auto,
            navigation_bar_appearance: BarAppearance::Auto,
            soft_input_mode: SoftInputMode::AdjustResize,
            show_when_locked: false,
            close_on_stop: false,
            system_transition: false,
            dev_server_url: None,
        }
    }
}

impl PanelOptions {
    /// Returns a copy with numeric ranges clamped to valid bounds.
    ///
    /// - `dim_amount` is clamped to `0.0..=1.0` (non-finite values become `0.0`).
    /// - `blur_radius_dp` is clamped to `>= 0.0` (non-finite values become `0.0`).
    pub fn normalized(mut self) -> Self {
        self.dim_amount = clamp_unit(self.dim_amount);
        self.blur_radius_dp = clamp_non_negative(self.blur_radius_dp);
        self
    }
}

/// Options for triggering a **Main App Handoff** from a **Panel Session**.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct OpenMainAppOptions {
    /// Optional JSON payload delivered to `onMainAppHandoff` listeners in the main app.
    pub params: Option<JsonValue>,
    /// Whether to close the active **Panel Session** after launching the main app (`true`).
    #[prop(default = true)]
    pub close_panel: bool,
}

impl Default for OpenMainAppOptions {
    fn default() -> Self {
        Self {
            params: None,
            close_panel: true,
        }
    }
}

/// Error returned by **Panel Host** operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelError {
    /// **Panel Host** is unavailable on the current platform (`ERR_FEATURE_UNAVAILABLE_ON_PLATFORM`).
    Unavailable,
    /// Caller supplied an invalid argument (`ERR_INVALID_ARG_VALUE`).
    InvalidArgument(String),
    /// The **Panel Host** adapter reported a failure (`ERR_NSH_HOST_ERROR`).
    Host(String),
}

impl PanelError {
    /// Returns the stable NSH/Node-style error code for this error.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable => codes::UNAVAILABLE,
            Self::InvalidArgument(_) => "ERR_INVALID_ARG_VALUE",
            Self::Host(_) => codes::HOST_ERROR,
        }
    }

    /// Converts this error into a [`JsError`] carrying its stable `code` property.
    pub fn to_js(&self) -> JsError {
        let base = match self {
            Self::Unavailable | Self::Host(_) => JsError::Error(self.to_string()),
            Self::InvalidArgument(_) => JsError::Type(self.to_string()),
        };
        base.with_code(self.code())
    }
}

impl fmt::Display for PanelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("Panel is unavailable on this platform"),
            Self::InvalidArgument(message) => write!(f, "invalid Panel argument: {message}"),
            Self::Host(message) => write!(f, "Panel host error: {message}"),
        }
    }
}

impl std::error::Error for PanelError {}

impl From<PanelError> for JsError {
    fn from(error: PanelError) -> Self {
        error.to_js()
    }
}

pub(crate) fn clamp_non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

pub(crate) fn clamp_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
