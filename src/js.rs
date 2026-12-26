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

#[derive(Default)]
struct ListenerChannel {
    entries: RefCell<Vec<ListenerEntry>>,
    sub_id: Cell<Option<u64>>,
}

/// Per-VM subscription registry ensuring clean disposal on unmount, hot reload, or VM shutdown.
#[derive(Default)]
struct JsListeners {
    next_id: Cell<u64>,
    channels: [ListenerChannel; 3],
    queue: RefCell<Option<EventQueue>>,
    started: Cell<bool>,
}

impl JsListeners {
    fn channel(&self, kind: EventKind) -> &ListenerChannel {
        &self.channels[kind as usize]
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
        let channel = self.channel(kind);
        let first = channel.entries.borrow().is_empty();
        channel.entries.borrow_mut().push((id, listener));
        if first && channel.sub_id.get().is_none() {
            let queue = self.ensure_queue(cx, weak);
            let sub_id = host::subscribe_queue(kind, queue);
            channel.sub_id.set(Some(sub_id));
        }
        id
    }

    fn remove(&self, kind: EventKind, id: u64) {
        let channel = self.channel(kind);
        let mut list = channel.entries.borrow_mut();
        list.retain(|(entry_id, _)| *entry_id != id);
        if list.is_empty()
            && let Some(sub_id) = channel.sub_id.take()
        {
            host::unsubscribe(sub_id);
        }
    }
}

impl Local for JsListeners {
    fn close(&self) {
        for kind in EventKind::ALL {
            let channel = self.channel(kind);
            channel.entries.borrow_mut().clear();
            if let Some(sub_id) = channel.sub_id.take() {
                host::unsubscribe(sub_id);
            }
        }
        if let Some(queue) = self.queue.borrow_mut().take() {
            let remaining = queue.close();
            host::requeue_handoffs(remaining);
        }
    }
}

