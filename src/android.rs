//! Android **Panel Host** JNI adapter and pure-Rust session store helpers.

use std::collections::HashMap;
#[cfg(target_os = "android")]
use std::sync::{Arc, Mutex, MutexGuard};

use nsh_core::JsonValue;

use crate::{
    context::parse_context,
    types::{BarAppearance, PanelContext, PanelOptions, SoftInputMode},
};

fn bar_appearance_wire(value: BarAppearance) -> &'static str {
    match value {
        BarAppearance::Auto => "auto",
        BarAppearance::Light => "light",
        BarAppearance::Dark => "dark",
    }
}

fn soft_input_mode_wire(value: SoftInputMode) -> &'static str {
    match value {
        SoftInputMode::AdjustResize => "adjustResize",
        SoftInputMode::AdjustPan => "adjustPan",
        SoftInputMode::AdjustNothing => "adjustNothing",
    }
}

/// Java bridge class name loaded via the application `ClassLoader`.
pub(crate) const BRIDGE_CLASS_DOT: &str = "io.github.dohex.nsh.panel.PanelBridge";

/// JNI method contract for `PanelBridge.open`.
pub(crate) const JNI_METHOD_OPEN: (&str, &str) = (
    "open",
    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
);

/// JNI method contract for `PanelBridge.close`.
pub(crate) const JNI_METHOD_CLOSE: (&str, &str) = ("close", "(Landroid/app/Activity;)Z");

/// JNI method contract for `PanelBridge.activePanelId`.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const JNI_METHOD_ACTIVE_PANEL_ID: (&str, &str) =
    ("activePanelId", "()Ljava/lang/String;");

#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
#[derive(Debug, Default)]
pub(crate) struct AndroidSessionStore {
    sessions: HashMap<String, PanelContext>,
    order: Vec<String>,
    active_id: Option<String>,
}

#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
impl AndroidSessionStore {
    pub(crate) fn on_session_started(&mut self, panel_id: String, context_json: &str) -> bool {
        let Ok(value) = serde_json::from_str::<JsonValue>(context_json) else {
            return false;
        };
        let Some(context) = parse_context(&value) else {
            return false;
        };
        if !self.sessions.contains_key(&panel_id) {
            self.order.push(panel_id.clone());
        }
        self.sessions.insert(panel_id.clone(), context);
        self.active_id = Some(panel_id);
        true
    }

    pub(crate) fn on_session_destroyed(&mut self, panel_id: &str) {
        self.sessions.remove(panel_id);
        self.order.retain(|id| id != panel_id);
        if self.active_id.as_deref() == Some(panel_id) {
            self.active_id = self.order.last().cloned();
        }
    }

    pub(crate) fn current(&self) -> Option<PanelContext> {
        let active = self.active_id.as_ref()?;
        self.sessions.get(active).cloned()
    }
}

#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) fn encode_open_options_json(options: &PanelOptions) -> String {
    let normalized = options.clone().normalized();
    let mut map = serde_json::Map::new();
    map.insert("blur".to_owned(), JsonValue::Bool(normalized.blur));
    map.insert(
        "blurRadiusDp".to_owned(),
        JsonValue::from(f64::from(normalized.blur_radius_dp)),
    );
    map.insert(
        "blurInMs".to_owned(),
        JsonValue::from(u64::from(normalized.blur_in_ms)),
    );
    map.insert(
        "blurOutMs".to_owned(),
        JsonValue::from(u64::from(normalized.blur_out_ms)),
    );
    map.insert(
        "dimAmount".to_owned(),
        JsonValue::from(f64::from(normalized.dim_amount)),
    );
    map.insert(
        "statusBarAppearance".to_owned(),
        JsonValue::String(bar_appearance_wire(normalized.status_bar_appearance).to_owned()),
    );
    map.insert(
        "navigationBarAppearance".to_owned(),
        JsonValue::String(bar_appearance_wire(normalized.navigation_bar_appearance).to_owned()),
    );
    map.insert(
        "softInputMode".to_owned(),
        JsonValue::String(soft_input_mode_wire(normalized.soft_input_mode).to_owned()),
    );
    map.insert(
        "showWhenLocked".to_owned(),
        JsonValue::Bool(normalized.show_when_locked),
    );
    map.insert(
        "closeOnStop".to_owned(),
        JsonValue::Bool(normalized.close_on_stop),
    );
    map.insert(
        "systemTransition".to_owned(),
        JsonValue::Bool(normalized.system_transition),
    );
    if let Some(url) = normalized.dev_server_url {
        map.insert("devServerUrl".to_owned(), JsonValue::String(url));
    }
    serde_json::to_string(&JsonValue::Object(map)).unwrap_or_else(|_| "{}".to_owned())
}

