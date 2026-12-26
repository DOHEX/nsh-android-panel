//! TypeScript/JavaScript module bindings (`#[module(name = "Panel")]`) for `nsh-android-panel`.

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use nsh_core::{
    JsonValue,
    element::{CallCx, Callback, JsError, Local, Stop, System, spawn},
    prelude::*,
};

use crate::{
    Panel,
    host::{self, EventKind, EventQueue, PanelEvent},
    types::{OpenMainAppOptions, PanelContext, PanelOptions},
};

/// Transparent overlay **Panel Host** controls and **Panel Context** parsing.
#[module]
pub(crate) struct PanelModule;

#[module(name = "Panel")]
impl PanelModule {
    /// Returns whether presenting a **Panel** is supported on the current platform.
    pub(crate) fn is_supported() -> bool {
        Panel::is_supported()
    }

    /// Returns whether **Cross-Window Blur** is currently supported and enabled on the device.
    pub(crate) fn is_blur_supported() -> bool {
        Panel::is_blur_supported()
    }

    /// Parses a **Panel Context** from `host.params` under the reserved `nshPanel` key, returning `null` when absent or malformed.
    pub(crate) fn parse_context(host_params: Option<JsonValue>) -> Option<PanelContext> {
        let value = host_params?;
        Panel::parse_context(&value)
    }

    /// Opens a **Panel Session**, or re-launches and updates the active one. Rejects with `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` when unsupported.
    pub(crate) async fn open(options: Option<PanelOptions>) -> Result<(), JsError> {
        Panel::open(options.unwrap_or_default())
            .await
            .map_err(|error| error.to_js())
    }

    /// Closes the active **Panel Session** (no-op when unsupported or already closed).
    pub(crate) async fn close() -> Result<(), JsError> {
        Panel::close().await.map_err(|error| error.to_js())
    }

    /// Animates **Cross-Window Blur** behind the active **Panel** to `radiusDp` pixels.
    pub(crate) async fn set_blur(radius_dp: f32, duration_ms: Option<u32>) -> Result<(), JsError> {
        Panel::set_blur(radius_dp, duration_ms)
            .await
            .map_err(|error| error.to_js())
    }

    /// Clears **Cross-Window Blur** behind the active **Panel**.
    pub(crate) async fn unblur(duration_ms: Option<u32>) -> Result<(), JsError> {
        Panel::unblur(duration_ms)
            .await
            .map_err(|error| error.to_js())
    }

    /// Launches the primary application Activity and optionally delivers a **Main App Handoff** payload.
    pub(crate) async fn open_main_app(options: Option<OpenMainAppOptions>) -> Result<(), JsError> {
        Panel::open_main_app(options.unwrap_or_default())
            .await
            .map_err(|error| error.to_js())
    }

    /// Subscribes to updated caller `params` when an active **Panel Session** is re-launched.
    pub(crate) fn on_params_change(
        #[args(params)] listener: Callback<JsonValue>,
        sys: System,
        cx: CallCx<'_>,
    ) -> Stop {
        subscribe_js(
            EventKind::ParamsChange,
            JsListener::Params(listener),
            &sys,
            &cx,
        )
    }

    /// Subscribes to live **Cross-Window Blur** availability changes.
    pub(crate) fn on_blur_change(
        #[args(enabled)] listener: Callback<bool>,
        sys: System,
        cx: CallCx<'_>,
    ) -> Stop {
        subscribe_js(EventKind::BlurChange, JsListener::Blur(listener), &sys, &cx)
    }

    /// Subscribes to **Main App Handoff** payloads, draining queued cold-start payloads in order.
    pub(crate) fn on_main_app_handoff(
        #[args(params)] listener: Callback<JsonValue>,
        sys: System,
        cx: CallCx<'_>,
    ) -> Stop {
        subscribe_js(
            EventKind::MainAppHandoff,
            JsListener::Handoff(listener),
            &sys,
            &cx,
        )
    }
}

