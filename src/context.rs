//! Reserved-namespace encoding and decoding for **Panel Context**.

use nsh_core::JsonValue;

use crate::types::{PanelContext, PanelSource};

/// Single reserved top-level key in `host.params` holding **Panel Context**.
pub const PANEL_NAMESPACE_KEY: &str = "nshPanel";

/// Encodes `context` into a JSON object containing only [`PANEL_NAMESPACE_KEY`].
pub fn encode_context(context: &PanelContext) -> JsonValue {
    encode_into_host_params(None, context)
}

/// Inserts encoded `context` under [`PANEL_NAMESPACE_KEY`] into `host_params`.
///
/// Existing sibling keys in `host_params` are preserved when `host_params` is a JSON object.
/// Non-object or missing `host_params` values are replaced with a new JSON object containing
/// only [`PANEL_NAMESPACE_KEY`].
pub fn encode_into_host_params(
    host_params: Option<JsonValue>,
    context: &PanelContext,
) -> JsonValue {
    let mut root = match host_params {
        Some(JsonValue::Object(map)) => map,
        _ => JsonValue::Object(Default::default())
            .as_object()
            .cloned()
            .unwrap_or_default(),
    };

    let mut inner = JsonValue::Object(Default::default())
        .as_object()
        .cloned()
        .unwrap_or_default();
    inner.insert("id".to_owned(), JsonValue::String(context.id.clone()));
    inner.insert(
        "source".to_owned(),
        JsonValue::String(context.source.as_str().to_owned()),
    );
    inner.insert(
        "blurEnabled".to_owned(),
        JsonValue::Bool(context.blur_enabled),
    );

    if let Some(params) = &context.params {
        inner.insert("params".to_owned(), params.clone());
    }
    if let Some(action) = &context.action {
        inner.insert("action".to_owned(), JsonValue::String(action.clone()));
    }
    if let Some(text) = &context.text {
        inner.insert("text".to_owned(), JsonValue::String(text.clone()));
    }
    if let Some(subject) = &context.subject {
        inner.insert("subject".to_owned(), JsonValue::String(subject.clone()));
    }

    root.insert(PANEL_NAMESPACE_KEY.to_owned(), JsonValue::Object(inner));
    JsonValue::Object(root)
}

/// Parses a **Panel Context** from `host_params` under [`PANEL_NAMESPACE_KEY`].
///
/// Returns `None` when the namespace key is absent, not an object, or contains malformed
/// framework metadata (`id`, `source`, `blurEnabled`, or non-string external intent fields).
pub fn parse_context(host_params: &JsonValue) -> Option<PanelContext> {
    let ns = host_params
        .as_object()?
        .get(PANEL_NAMESPACE_KEY)?
        .as_object()?;

    let id = required_non_empty_string(ns, "id")?;
    let source = required_non_empty_string(ns, "source").and_then(|s| PanelSource::parse(&s))?;
    let blur_enabled = ns.get("blurEnabled")?.as_bool()?;
    let params = ns.get("params").filter(|v| !v.is_null()).cloned();
    let action = optional_string(ns, "action")?;
    let text = optional_string(ns, "text")?;
    let subject = optional_string(ns, "subject")?;

    Some(PanelContext {
        id,
        source,
        blur_enabled,
        params,
        action,
        text,
        subject,
    })
}

fn required_non_empty_string(map: &impl JsonMapExt, key: &str) -> Option<String> {
    let value = map.get_value(key)?.as_str()?;
    if value.trim().is_empty() {
        None
    } else {
        Some(value.to_owned())
    }
}

fn optional_string(map: &impl JsonMapExt, key: &str) -> Option<Option<String>> {
    match map.get_value(key) {
        None | Some(JsonValue::Null) => Some(None),
        Some(JsonValue::String(value)) => Some(Some(value.clone())),
        Some(_) => None,
    }
}

trait JsonMapExt {
    fn get_value(&self, key: &str) -> Option<&JsonValue>;
}

impl JsonMapExt for nsh_core::element::__private::JsonMap<String, JsonValue> {
    fn get_value(&self, key: &str) -> Option<&JsonValue> {
        self.get(key)
    }
}