#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) fn encode_params_json(params: Option<&JsonValue>) -> Option<String> {
    params.and_then(|value| serde_json::to_string(value).ok())
}

#[cfg(target_os = "android")]
static SESSION_STORE: Mutex<Option<AndroidSessionStore>> = Mutex::new(None);

#[cfg(target_os = "android")]
fn session_store() -> MutexGuard<'static, Option<AndroidSessionStore>> {
    SESSION_STORE.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(target_os = "android")]
mod platform {
    use std::sync::OnceLock;

    use nsh::jni::{
        JNIEnv,
        objects::{GlobalRef, JClass, JObject, JString, JValue},
    };

    use super::*;
    use crate::{
        host::{PanelFuture, PanelHost, PanelResult},
        types::{OpenMainAppOptions, PanelError, PanelSource},
    };

    pub(super) struct AndroidPanelHost;

    fn app_context() -> JObject<'static> {
        // SAFETY: NSH initializes ndk-context with a process-lifetime global ref to the
        // Application Context when the first NshView is constructed.
        unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) }
    }

    fn bridge_class<'local>(env: &mut JNIEnv<'local>) -> nsh::jni::errors::Result<GlobalRef> {
        static BRIDGE_CLASS: OnceLock<GlobalRef> = OnceLock::new();
        if let Some(class) = BRIDGE_CLASS.get() {
            return Ok(class.clone());
        }
        let context = app_context();
        let loader = env
            .call_method(&context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let name = env.new_string(BRIDGE_CLASS_DOT)?;
        let loaded = env
            .call_method(
                &loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        let global = env.new_global_ref(loaded)?;
        let _ = BRIDGE_CLASS.set(global.clone());
        Ok(global)
    }

    fn call_open_with_context(
        env: &mut JNIEnv<'_>,
        context: &JObject<'_>,
        params_json: Option<&str>,
        options_json: &str,
    ) -> PanelResult {
        let result = (|| -> nsh::jni::errors::Result<Option<String>> {
            let class = bridge_class(env)?;
            let class_ref: &JClass<'_> = class.as_obj().into();
            let source = env.new_string(PanelSource::InApp.as_str())?;
            let params_obj = match params_json {
                Some(raw) => JObject::from(env.new_string(raw)?),
                None => JObject::null(),
            };
            let options = env.new_string(options_json)?;
            let returned = env
                .call_static_method(
                    class_ref,
                    JNI_METHOD_OPEN.0,
                    JNI_METHOD_OPEN.1,
                    &[
                        JValue::Object(context),
                        JValue::Object(&source),
                        JValue::Object(&params_obj),
                        JValue::Object(&options),
                    ],
                )?
                .l()?;
            if returned.is_null() {
                return Ok(None);
            }
            let message = JString::from(returned);
            Ok(Some(env.get_string(&message)?.into()))
        })();

        match result {
            Ok(None) => Ok(()),
            Ok(Some(message)) => Err(PanelError::Host(message)),
            Err(err) => Err(PanelError::Host(format!("JNI open failed: {err}"))),
        }
    }

    fn open_on_main_thread(params_json: Option<String>, options_json: String) -> PanelResult {
        nsh::with_env(|env| {
            let presenting = nsh::presenting_activity(env).ok().flatten();
            let fallback;
            let context = match presenting.as_ref() {
                Some(activity) => activity.as_obj(),
                None => {
                    fallback = app_context();
                    &fallback
                }
            };
            Ok(call_open_with_context(
                env,
                context,
                params_json.as_deref(),
                &options_json,
            ))
        })
        .unwrap_or_else(|err| Err(PanelError::Host(format!("JNI open unavailable: {err}"))))
    }

    fn open_with_app_context(params_json: Option<String>, options_json: String) -> PanelResult {
        nsh::with_env(|env| {
            let context = app_context();
            Ok(call_open_with_context(
                env,
                &context,
                params_json.as_deref(),
                &options_json,
            ))
        })
        .unwrap_or_else(|err| Err(PanelError::Host(format!("JNI open unavailable: {err}"))))
    }

    fn call_close_with_activity(env: &mut JNIEnv<'_>, activity: &JObject<'_>) -> PanelResult {
        let result = (|| -> nsh::jni::errors::Result<bool> {
            let class = bridge_class(env)?;
            let class_ref: &JClass<'_> = class.as_obj().into();
            env.call_static_method(
                class_ref,
                JNI_METHOD_CLOSE.0,
                JNI_METHOD_CLOSE.1,
                &[JValue::Object(activity)],
            )?
            .z()
        })();
        match result {
            Ok(_) => Ok(()),
            Err(err) => Err(PanelError::Host(format!("JNI close failed: {err}"))),
        }
    }

    fn close_on_main_thread() -> PanelResult {
        nsh::with_env(|env| {
            let presenting = nsh::presenting_activity(env).ok().flatten();
            let activity = presenting
                .as_ref()
                .map_or_else(JObject::null, |global| unsafe {
                    JObject::from_raw(global.as_obj().as_raw())
                });
            Ok(call_close_with_activity(env, &activity))
        })
        .unwrap_or_else(|err| Err(PanelError::Host(format!("JNI close unavailable: {err}"))))
    }

    fn close_without_presenting() -> PanelResult {
        nsh::with_env(|env| {
            let activity = JObject::null();
            Ok(call_close_with_activity(env, &activity))
        })
        .unwrap_or_else(|err| Err(PanelError::Host(format!("JNI close unavailable: {err}"))))
    }

    impl PanelHost for AndroidPanelHost {
        fn is_supported(&self) -> bool {
            true
        }

        fn is_blur_supported(&self) -> bool {
            false
        }

        fn current(&self) -> Option<PanelContext> {
            session_store()
                .as_ref()
                .and_then(AndroidSessionStore::current)
        }

        fn open(&self, options: PanelOptions) -> PanelFuture {
            let params_json = encode_params_json(options.params.as_ref());
            let options_json = encode_open_options_json(&options);
            if nsh_core::element::try_os().is_some() {
                let task = nsh_core::element::run_on_main_thread(move || {
                    open_on_main_thread(params_json, options_json)
                });
                Box::pin(async move {
                    task.await
                        .unwrap_or_else(|err| Err(PanelError::Host(err.to_string())))
                })
            } else {
                let result = open_with_app_context(params_json, options_json);
                Box::pin(std::future::ready(result))
            }
        }

        fn close(&self) -> PanelFuture {
            if nsh_core::element::try_os().is_some() {
                let task = nsh_core::element::run_on_main_thread(close_on_main_thread);
                Box::pin(async move {
                    task.await
                        .unwrap_or_else(|err| Err(PanelError::Host(err.to_string())))
                })
            } else {
                let result = close_without_presenting();
                Box::pin(std::future::ready(result))
            }
        }

        fn set_blur(&self, _radius_dp: f32, _duration_ms: Option<u32>) -> PanelFuture {
            Box::pin(std::future::ready(Ok(())))
        }

        fn unblur(&self, _duration_ms: Option<u32>) -> PanelFuture {
            Box::pin(std::future::ready(Ok(())))
        }

        fn open_main_app(&self, _options: OpenMainAppOptions) -> PanelFuture {
            Box::pin(std::future::ready(Ok(())))
        }
    }

    /// Receives `PanelBridge.nativeOnSessionStarted(panelId, contextJson)`.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnSessionStarted(
        mut env: JNIEnv<'_>,
        _class: JClass<'_>,
        panel_id: JString<'_>,
        context_json: JString<'_>,
    ) {
        if panel_id.is_null() || context_json.is_null() {
            return;
        }
        let Ok(panel_id) = env.get_string(&panel_id).map(String::from) else {
            return;
        };
        let Ok(context_json) = env.get_string(&context_json).map(String::from) else {
            return;
        };
        session_store()
            .get_or_insert_with(AndroidSessionStore::default)
            .on_session_started(panel_id, &context_json);
    }

    /// Receives `PanelBridge.nativeOnSessionDestroyed(panelId)`.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_io_github_dohex_nsh_panel_PanelBridge_nativeOnSessionDestroyed(
        mut env: JNIEnv<'_>,
        _class: JClass<'_>,
        panel_id: JString<'_>,
    ) {
        if panel_id.is_null() {
            return;
        }
        let Ok(panel_id) = env.get_string(&panel_id).map(String::from) else {
            return;
        };
        if let Some(store) = session_store().as_mut() {
            store.on_session_destroyed(&panel_id);
        }
    }
}

