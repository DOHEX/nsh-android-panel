use nsh_android_panel::{FAKE_NAME, OpenMainAppOptions, Panel, PanelOptions};
use nsh_core::{JsonValue, element::Stop, prelude::*};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

fn start<C: Component>() -> Headless
where
    C::Props: Default,
{
    Headless::start(EngineConfig {
        ui_sets: vec![nsh_android_panel::registry()],
        ..EngineConfig::new(Root::of::<C>())
    })
    .expect("start headless engine with nsh-android-panel fake host")
}

fn json_obj(entries: impl IntoIterator<Item = (&'static str, JsonValue)>) -> JsonValue {
    JsonValue::from_iter(entries)
}

#[component]
fn LifecycleApp() -> impl IntoElement {
    let supported = signal(Panel::is_supported());
    let blur_supported = signal(Panel::is_blur_supported());
    let current_id = signal(SharedString::from("none"));
    let current_params = signal(SharedString::from("none"));
    let last_params_event = signal(SharedString::from("none"));
    let last_blur_event = signal(SharedString::from("none"));
    let last_error = signal(SharedString::from("none"));

    let stop_params = Panel::on_params_change(move |params| {
        last_params_event.set(params.to_string().into());
        if let Some(ctx) = Panel::current() {
            current_id.set(ctx.id.into());
            current_params.set(
                ctx.params
                    .map_or_else(|| "none".to_owned(), |p| p.to_string())
                    .into(),
            );
        }
    });
    let stop_blur = Panel::on_blur_change(move |enabled| {
        blur_supported.set(enabled);
        last_blur_event.set(enabled.to_string().into());
    });
    cleanup(move || {
        drop(stop_params);
        drop(stop_blur);
    });

    let sync_current = move || match Panel::current() {
        Some(ctx) => {
            current_id.set(ctx.id.into());
            current_params.set(
                ctx.params
                    .map_or_else(|| "none".to_owned(), |p| p.to_string())
                    .into(),
            );
        }
        None => {
            current_id.set("none".into());
            current_params.set("none".into());
        }
    };

    view()
        .flex_1()
        .child(text(move || format!("supported:{}", supported.get())))
        .child(text(move || format!("blur:{}", blur_supported.get())))
        .child(text(move || format!("id:{}", current_id.get())))
        .child(text(move || format!("params:{}", current_params.get())))
        .child(text(move || {
            format!("paramsEvent:{}", last_params_event.get())
        }))
        .child(text(move || format!("blurEvent:{}", last_blur_event.get())))
        .child(text(move || format!("error:{}", last_error.get())))
        .child(
            view()
                .test_id("open")
                .on_press(move || {
                    spawn(async move {
                        let opts = PanelOptions {
                            params: Some(json_obj([("step", JsonValue::from("first"))])),
                            ..PanelOptions::default()
                        };
                        match Panel::open(opts).await {
                            Ok(()) => {
                                last_error.set("none".into());
                                sync_current();
                            }
                            Err(err) => last_error.set(err.code().into()),
                        }
                    });
                })
                .child(text("Open")),
        )
        .child(
            view()
                .test_id("relaunch")
                .on_press(move || {
                    spawn(async move {
                        let opts = PanelOptions {
                            params: Some(json_obj([("step", JsonValue::from("second"))])),
                            ..PanelOptions::default()
                        };
                        if let Err(err) = Panel::open(opts).await {
                            last_error.set(err.code().into());
                        }
                        sync_current();
                    });
                })
                .child(text("Relaunch")),
        )
        .child(
            view()
                .test_id("set-blur")
                .on_press(move || {
                    spawn(async move {
                        let _ = Panel::set_blur(18.0, Some(120)).await;
                        sync_current();
                    });
                })
                .child(text("SetBlur")),
        )
        .child(
            view()
                .test_id("unblur")
                .on_press(move || {
                    spawn(async move {
                        let _ = Panel::unblur(Some(80)).await;
                        sync_current();
                    });
                })
                .child(text("Unblur")),
        )
        .child(
            view()
                .test_id("close")
                .on_press(move || {
                    spawn(async move {
                        let _ = Panel::close().await;
                        sync_current();
                    });
                })
                .child(text("Close")),
        )
        .child(
            view()
                .test_id("refresh-support")
                .on_press(move || {
                    supported.set(Panel::is_supported());
                    blur_supported.set(Panel::is_blur_supported());
                })
                .child(text("Refresh")),
        )
}

#[test]
fn fake_host_drives_full_single_instance_panel_lifecycle() -> Result<(), String> {
    let mut app = start::<LifecycleApp>();
    app.wait_for("text:supported:true")?;
    app.wait_for("text:blur:true")?;
    app.wait_for("text:id:none")?;

    // Open session.
    app.press("id:open")?;
    app.wait_for("text:id:panel-1")?;
    app.wait_for(r#"text:params:{"step":"first"}"#)?;

    // Re-launch keeps the same single-instance id and fires on_params_change.
    app.press("id:relaunch")?;
    app.wait_for("text:id:panel-1")?;
    app.wait_for(r#"text:params:{"step":"second"}"#)?;
    app.wait_for(r#"text:paramsEvent:{"step":"second"}"#)?;

    // Runtime blur radius update.
    app.press("id:set-blur")?;
    let state = app.call_fake(FAKE_NAME, "state", &[])?;
    assert_eq!(state["session"]["blurRadiusDp"].as_f64(), Some(18.0));
    assert_eq!(state["session"]["lastBlurDurationMs"].as_u64(), Some(120));
    assert_eq!(state["session"]["blurEnabled"].as_bool(), Some(true));

    // Unblur clears blur radius and records duration.
    app.press("id:unblur")?;
    let state = app.call_fake(FAKE_NAME, "state", &[])?;
    assert_eq!(state["session"]["blurRadiusDp"].as_f64(), Some(0.0));
    assert_eq!(state["session"]["lastBlurDurationMs"].as_u64(), Some(80));
    assert_eq!(state["session"]["blurEnabled"].as_bool(), Some(false));

    // Live system blur availability transitions fire on_blur_change.
    app.call_fake(FAKE_NAME, "setBlurSupported", &[JsonValue::Bool(false)])?;
    app.wait_for("text:blur:false")?;
    app.wait_for("text:blurEvent:false")?;

    app.call_fake(FAKE_NAME, "setBlurSupported", &[JsonValue::Bool(true)])?;
    app.wait_for("text:blur:true")?;
    app.wait_for("text:blurEvent:true")?;

    // Close clears Panel::current() and increments closeCount.
    app.press("id:close")?;
    app.wait_for("text:id:none")?;
    let state = app.call_fake(FAKE_NAME, "state", &[])?;
    assert_eq!(state["closeCount"].as_u64(), Some(1));
    assert_eq!(state["openCount"].as_u64(), Some(2));
    Ok(())
}

#[test]
fn fake_host_reports_unavailable_when_support_disabled() -> Result<(), String> {
    let mut app = start::<LifecycleApp>();
    app.wait_for("text:supported:true")?;

    app.call_fake(FAKE_NAME, "setSupported", &[JsonValue::Bool(false)])?;
    app.press("id:refresh-support")?;
    app.wait_for("text:supported:false")?;

    app.press("id:open")?;
    app.wait_for("text:error:ERR_FEATURE_UNAVAILABLE_ON_PLATFORM")?;
    Ok(())
}

#[component]
fn HandoffApp() -> impl IntoElement {
    let panel_open = signal(false);
    let primary_handoffs = signal(String::new());
    let secondary_handoffs = signal(String::new());
    let stop_primary = stored(None::<Stop>);
    let stop_secondary = stored(None::<Stop>);

    cleanup(move || {
        stop_primary.replace(None);
        stop_secondary.replace(None);
    });

    view()
        .flex_1()
        .child(text(move || format!("panelOpen:{}", panel_open.get())))
        .child(text(move || format!("primary:{}", primary_handoffs.get())))
        .child(text(move || {
            format!("secondary:{}", secondary_handoffs.get())
        }))
        .child(
            view()
                .test_id("open-panel")
                .on_press(move || {
                    spawn(async move {
                        Panel::open(PanelOptions::default()).await.unwrap();
                        panel_open.set(Panel::current().is_some());
                    });
                })
                .child(text("OpenPanel")),
        )
        .child(
            view()
                .test_id("handoff-close-1")
                .on_press(move || {
                    spawn(async move {
                        Panel::open_main_app(OpenMainAppOptions {
                            params: Some(json_obj([("route", JsonValue::from("inbox"))])),
                            close_panel: true,
                        })
                        .await
                        .unwrap();
                        panel_open.set(Panel::current().is_some());
                    });
                })
                .child(text("HandoffClose1")),
        )
        .child(
            view()
                .test_id("handoff-close-2")
                .on_press(move || {
                    spawn(async move {
                        Panel::open_main_app(OpenMainAppOptions {
                            params: Some(json_obj([("route", JsonValue::from("settings"))])),
                            close_panel: true,
                        })
                        .await
                        .unwrap();
                        panel_open.set(Panel::current().is_some());
                    });
                })
                .child(text("HandoffClose2")),
        )
        .child(
            view()
                .test_id("handoff-keep-open")
                .on_press(move || {
                    spawn(async move {
                        Panel::open_main_app(OpenMainAppOptions {
                            params: Some(json_obj([("route", JsonValue::from("detail"))])),
                            close_panel: false,
                        })
                        .await
                        .unwrap();
                        panel_open.set(Panel::current().is_some());
                    });
                })
                .child(text("HandoffKeepOpen")),
        )
        .child(
            view()
                .test_id("register-primary")
                .on_press(move || {
                    let stop = Panel::on_main_app_handoff(move |params| {
                        primary_handoffs.update(|log| {
                            if !log.is_empty() {
                                log.push('|');
                            }
                            log.push_str(&params.to_string());
                        });
                    });
                    stop_primary.replace(Some(stop));
                })
                .child(text("RegisterPrimary")),
        )
        .child(
            view()
                .test_id("register-secondary")
                .on_press(move || {
                    let stop = Panel::on_main_app_handoff(move |params| {
                        secondary_handoffs.update(|log| {
                            if !log.is_empty() {
                                log.push('|');
                            }
                            log.push_str(&params.to_string());
                        });
                    });
                    stop_secondary.replace(Some(stop));
                })
                .child(text("RegisterSecondary")),
        )
}

#[test]
fn main_app_handoff_queues_cold_start_and_delivers_warm_launches() -> Result<(), String> {
    let mut app = start::<HandoffApp>();
    app.wait_for("text:panelOpen:false")?;
    app.press("id:open-panel")?;
    app.wait_for("text:panelOpen:true")?;

    // Cold start: queue two handoffs before any listener is registered; default closes panel.
    app.press("id:handoff-close-1")?;
    app.wait_for("text:panelOpen:false")?;
    app.press("id:handoff-close-2")?;

    // First listener drains queued payloads in FIFO order.
    app.press("id:register-primary")?;
    app.wait_for(r#"text:primary:{"route":"inbox"}|{"route":"settings"}"#)?;

    // Second listener does not receive duplicates of already-drained payloads.
    app.press("id:register-secondary")?;
    app.wait_for("text:secondary:")?;

    // Warm path with close_panel = false keeps the panel open and delivers immediately.
    app.press("id:open-panel")?;
    app.wait_for("text:panelOpen:true")?;
    app.press("id:handoff-keep-open")?;
    app.wait_for("text:panelOpen:true")?;
    app.wait_for(r#"text:primary:{"route":"inbox"}|{"route":"settings"}|{"route":"detail"}"#)?;
    app.wait_for(r#"text:secondary:{"route":"detail"}"#)?;
    Ok(())
}

#[test]
fn external_launch_encodes_context_matching_panel_current() -> Result<(), String> {
    let mut app = start::<LifecycleApp>();
    app.wait_for("text:supported:true")?;

    let host_params = app.call_fake(
        FAKE_NAME,
        "openExternal",
        &[json_obj([
            ("source", JsonValue::from("processText")),
            (
                "action",
                JsonValue::from("android.intent.action.PROCESS_TEXT"),
            ),
            ("text", JsonValue::from("selected text")),
            ("subject", JsonValue::from("note title")),
            ("params", json_obj([("mode", JsonValue::from("translate"))])),
        ])],
    )?;

    let parsed = Panel::parse_context(&host_params).expect("parse external host params");
    let current = Panel::current().expect("current panel context is set");
    assert_eq!(parsed, current);
    assert_eq!(parsed.source.as_str(), "processText");
    assert_eq!(
        parsed.action.as_deref(),
        Some("android.intent.action.PROCESS_TEXT")
    );
    assert_eq!(parsed.text.as_deref(), Some("selected text"));
    assert_eq!(parsed.subject.as_deref(), Some("note title"));
    assert_eq!(
        parsed.params,
        Some(json_obj([("mode", JsonValue::from("translate"))]))
    );
    Ok(())
}

#[component]
fn BlurWatcher() -> impl IntoElement {
    let hits = use_context::<Signal<u32>>().expect("hits signal provided in context");
    let stop = Panel::on_blur_change(move |_| {
        hits.update(|n| *n += 1);
    });
    let held = stored(Some(stop));
    cleanup(move || {
        held.replace(None);
    });
    text("watcher-mounted")
}

#[component]
fn DisposalApp() -> impl IntoElement {
    let mounted = signal(true);
    let hits = signal(0_u32);
    provide_context(hits);
    let manual_hits = signal(0_u32);
    let manual_stop = stored(Some(Panel::on_blur_change(move |_| {
        manual_hits.update(|n| *n += 1);
    })));
    cleanup(move || {
        manual_stop.replace(None);
    });

    view()
        .flex_1()
        .child(text(move || format!("hits:{}", hits.get())))
        .child(text(move || format!("manualHits:{}", manual_hits.get())))
        .child(when(mounted, blur_watcher))
        .child(
            view()
                .test_id("unmount")
                .on_press(move || mounted.set(false))
                .child(text("Unmount")),
        )
        .child(
            view()
                .test_id("drop-manual")
                .on_press(move || {
                    manual_stop.replace(None);
                })
                .child(text("DropManual")),
        )
}

#[test]
fn stop_disposes_subscription_on_unmount_and_explicit_drop() -> Result<(), String> {
    let mut app = start::<DisposalApp>();
    app.wait_for("watcher-mounted")?;
    app.wait_for("text:hits:0")?;
    app.wait_for("text:manualHits:0")?;

    // Both listeners fire while active.
    app.call_fake(FAKE_NAME, "setBlurSupported", &[JsonValue::Bool(false)])?;
    app.wait_for("text:hits:1")?;
    app.wait_for("text:manualHits:1")?;

    // Explicit Stop drop stops only the manual listener.
    app.press("id:drop-manual")?;
    app.call_fake(FAKE_NAME, "setBlurSupported", &[JsonValue::Bool(true)])?;
    app.wait_for("text:hits:2")?;
    app.wait_for("text:manualHits:1")?;

    // Unmounting the child component auto-disposes its subscription.
    app.press("id:unmount")?;
    app.wait_for_gone("watcher-mounted", std::time::Duration::from_secs(1))?;
    app.call_fake(FAKE_NAME, "setBlurSupported", &[JsonValue::Bool(false)])?;
    app.wait_for("text:hits:2")?;
    app.wait_for("text:manualHits:1")?;
    Ok(())
}

#[test]
fn blur_availability_toggle_preserves_runtime_set_blur_and_unblur_state() -> Result<(), String> {
    let mut app = start::<LifecycleApp>();
    app.wait_for("text:supported:true")?;

    app.press("id:open")?;
    app.wait_for("text:id:panel-1")?;

    // Set runtime blur to 18dp, then toggle system blur off and back on.
    app.press("id:set-blur")?;
    app.call_fake(FAKE_NAME, "setBlurSupported", &[JsonValue::Bool(false)])?;
    let state = app.call_fake(FAKE_NAME, "state", &[])?;
    assert_eq!(state["session"]["blurRadiusDp"].as_f64(), Some(0.0));
    assert_eq!(state["session"]["blurEnabled"].as_bool(), Some(false));

    app.call_fake(FAKE_NAME, "setBlurSupported", &[JsonValue::Bool(true)])?;
    let state = app.call_fake(FAKE_NAME, "state", &[])?;
    assert_eq!(state["session"]["blurRadiusDp"].as_f64(), Some(18.0));
    assert_eq!(state["session"]["blurEnabled"].as_bool(), Some(true));

    // Unblur explicitly, then toggle system blur off and back on: must stay unblurred.
    app.press("id:unblur")?;
    app.call_fake(FAKE_NAME, "setBlurSupported", &[JsonValue::Bool(false)])?;
    app.call_fake(FAKE_NAME, "setBlurSupported", &[JsonValue::Bool(true)])?;
    let state = app.call_fake(FAKE_NAME, "state", &[])?;
    assert_eq!(state["session"]["blurRadiusDp"].as_f64(), Some(0.0));
    assert_eq!(state["session"]["blurEnabled"].as_bool(), Some(false));
    Ok(())
}

#[test]
fn in_app_relaunch_clears_prior_external_intent_metadata() -> Result<(), String> {
    let mut app = start::<LifecycleApp>();
    app.wait_for("text:supported:true")?;

    app.call_fake(
        FAKE_NAME,
        "openExternal",
        &[json_obj([
            ("source", JsonValue::from("processText")),
            (
                "action",
                JsonValue::from("android.intent.action.PROCESS_TEXT"),
            ),
            ("text", JsonValue::from("selected")),
            ("subject", JsonValue::from("title")),
        ])],
    )?;
    assert_eq!(
        Panel::current().and_then(|c| c.action),
        Some("android.intent.action.PROCESS_TEXT".to_owned())
    );

    app.press("id:relaunch")?;
    app.wait_for(r#"text:params:{"step":"second"}"#)?;
    let ctx = Panel::current().expect("session remains open");
    assert_eq!(ctx.source.as_str(), "inApp");
    assert_eq!(ctx.action, None);
    assert_eq!(ctx.text, None);
    assert_eq!(ctx.subject, None);
    Ok(())
}