#[derive(Clone)]
enum JsListener {
    Params(Callback<JsonValue>),
    Blur(Callback<bool>),
    Handoff(Callback<JsonValue>),
}

impl JsListener {
    fn post(&self, event: &PanelEvent) {
        match (self, event) {
            (Self::Params(cb), PanelEvent::ParamsChange(params)) => cb.post(params.clone()),
            (Self::Blur(cb), PanelEvent::BlurChange(enabled)) => cb.post(*enabled),
            (Self::Handoff(cb), PanelEvent::MainAppHandoff(params)) => cb.post(params.clone()),
            _ => {}
        }
    }
}

type ListenerEntry = (u64, JsListener);

/// Per-VM subscription registry ensuring clean disposal on unmount, hot reload, or VM shutdown.
#[derive(Default)]
struct JsListeners {
    next_id: Cell<u64>,
    params: RefCell<Vec<ListenerEntry>>,
    blur: RefCell<Vec<ListenerEntry>>,
    handoff: RefCell<Vec<ListenerEntry>>,
    params_sub: Cell<Option<u64>>,
    blur_sub: Cell<Option<u64>>,
    handoff_sub: Cell<Option<u64>>,
    queue: RefCell<Option<EventQueue>>,
    started: Cell<bool>,
}

impl JsListeners {
    fn list(&self, kind: EventKind) -> &RefCell<Vec<ListenerEntry>> {
        match kind {
            EventKind::ParamsChange => &self.params,
            EventKind::BlurChange => &self.blur,
            EventKind::MainAppHandoff => &self.handoff,
        }
    }

    fn sub_slot(&self, kind: EventKind) -> &Cell<Option<u64>> {
        match kind {
            EventKind::ParamsChange => &self.params_sub,
            EventKind::BlurChange => &self.blur_sub,
            EventKind::MainAppHandoff => &self.handoff_sub,
        }
    }

    fn ensure_queue(&self, cx: &CallCx<'_>, weak: Weak<Self>) -> EventQueue {
        if let Some(queue) = self.queue.borrow().clone() {
            return queue;
        }
        let queue = EventQueue::new();
        *self.queue.borrow_mut() = Some(queue.clone());
        if !self.started.replace(true) {
            // Spawn the loop inside the engine executor so `started_task` completes immediately
            // and does not keep `Headless::done()` waiting forever.
            cx.start(async move {
                drop(spawn(deliver(weak)));
            });
        }
        queue
    }

    fn add(&self, kind: EventKind, listener: JsListener, cx: &CallCx<'_>, weak: Weak<Self>) -> u64 {
        let id = self.next_id.get().wrapping_add(1).max(1);
        self.next_id.set(id);
        let first = self.list(kind).borrow().is_empty();
        self.list(kind).borrow_mut().push((id, listener));
        if first && self.sub_slot(kind).get().is_none() {
            let queue = self.ensure_queue(cx, weak);
            let sub_id = host::subscribe_queue(kind, queue);
            self.sub_slot(kind).set(Some(sub_id));
        }
        id
    }

    fn remove(&self, kind: EventKind, id: u64) {
        let mut list = self.list(kind).borrow_mut();
        list.retain(|(entry_id, _)| *entry_id != id);
        if list.is_empty()
            && let Some(sub_id) = self.sub_slot(kind).take()
        {
            host::unsubscribe(sub_id);
        }
    }
}

impl Local for JsListeners {
    fn close(&self) {
        for kind in [
            EventKind::ParamsChange,
            EventKind::BlurChange,
            EventKind::MainAppHandoff,
        ] {
            self.list(kind).borrow_mut().clear();
            if let Some(sub_id) = self.sub_slot(kind).take() {
                host::unsubscribe(sub_id);
            }
        }
        if let Some(queue) = self.queue.borrow_mut().take() {
            queue.close();
        }
    }
}