#[cfg(target_os = "android")]
pub(crate) fn host() -> Arc<dyn crate::host::PanelHost> {
    Arc::new(platform::AndroidPanelHost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BarAppearance, PanelSource, SoftInputMode};

    #[test]
    fn session_store_tracks_single_instance_replacement_and_stale_destroy() {
        let mut store = AndroidSessionStore::default();
        assert_eq!(store.current(), None);

        assert!(store.on_session_started(
            "panel-1".to_owned(),
            r#"{"nshPanel":{"id":"panel-1","source":"inApp","blurEnabled":false,"params":{"step":1}}}"#,
        ));
        assert_eq!(store.current().map(|c| c.id), Some("panel-1".to_owned()));

        assert!(store.on_session_started(
            "panel-2".to_owned(),
            r#"{"nshPanel":{"id":"panel-2","source":"share","blurEnabled":true,"params":{"step":2}}}"#,
        ));
        assert_eq!(store.current().map(|c| c.id), Some("panel-2".to_owned()));

        // Stale onDestroy for panel-1 must not clear newer active panel-2.
        store.on_session_destroyed("panel-1");
        assert_eq!(store.current().map(|c| c.id), Some("panel-2".to_owned()));

        store.on_session_destroyed("panel-2");
        assert_eq!(store.current(), None);
    }

    #[test]
    fn session_store_falls_back_when_active_destroyed_with_older_live() {
        let mut store = AndroidSessionStore::default();
        assert!(store.on_session_started(
            "panel-1".to_owned(),
            r#"{"nshPanel":{"id":"panel-1","source":"inApp","blurEnabled":false}}"#,
        ));
        assert!(store.on_session_started(
            "panel-2".to_owned(),
            r#"{"nshPanel":{"id":"panel-2","source":"inApp","blurEnabled":false}}"#,
        ));
        store.on_session_destroyed("panel-2");
        assert_eq!(store.current().map(|c| c.id), Some("panel-1".to_owned()));
        store.on_session_destroyed("panel-1");
        assert_eq!(store.current(), None);
    }

    #[test]
    fn session_store_rejects_malformed_context_json() {
        let mut store = AndroidSessionStore::default();
        assert!(!store.on_session_started("panel-1".to_owned(), "{broken"));
        assert!(!store.on_session_started("panel-1".to_owned(), r#"{"foo":"bar"}"#));
        assert_eq!(store.current(), None);
    }

    #[test]
    fn encode_open_options_json_normalizes_and_serializes_fields() {
        let options = PanelOptions {
            blur: false,
            blur_radius_dp: -4.0,
            blur_in_ms: 120,
            blur_out_ms: 80,
            dim_amount: 1.5,
            status_bar_appearance: BarAppearance::Light,
            navigation_bar_appearance: BarAppearance::Dark,
            soft_input_mode: SoftInputMode::AdjustPan,
            show_when_locked: true,
            close_on_stop: true,
            system_transition: true,
            dev_server_url: Some("ws://10.0.2.2:8790/ws".to_owned()),
            params: Some(JsonValue::from_iter([("k", JsonValue::from("v"))])),
        };
        let encoded = encode_open_options_json(&options);
        let parsed: JsonValue = serde_json::from_str(&encoded).expect("valid options JSON");
        assert_eq!(parsed["blur"], JsonValue::Bool(false));
        assert_eq!(parsed["blurRadiusDp"].as_f64(), Some(0.0));
        assert_eq!(parsed["blurInMs"].as_u64(), Some(120));
        assert_eq!(parsed["blurOutMs"].as_u64(), Some(80));
        assert_eq!(parsed["dimAmount"].as_f64(), Some(1.0));
        assert_eq!(parsed["statusBarAppearance"].as_str(), Some("light"));
        assert_eq!(parsed["navigationBarAppearance"].as_str(), Some("dark"));
        assert_eq!(parsed["softInputMode"].as_str(), Some("adjustPan"));
        assert_eq!(parsed["showWhenLocked"], JsonValue::Bool(true));
        assert_eq!(parsed["closeOnStop"], JsonValue::Bool(true));
        assert_eq!(parsed["systemTransition"], JsonValue::Bool(true));
        assert_eq!(
            parsed["devServerUrl"].as_str(),
            Some("ws://10.0.2.2:8790/ws")
        );
        assert!(parsed.get("params").is_none());

        assert_eq!(encode_params_json(None), None);
        assert_eq!(
            encode_params_json(Some(&JsonValue::Null)),
            Some("null".to_owned())
        );
        assert_eq!(
            encode_params_json(options.params.as_ref()),
            Some(r#"{"k":"v"}"#.to_owned())
        );

        assert_eq!(PanelSource::InApp.as_str(), "inApp");
    }

    #[test]
    fn jni_contract_constants_match_panel_bridge() {
        assert_eq!(BRIDGE_CLASS_DOT, "io.github.dohex.nsh.panel.PanelBridge");
        assert_eq!(JNI_METHOD_OPEN.0, "open");
        assert_eq!(JNI_METHOD_CLOSE.0, "close");
        assert_eq!(JNI_METHOD_ACTIVE_PANEL_ID.0, "activePanelId");
    }
}
