use std::sync::{Mutex, MutexGuard};

use nsh_android_panel::{FAKE_NAME, OpenMainAppOptions, Panel, PanelOptions};
use nsh_core::{JsonValue, element::Stop, prelude::*};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

fn test_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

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
fn RelaunchApp() -> impl IntoElement {
    let observed_id = signal(SharedString::from("none"));
    let observed_source = signal(SharedString::from("none"));
    let observed_action = signal(SharedString::from("none"));
    let observed_text = signal(SharedString::from("none"));
    let observed_subject = signal(SharedString::from("none"));
    let observed_params = signal(SharedString::from("none"));
    let event_log = signal(String::new());

    let stop_params = Panel::on_params_change(move |params| {
        event_log.update(|log| {
            if !log.is_empty() {
                log.push('|');
            }
            log.push_str(&params.to_string());
        });
        if let Some(ctx) = Panel::current() {
            observed_id.set(ctx.id.into());
            observed_source.set(ctx.source.as_str().to_owned().into());
            observed_action.set(ctx.action.unwrap_or_else(|| "none".to_owned()).into());
            observed_text.set(ctx.text.unwrap_or_else(|| "none".to_owned()).into());
            observed_subject.set(ctx.subject.unwrap_or_else(|| "none".to_owned()).into());
            observed_params.set(
                ctx.params
                    .map_or_else(|| "none".to_owned(), |p| p.to_string())
                    .into(),
            );
        }
    });
    cleanup(move || drop(stop_params));

    view()
        .flex_1()
        .child(text(move || format!("id:{}", observed_id.get())))
        .child(text(move || format!("source:{}", observed_source.get())))
        .child(text(move || format!("action:{}", observed_action.get())))
        .child(text(move || format!("text:{}", observed_text.get())))
        .child(text(move || format!("subject:{}", observed_subject.get())))
        .child(text(move || format!("params:{}", observed_params.get())))
        .child(text(move || format!("events:{}", event_log.get())))
        .child(
            view()
                .test_id("open-step-1")
                .on_press(move || {
                    spawn(async move {
                        Panel::open(PanelOptions {
                            params: Some(json_obj([("step", JsonValue::from(1))])),
                            ..PanelOptions::default()
                        })
                        .await
                        .unwrap();
                        if let Some(ctx) = Panel::current() {
                            observed_id.set(ctx.id.into());
                            observed_source.set(ctx.source.as_str().to_owned().into());
                            observed_params.set(
                                ctx.params
                                    .map_or_else(|| "none".to_owned(), |p| p.to_string())
                                    .into(),
                            );
                        }
                    });
                })
                .child(text("Open1")),
        )
        .child(
            view()
                .test_id("relaunch-step-2")
                .on_press(move || {
                    spawn(async move {
                        Panel::open(PanelOptions {
                            params: Some(json_obj([("step", JsonValue::from(2))])),
                            ..PanelOptions::default()
                        })
                        .await
                        .unwrap();
                    });
                })
                .child(text("Relaunch2")),
        )
        .child(
            view()
                .test_id("relaunch-empty")
                .on_press(move || {
                    spawn(async move {
                        Panel::open(PanelOptions::default()).await.unwrap();
                    });
                })
                .child(text("RelaunchEmpty")),
        )
}

