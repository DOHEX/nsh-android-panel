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
    let mut inner = JsonValue::from_iter([
        ("id", JsonValue::String(context.id.clone())),
        (
            "source",
            JsonValue::String(context.source.as_str().to_owned()),
        ),
        ("blurEnabled", JsonValue::Bool(context.blur_enabled)),
    ]);
    if let Some(map) = inner.as_object_mut() {
        if let Some(params) = &context.params {
            map.insert("params".to_owned(), params.clone());
        }
        if let Some(action) = &context.action {
            map.insert("action".to_owned(), JsonValue::String(action.clone()));
        }
        if let Some(text) = &context.text {
            map.insert("text".to_owned(), JsonValue::String(text.clone()));
        }
        if let Some(subject) = &context.subject {
            map.insert("subject".to_owned(), JsonValue::String(subject.clone()));
        }
    }

    match host_params {
        Some(mut root @ JsonValue::Object(_)) => {
            if let Some(map) = root.as_object_mut() {
                map.insert(PANEL_NAMESPACE_KEY.to_owned(), inner);
            }
            root
        }
        _ => JsonValue::from_iter([(PANEL_NAMESPACE_KEY, inner)]),
    }
}

/// Parses a **Panel Context** from `host_params` under [`PANEL_NAMESPACE_KEY`].
///
/// Returns `None` when the namespace key is absent, not an object, or contains malformed
/// framework metadata (`id`, `source`, `blurEnabled`, or non-string external intent fields).
pub fn parse_context(host_params: &JsonValue) -> Option<PanelContext> {
    let ns = host_params.get(PANEL_NAMESPACE_KEY)?;
    if !ns.is_object() {
        return None;
    }

    let id = required_non_empty_string(ns, "id")?;
    let source = required_non_empty_string(ns, "source").and_then(|s| PanelSource::parse(&s))?;
    let blur_enabled = ns.get("blurEnabled")?.as_bool()?;
    let params = ns.get("params").cloned();
    let action = optional_string(ns, "action").ok()?;
    let text = optional_string(ns, "text").ok()?;
    let subject = optional_string(ns, "subject").ok()?;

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

/// Reads an optional string field from a JSON object.
///
/// Returns `Ok(None)` when absent or `null`, `Ok(Some(value))` for a string, and `Err` for any
/// other JSON type.
pub(crate) fn optional_string(object: &JsonValue, key: &str) -> Result<Option<String>, String> {
    match object.get(key) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(format!("`{key}` must be a string")),
    }
}

fn required_non_empty_string(object: &JsonValue, key: &str) -> Option<String> {
    let value = object.get(key)?.as_str()?;
    if value.trim().is_empty() {
        None
    } else {
        Some(value.to_owned())
    }
}