async fn deliver(listeners: Weak<JsListeners>) {
    let Some(queue) = listeners.upgrade().and_then(|vm| vm.queue.borrow().clone()) else {
        return;
    };
    while let Some(event) = queue.next().await {
        let Some(vm) = listeners.upgrade() else {
            return;
        };
        let kind = match &event {
            PanelEvent::ParamsChange(_) => EventKind::ParamsChange,
            PanelEvent::BlurChange(_) => EventKind::BlurChange,
            PanelEvent::MainAppHandoff(_) => EventKind::MainAppHandoff,
        };
        let entries = vm.list(kind).borrow().clone();
        for (_, listener) in entries {
            listener.post(&event);
        }
    }
}

fn subscribe_js(kind: EventKind, listener: JsListener, sys: &System, cx: &CallCx<'_>) -> Stop {
    if !Panel::is_supported() {
        return Stop::new(|| {});
    }
    let listeners = sys.locals.get::<JsListeners>();
    let weak = Rc::downgrade(&listeners);
    let id = listeners.add(kind, listener, cx, weak.clone());
    Stop::new(move || {
        if let Some(vm) = weak.upgrade() {
            vm.remove(kind, id);
        }
    })
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        future::Future,
        pin::pin,
        rc::Rc,
        task::{Context, Poll, Waker},
    };

    use nsh_core::element::{CallbackHandle, ClassInstance, JsHost, JsKind, JsRaw, PropError, Ret};

    use super::*;

    fn block_on_ready<F: Future>(future: F) -> F::Output {
        let mut cx = Context::from_waker(Waker::noop());
        match pin!(future).poll(&mut cx) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("expected future to resolve immediately"),
        }
    }

    type CleanupSlots = Rc<RefCell<Vec<Option<Box<dyn FnOnce()>>>>>;

    #[derive(Default)]
    struct TestStopHost {
        functions: RefCell<Vec<Box<dyn Fn()>>>,
        cleanups: CleanupSlots,
    }

    impl TestStopHost {
        fn call_fn(&self, raw: JsRaw) {
            (self.functions.borrow()[raw.0[0] as usize])();
        }

        fn run_cleanups(&self) {
            let pending = std::mem::take(&mut *self.cleanups.borrow_mut());
            for entry in pending.into_iter().flatten() {
                entry();
            }
        }
    }

    impl JsHost for TestStopHost {
        fn kind(&self, _v: JsRaw) -> JsKind {
            JsKind::Undefined
        }
        fn bool(&self, _v: JsRaw) -> Option<bool> {
            None
        }
        fn number(&self, _v: JsRaw) -> Option<f64> {
            None
        }
        fn string(&self, _v: JsRaw) -> Option<String> {
            None
        }
        fn bytes(&self, _v: JsRaw) -> Option<Vec<u8>> {
            None
        }
        fn len(&self, _v: JsRaw) -> Result<Option<usize>, PropError> {
            Ok(None)
        }
        fn index(&self, _v: JsRaw, _i: usize) -> Result<JsRaw, PropError> {
            Ok(self.undefined())
        }
        fn field(&self, _v: JsRaw, _key: &str) -> Result<JsRaw, PropError> {
            Ok(self.undefined())
        }
        fn keys(&self, _v: JsRaw) -> Result<Vec<String>, PropError> {
            Ok(Vec::new())
        }
        fn date(&self, _v: JsRaw) -> Option<f64> {
            None
        }
        fn to_json(&self, _v: JsRaw) -> Result<JsonValue, PropError> {
            Ok(JsonValue::Null)
        }
        fn describe(&self, _v: JsRaw) -> String {
            "undefined".to_owned()
        }
        fn style(&self, _v: JsRaw) -> Result<nsh_core::StylePatch, PropError> {
            Ok(nsh_core::StylePatch::default())
        }
        fn node(&self, _v: JsRaw) -> Option<nsh_core::NodeId> {
            None
        }
        fn node_value(&self, _id: nsh_core::NodeId) -> JsRaw {
            self.null()
        }
        fn instance(&self, _v: JsRaw) -> Option<Rc<dyn ClassInstance>> {
            None
        }
        fn callback(&self, _v: JsRaw) -> Option<Rc<dyn CallbackHandle>> {
            None
        }
        fn free(&self, _v: JsRaw) {}
        fn undefined(&self) -> JsRaw {
            JsRaw([0, 0])
        }
        fn null(&self) -> JsRaw {
            JsRaw([0, 0])
        }
        fn new_bool(&self, _b: bool) -> JsRaw {
            JsRaw([0, 0])
        }
        fn new_number(&self, _n: f64) -> JsRaw {
            JsRaw([0, 0])
        }
        fn new_string(&self, _s: &str) -> Result<JsRaw, PropError> {
            Ok(JsRaw([0, 0]))
        }
        fn new_bytes(&self, _bytes: &[u8]) -> Result<JsRaw, PropError> {
            Ok(JsRaw([0, 0]))
        }
        fn new_date(&self, _millis: f64) -> Result<JsRaw, PropError> {
            Ok(JsRaw([0, 0]))
        }
        fn new_array(&self, _items: Vec<JsRaw>) -> Result<JsRaw, PropError> {
            Ok(JsRaw([0, 0]))
        }
        fn new_object(&self) -> Result<JsRaw, PropError> {
            Ok(JsRaw([0, 0]))
        }
        fn set_field(&self, _obj: JsRaw, _key: &str, _value: JsRaw) -> Result<(), PropError> {
            Ok(())
        }
        fn json(&self, _v: &JsonValue) -> Result<JsRaw, PropError> {
            Ok(JsRaw([0, 0]))
        }
        fn new_function(&self, f: Box<dyn Fn()>) -> Result<JsRaw, PropError> {
            let mut functions = self.functions.borrow_mut();
            let id = functions.len() as u64;
            functions.push(f);
            Ok(JsRaw([id, 0]))
        }
        fn wrap(&self, _instance: Rc<dyn ClassInstance>) -> Result<JsRaw, PropError> {
            Ok(JsRaw([0, 0]))
        }
        fn arg(&self, _i: usize) -> JsRaw {
            JsRaw([0, 0])
        }
        fn this(&self) -> JsRaw {
            JsRaw([0, 0])
        }
        fn construct(&self, _instance: Rc<dyn ClassInstance>) -> Result<JsRaw, PropError> {
            Ok(JsRaw([0, 0]))
        }
        fn on_cleanup(&self, f: Box<dyn FnOnce()>) -> Box<dyn FnOnce()> {
            let idx = {
                let mut cleanups = self.cleanups.borrow_mut();
                let idx = cleanups.len();
                cleanups.push(Some(f));
                idx
            };
            let cleanups = self.cleanups.clone();
            Box::new(move || {
                if let Some(slot) = cleanups.borrow_mut().get_mut(idx) {
                    slot.take();
                }
            })
        }
    }

    #[test]
    fn panel_module_open_rejects_with_unavailable_code_without_host() {
        let error =
            block_on_ready(PanelModule::open(None)).expect_err("open without a host must reject");
        assert_eq!(error.code(), Some("ERR_FEATURE_UNAVAILABLE_ON_PLATFORM"));
    }

    #[test]
    fn stop_auto_disposes_on_owner_cleanup_and_explicit_call_is_idempotent() {
        let host = TestStopHost::default();
        let disposed = Rc::new(Cell::new(0_u32));

        let disposed_a = disposed.clone();
        let _stop_a = Stop::new(move || disposed_a.set(disposed_a.get() + 1))
            .into_js(&host)
            .expect("convert Stop to JS function");
        assert_eq!(disposed.get(), 0);
        host.run_cleanups();
        assert_eq!(disposed.get(), 1);

        let disposed_b = Rc::new(Cell::new(0_u32));
        let disposed_b_clone = disposed_b.clone();
        let stop_b = Stop::new(move || disposed_b_clone.set(disposed_b_clone.get() + 1))
            .into_js(&host)
            .expect("convert Stop to JS function");
        host.call_fn(stop_b.into_raw());
        host.run_cleanups();
        assert_eq!(disposed_b.get(), 1);
    }
}