#[test]
fn relaunch_updates_params_and_external_metadata_without_recreating_session() -> Result<(), String>
{
    let _guard = test_lock();
    let mut app = start::<RelaunchApp>();
    app.wait_for("text:id:none")?;

    app.press("id:open-step-1")?;
    app.wait_for("text:id:panel-1")?;
    app.wait_for("text:source:inApp")?;
    app.wait_for(r#"text:params:{"step":1}"#)?;

    // In-app re-launch reuses panel-1 and updates active listener immediately.
    app.press("id:relaunch-step-2")?;
    app.wait_for(r#"text:events:{"step":2}"#)?;
    app.wait_for("text:id:panel-1")?;
    app.wait_for(r#"text:params:{"step":2}"#)?;

    // Re-launch without params sends null and clears current params.
    app.press("id:relaunch-empty")?;
    app.wait_for(r#"text:events:{"step":2}|null"#)?;
    app.wait_for("text:id:panel-1")?;
    app.wait_for("text:params:none")?;

    // External re-launch updates source and external intent payload on the same session id.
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
            ("subject", JsonValue::from("note")),
            ("params", json_obj([("mode", JsonValue::from("summarize"))])),
        ])],
    )?;
    app.wait_for(r#"text:events:{"step":2}|null|{"mode":"summarize"}"#)?;
    app.wait_for("text:id:panel-1")?;
    app.wait_for("text:source:processText")?;
    app.wait_for("text:action:android.intent.action.PROCESS_TEXT")?;
    app.wait_for("text:text:selected")?;
    app.wait_for("text:subject:note")?;

    // Subsequent in-app re-launch clears prior external metadata.
    app.press("id:relaunch-step-2")?;
    app.wait_for(r#"text:events:{"step":2}|null|{"mode":"summarize"}|{"step":2}"#)?;
    app.wait_for("text:id:panel-1")?;
    app.wait_for("text:source:inApp")?;
    app.wait_for("text:action:none")?;
    app.wait_for("text:text:none")?;
    app.wait_for("text:subject:none")?;
    Ok(())
}

#[component]
fn HandoffFlowApp() -> impl IntoElement {
    let panel_open = signal(false);
    let primary = signal(String::new());
    let secondary = signal(String::new());
    let stop_primary = stored(None::<Stop>);
    let stop_secondary = stored(None::<Stop>);

    cleanup(move || {
        stop_primary.replace(None);
        stop_secondary.replace(None);
    });

    view()
        .flex_1()
        .child(text(move || format!("panelOpen:{}", panel_open.get())))
        .child(text(move || format!("primary:{}", primary.get())))
        .child(text(move || format!("secondary:{}", secondary.get())))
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
                .test_id("open-main-no-params")
                .on_press(move || {
                    spawn(async move {
                        Panel::open_main_app(OpenMainAppOptions::default())
                            .await
                            .unwrap();
                        panel_open.set(Panel::current().is_some());
                    });
                })
                .child(text("NoParams")),
        )
        .child(
            view()
                .test_id("handoff-cold-1")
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
                .child(text("Cold1")),
        )
        .child(
            view()
                .test_id("handoff-cold-2")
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
                .child(text("Cold2")),
        )
        .child(
            view()
                .test_id("handoff-warm-keep")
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
                .child(text("WarmKeep")),
        )
        .child(
            view()
                .test_id("handoff-warm-close")
                .on_press(move || {
                    spawn(async move {
                        Panel::open_main_app(OpenMainAppOptions {
                            params: Some(json_obj([("route", JsonValue::from("summary"))])),
                            close_panel: true,
                        })
                        .await
                        .unwrap();
                        panel_open.set(Panel::current().is_some());
                    });
                })
                .child(text("WarmClose")),
        )
        .child(
            view()
                .test_id("register-primary")
                .on_press(move || {
                    let stop = Panel::on_main_app_handoff(move |params| {
                        primary.update(|log| {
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
                        secondary.update(|log| {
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
fn open_main_app_handles_cold_start_warm_dispatch_close_panel_and_no_params() -> Result<(), String>
{
    let _guard = test_lock();
    let mut app = start::<HandoffFlowApp>();
    app.wait_for("text:panelOpen:false")?;

    // Default openMainApp (params: None, closePanel: true) closes panel and records launch.
    app.press("id:open-panel")?;
    app.wait_for("text:panelOpen:true")?;
    app.press("id:open-main-no-params")?;
    app.wait_for("text:panelOpen:false")?;

    let state = app.call_fake(FAKE_NAME, "state", &[])?;
    assert_eq!(state["mainAppLaunches"].as_array().map(Vec::len), Some(1));
    assert_eq!(state["mainAppLaunches"][0]["params"], JsonValue::Null);
    assert_eq!(
        state["mainAppLaunches"][0]["closedPanel"],
        JsonValue::Bool(true)
    );

    // Cold-start queueing: two handoffs buffer before any listener registers.
    app.press("id:handoff-cold-1")?;
    app.press("id:handoff-cold-2")?;

    // First subscriber drains queued payloads in FIFO order; no spurious event from no-params launch.
    app.press("id:register-primary")?;
    app.wait_for(r#"text:primary:{"route":"inbox"}|{"route":"settings"}"#)?;

    // Second subscriber receives zero duplicates.
    app.press("id:register-secondary")?;
    app.wait_for("text:secondary:")?;

    // Warm handoff with closePanel: false keeps session open and dispatches to both listeners.
    app.press("id:open-panel")?;
    app.wait_for("text:panelOpen:true")?;
    app.press("id:handoff-warm-keep")?;
    app.wait_for("text:panelOpen:true")?;
    app.wait_for(r#"text:primary:{"route":"inbox"}|{"route":"settings"}|{"route":"detail"}"#)?;
    app.wait_for(r#"text:secondary:{"route":"detail"}"#)?;

    // Warm handoff with closePanel: true closes session and dispatches to both listeners.
    app.press("id:handoff-warm-close")?;
    app.wait_for("text:panelOpen:false")?;
    app.wait_for(
        r#"text:primary:{"route":"inbox"}|{"route":"settings"}|{"route":"detail"}|{"route":"summary"}"#,
    )?;
    app.wait_for(r#"text:secondary:{"route":"detail"}|{"route":"summary"}"#)?;
    Ok(())
}

#[derive(Clone)]
struct CleanupSignals {
    child_params: Signal<String>,
    child_handoffs: Signal<String>,
}

#[component]
fn ScopedSubscriber() -> impl IntoElement {
    let signals = use_context::<CleanupSignals>().expect("cleanup signals provided");
    let stop_params = Panel::on_params_change(move |params| {
        signals.child_params.update(|log| {
            if !log.is_empty() {
                log.push('|');
            }
            log.push_str(&params.to_string());
        });
    });
    let stop_handoff = Panel::on_main_app_handoff(move |params| {
        signals.child_handoffs.update(|log| {
            if !log.is_empty() {
                log.push('|');
            }
            log.push_str(&params.to_string());
        });
    });
    let held = stored(Some((stop_params, stop_handoff)));
    cleanup(move || {
        held.replace(None);
    });
    text("scoped-mounted")
}

#[component]
fn CleanupApp() -> impl IntoElement {
    let mounted = signal(true);
    let child_params = signal(String::new());
    let child_handoffs = signal(String::new());
    let manual_params = signal(String::new());
    let manual_handoffs = signal(String::new());

    provide_context(CleanupSignals {
        child_params,
        child_handoffs,
    });

    let manual_stop_params = stored(Some(Panel::on_params_change(move |params| {
        manual_params.update(|log| {
            if !log.is_empty() {
                log.push('|');
            }
            log.push_str(&params.to_string());
        });
    })));
    let manual_stop_handoff = stored(Some(Panel::on_main_app_handoff(move |params| {
        manual_handoffs.update(|log| {
            if !log.is_empty() {
                log.push('|');
            }
            log.push_str(&params.to_string());
        });
    })));
    cleanup(move || {
        manual_stop_params.replace(None);
        manual_stop_handoff.replace(None);
    });

    view()
        .flex_1()
        .child(text(move || format!("childParams:{}", child_params.get())))
        .child(text(move || {
            format!("childHandoffs:{}", child_handoffs.get())
        }))
        .child(text(move || {
            format!("manualParams:{}", manual_params.get())
        }))
        .child(text(move || {
            format!("manualHandoffs:{}", manual_handoffs.get())
        }))
        .child(when(mounted, scoped_subscriber))
        .child(
            view()
                .test_id("drop-manual")
                .on_press(move || {
                    manual_stop_params.replace(None);
                    manual_stop_handoff.replace(None);
                })
                .child(text("DropManual")),
        )
        .child(
            view()
                .test_id("unmount")
                .on_press(move || mounted.set(false))
                .child(text("Unmount")),
        )
        .child(
            view()
                .test_id("remount")
                .on_press(move || mounted.set(true))
                .child(text("Remount")),
        )
        .child(
            view()
                .test_id("handoff-a")
                .on_press(move || {
                    spawn(async move {
                        Panel::open_main_app(OpenMainAppOptions {
                            params: Some(json_obj([("h", JsonValue::from("a"))])),
                            close_panel: false,
                        })
                        .await
                        .unwrap();
                    });
                })
                .child(text("HandoffA")),
        )
        .child(
            view()
                .test_id("handoff-b")
                .on_press(move || {
                    spawn(async move {
                        Panel::open_main_app(OpenMainAppOptions {
                            params: Some(json_obj([("h", JsonValue::from("b"))])),
                            close_panel: false,
                        })
                        .await
                        .unwrap();
                    });
                })
                .child(text("HandoffB")),
        )
        .child(
            view()
                .test_id("handoff-c")
                .on_press(move || {
                    spawn(async move {
                        Panel::open_main_app(OpenMainAppOptions {
                            params: Some(json_obj([("h", JsonValue::from("c"))])),
                            close_panel: false,
                        })
                        .await
                        .unwrap();
                    });
                })
                .child(text("HandoffC")),
        )
}

#[test]
fn stop_handles_clean_up_params_change_and_handoff_across_unmount_and_remount() -> Result<(), String>
{
    let _guard = test_lock();
    let mut app = start::<CleanupApp>();
    app.wait_for("scoped-mounted")?;

    // Both manual and scoped listeners receive initial events.
    app.call_fake(
        FAKE_NAME,
        "emitParams",
        &[json_obj([("p", JsonValue::from(1))])],
    )?;
    app.press("id:handoff-a")?;
    app.wait_for(r#"text:childParams:{"p":1}"#)?;
    app.wait_for(r#"text:manualParams:{"p":1}"#)?;
    app.wait_for(r#"text:childHandoffs:{"h":"a"}"#)?;
    app.wait_for(r#"text:manualHandoffs:{"h":"a"}"#)?;

    // Dropping manual Stop handles stops only manual listeners.
    app.press("id:drop-manual")?;
    app.call_fake(
        FAKE_NAME,
        "emitParams",
        &[json_obj([("p", JsonValue::from(2))])],
    )?;
    app.press("id:handoff-b")?;
    app.wait_for(r#"text:childParams:{"p":1}|{"p":2}"#)?;
    app.wait_for(r#"text:childHandoffs:{"h":"a"}|{"h":"b"}"#)?;
    app.wait_for(r#"text:manualParams:{"p":1}"#)?;
    app.wait_for(r#"text:manualHandoffs:{"h":"a"}"#)?;

    // Unmounting child disposes its Stop handles; handoff now buffers for next subscriber.
    app.press("id:unmount")?;
    app.wait_for_gone("scoped-mounted", std::time::Duration::from_secs(1))?;
    app.call_fake(
        FAKE_NAME,
        "emitParams",
        &[json_obj([("p", JsonValue::from(3))])],
    )?;
    app.press("id:handoff-c")?;

    // Remounting registers fresh listeners: params change from while unmounted is NOT replayed,
    // while buffered handoff {"h":"c"} IS drained once.
    app.press("id:remount")?;
    app.wait_for("scoped-mounted")?;
    app.wait_for(r#"text:childHandoffs:{"h":"a"}|{"h":"b"}|{"h":"c"}"#)?;
    app.wait_for(r#"text:childParams:{"p":1}|{"p":2}"#)?;
    app.wait_for(r#"text:manualParams:{"p":1}"#)?;
    app.wait_for(r#"text:manualHandoffs:{"h":"a"}"#)?;

    // New params change fires on the remounted listener.
    app.call_fake(
        FAKE_NAME,
        "emitParams",
        &[json_obj([("p", JsonValue::from(4))])],
    )?;
    app.wait_for(r#"text:childParams:{"p":1}|{"p":2}|{"p":4}"#)?;
    Ok(())
}