async fn deliver(listeners: Weak<JsListeners>) {
    let Some(queue) = listeners.upgrade().and_then(|vm| vm.queue.borrow().clone()) else {
        return;
    };
    while let Some(event) = queue.next().await {
        let Some(vm) = listeners.upgrade() else {
            host::requeue_handoffs([event]);
            return;
        };
        let entries = vm.channel(event.kind()).entries.borrow().clone();
        if entries.is_empty() {
            host::requeue_handoffs([event]);
            continue;
        }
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

    use nsh_core::element::{
        Arg, CallbackHandle, ClassInstance, JsCall, JsHost, JsIn, JsKind, JsRaw, PropError, Ret,
        TaskStart,
    };

    use super::*;
    use crate::FakePanelHost;

    fn block_on_ready<F: Future>(future: F) -> F::Output {
        let mut cx = Context::from_waker(Waker::noop());
        match pin!(future).poll(&mut cx) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("expected future to resolve immediately"),
        }
    }

    type CleanupSlots = Rc<RefCell<Vec<Option<Box<dyn FnOnce()>>>>>;

    #[derive(Default)]
    struct TestJsHost {
        functions: RefCell<Vec<Box<dyn Fn()>>>,
        cleanups: CleanupSlots,
        tasks: RefCell<Vec<TaskStart>>,
        posted: Rc<Cell<u32>>,
    }

    impl TestJsHost {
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

    impl JsHost for TestJsHost {
        fn kind(&self, _v: JsRaw) -> JsKind {
            JsKind::Function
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
            Some(Rc::new(RecordingHandle {
                posted: self.posted.clone(),
            }))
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
        fn start_task(&self, task: TaskStart) {
            self.tasks.borrow_mut().push(task);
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

    struct RecordingHandle {
        posted: Rc<Cell<u32>>,
    }

    impl CallbackHandle for RecordingHandle {
        fn call_now(&self, _call: JsCall) {
            panic!("not used");
        }
        fn post(&self, _call: JsCall) {
            self.posted.set(self.posted.get() + 1);
        }
    }

    #[test]
    fn panel_module_open_rejects_with_unavailable_code_without_host() {
        let _guard = host::test_lock();
        host::set_host(None);
        let error =
            block_on_ready(PanelModule::open(None)).expect_err("open without a host must reject");
        assert_eq!(error.code(), Some("ERR_FEATURE_UNAVAILABLE_ON_PLATFORM"));
    }

    #[test]
    fn stop_auto_disposes_on_owner_cleanup_and_explicit_call_is_idempotent() {
        let host = TestJsHost::default();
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

    #[test]
    fn js_listeners_requeue_undelivered_handoffs_on_vm_close_and_dispose_on_cleanup() {
        let _guard = host::test_lock();
        let fake = FakePanelHost::new();
        fake.install_as_host();
        fake.reset();

        // Queue a cold-start handoff before any VM subscribes.
        host::dispatch_main_app_handoff(JsonValue::from_iter([("route", JsonValue::from("home"))]));

        let js_host = TestJsHost::default();
        let sys_a = System::default();
        let cx = CallCx::new(&js_host);
        let cb_a =
            Callback::<JsonValue>::from_js(JsIn::new(&js_host, JsRaw([0, 0]))).expect("callback");
        let _stop_js = PanelModule::on_main_app_handoff(cb_a, sys_a.clone(), cx)
            .into_js(&js_host)
            .expect("convert Stop to JS");
        let vm_a = sys_a.locals.get::<JsListeners>();

        // Owner cleanup removes listener before deliver loop runs; closing VM requeues handoff.
        js_host.run_cleanups();
        assert!(
            vm_a.channel(EventKind::MainAppHandoff)
                .entries
                .borrow()
                .is_empty()
        );
        sys_a.locals.close_all();

        // A new VM subscribing after hot reload still receives the queued handoff.
        let sys_b = System::default();
        let cb_b =
            Callback::<JsonValue>::from_js(JsIn::new(&js_host, JsRaw([0, 0]))).expect("callback");
        let _stop_b = PanelModule::on_main_app_handoff(cb_b, sys_b.clone(), cx);
        let vm_b = sys_b.locals.get::<JsListeners>();
        let queued = vm_b.queue.borrow().clone().expect("queue created").close();
        assert_eq!(
            queued,
            vec![PanelEvent::MainAppHandoff(JsonValue::from_iter([(
                "route",
                JsonValue::from("home"),
            )]))]
        );
        sys_b.locals.close_all();
        fake.reset();
        host::set_host(None);
    }

    #[test]
    fn js_on_params_change_disposes_on_stop_and_vm_close_without_leaks() {
        let _guard = host::test_lock();
        let fake = FakePanelHost::new();
        fake.install_as_host();
        fake.reset();

        let js_host = TestJsHost::default();
        let cx = CallCx::new(&js_host);

        // Explicit Stop unregisters the listener and its channel subscription.
        let sys_a = System::default();
        let cb_a =
            Callback::<JsonValue>::from_js(JsIn::new(&js_host, JsRaw([0, 0]))).expect("callback");
        let stop_a = PanelModule::on_params_change(cb_a, sys_a.clone(), cx)
            .into_js(&js_host)
            .expect("convert Stop to JS");
        let vm_a = sys_a.locals.get::<JsListeners>();
        assert_eq!(
            vm_a.channel(EventKind::ParamsChange).entries.borrow().len(),
            1
        );
        assert!(vm_a.channel(EventKind::ParamsChange).sub_id.get().is_some());

        js_host.call_fn(stop_a.into_raw());
        assert!(
            vm_a.channel(EventKind::ParamsChange)
                .entries
                .borrow()
                .is_empty()
        );
        assert!(vm_a.channel(EventKind::ParamsChange).sub_id.get().is_none());

        let queue_a = vm_a.queue.borrow().clone().expect("queue created");
        host::dispatch_params_change(JsonValue::from_iter([("step", JsonValue::from(1))]));
        assert!(queue_a.close().is_empty());
        sys_a.locals.close_all();

        // Closing a VM (e.g. TSX hot reload) clears listeners cleanly; fresh VM gets new events.
        let sys_b = System::default();
        let cb_b =
            Callback::<JsonValue>::from_js(JsIn::new(&js_host, JsRaw([0, 0]))).expect("callback");
        let _stop_b = PanelModule::on_params_change(cb_b, sys_b.clone(), cx);
        let vm_b = sys_b.locals.get::<JsListeners>();
        let queue_b = vm_b.queue.borrow().clone().expect("queue b");
        sys_b.locals.close_all();
        assert!(
            vm_b.channel(EventKind::ParamsChange)
                .entries
                .borrow()
                .is_empty()
        );
        assert!(vm_b.channel(EventKind::ParamsChange).sub_id.get().is_none());
        host::dispatch_params_change(JsonValue::from_iter([("step", JsonValue::from(2))]));
        assert!(queue_b.close().is_empty());

        let sys_c = System::default();
        let cb_c =
            Callback::<JsonValue>::from_js(JsIn::new(&js_host, JsRaw([0, 0]))).expect("callback");
        let _stop_c = PanelModule::on_params_change(cb_c, sys_c.clone(), cx);
        let vm_c = sys_c.locals.get::<JsListeners>();
        let expected = JsonValue::from_iter([("step", JsonValue::from(3))]);
        host::dispatch_params_change(expected.clone());
        let received = vm_c.queue.borrow().clone().expect("queue c").close();
        assert_eq!(received, vec![PanelEvent::ParamsChange(expected)]);
        sys_c.locals.close_all();

        // Disposing the last handoff listener causes subsequent payloads to buffer again.
        let sys_d = System::default();
        let cb_d =
            Callback::<JsonValue>::from_js(JsIn::new(&js_host, JsRaw([0, 0]))).expect("callback");
        let stop_d = PanelModule::on_main_app_handoff(cb_d, sys_d.clone(), cx)
            .into_js(&js_host)
            .expect("convert handoff Stop");
        js_host.call_fn(stop_d.into_raw());
        let deferred = JsonValue::from_iter([("route", JsonValue::from("queued-after-stop"))]);
        host::dispatch_main_app_handoff(deferred.clone());
        let queue_d = sys_d
            .locals
            .get::<JsListeners>()
            .queue
            .borrow()
            .clone()
            .expect("queue d");
        assert!(queue_d.close().is_empty());
        sys_d.locals.close_all();

        let sys_e = System::default();
        let cb_e =
            Callback::<JsonValue>::from_js(JsIn::new(&js_host, JsRaw([0, 0]))).expect("callback");
        let _stop_e = PanelModule::on_main_app_handoff(cb_e, sys_e.clone(), cx);
        let drained = sys_e
            .locals
            .get::<JsListeners>()
            .queue
            .borrow()
            .clone()
            .expect("queue e")
            .close();
        assert_eq!(drained, vec![PanelEvent::MainAppHandoff(deferred)]);
        sys_e.locals.close_all();

        fake.reset();
        host::set_host(None);
    }
}
