//! Platform-host seam, default non-Android fallback, and process-wide **Panel Session** event hub.

use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    future::Future,
    pin::Pin,
    rc::Rc,
    sync::{
        Arc, Mutex, MutexGuard, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Poll, Waker},
};

use nsh_core::{JsonValue, element::Stop, prelude::spawn};

use crate::types::{OpenMainAppOptions, PanelContext, PanelError, PanelOptions};

/// Maximum number of buffered cold-start **Main App Handoff** payloads.
const MAX_PENDING_HANDOFFS: usize = 64;

/// Result returned by **Panel Host** operations.
pub type PanelResult<T = ()> = Result<T, PanelError>;

/// Future returned by asynchronous **Panel Host** operations.
pub type PanelFuture = Pin<Box<dyn Future<Output = PanelResult> + Send + 'static>>;

/// Platform adapter seam connecting [`crate::Panel`] to Android JNI or the in-memory fake host.
pub trait PanelHost: Send + Sync {
    /// Returns whether the platform supports presenting a **Panel**.
    fn is_supported(&self) -> bool;

    /// Returns whether **Cross-Window Blur** is currently supported and enabled on the device.
    fn is_blur_supported(&self) -> bool;

    /// Returns the active **Panel Context** for the current **Panel Session**, if any.
    fn current(&self) -> Option<PanelContext>;

    /// Opens a **Panel Session** or updates the active session with normalized `options`.
    fn open(&self, options: PanelOptions) -> PanelFuture;

    /// Closes the active **Panel Session**, if any.
    fn close(&self) -> PanelFuture;

    /// Animates **Cross-Window Blur** to `radius_dp` (already clamped to `>= 0.0`).
    fn set_blur(&self, radius_dp: f32, duration_ms: Option<u32>) -> PanelFuture;

    /// Clears **Cross-Window Blur**, optionally over `duration_ms`.
    fn unblur(&self, duration_ms: Option<u32>) -> PanelFuture;

    /// Launches the primary app Activity and delivers optional **Main App Handoff** parameters.
    fn open_main_app(&self, options: OpenMainAppOptions) -> PanelFuture;
}

/// Default non-Android **Panel Host** fallback when no platform adapter or fake host is installed.
#[cfg(not(target_os = "android"))]
struct UnsupportedHost;

#[cfg(not(target_os = "android"))]
impl PanelHost for UnsupportedHost {
    fn is_supported(&self) -> bool {
        false
    }

    fn is_blur_supported(&self) -> bool {
        false
    }

    fn current(&self) -> Option<PanelContext> {
        None
    }

    fn open(&self, _options: PanelOptions) -> PanelFuture {
        Box::pin(std::future::ready(Err(PanelError::Unavailable)))
    }

    fn close(&self) -> PanelFuture {
        Box::pin(std::future::ready(Ok(())))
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

static HOST: RwLock<Option<Arc<dyn PanelHost>>> = RwLock::new(None);

/// Installs or clears the process-wide [`PanelHost`] adapter.
pub fn set_host(host: Option<Arc<dyn PanelHost>>) {
    *HOST.write().unwrap_or_else(|e| e.into_inner()) = host;
}

/// Returns the active [`PanelHost`], falling back to the platform adapter or [`UnsupportedHost`]
/// when none is installed.
pub(crate) fn current_host() -> Arc<dyn PanelHost> {
    HOST.read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(default_host)
}

#[cfg(target_os = "android")]
fn default_host() -> Arc<dyn PanelHost> {
    crate::android::host()
}

#[cfg(not(target_os = "android"))]
fn default_host() -> Arc<dyn PanelHost> {
    Arc::new(UnsupportedHost)
}

/// Kinds of events broadcast through the process-wide event hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum EventKind {
    ParamsChange = 0,
    BlurChange = 1,
    MainAppHandoff = 2,
}

impl EventKind {
    pub(crate) const ALL: [EventKind; 3] = [
        EventKind::ParamsChange,
        EventKind::BlurChange,
        EventKind::MainAppHandoff,
    ];
}

/// Event delivered to **Panel** subscribers.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PanelEvent {
    ParamsChange(JsonValue),
    BlurChange(bool),
    MainAppHandoff(JsonValue),
}

impl PanelEvent {
    pub(crate) fn kind(&self) -> EventKind {
        match self {
            Self::ParamsChange(_) => EventKind::ParamsChange,
            Self::BlurChange(_) => EventKind::BlurChange,
            Self::MainAppHandoff(_) => EventKind::MainAppHandoff,
        }
    }
}

#[derive(Default)]
struct QueueInner {
    events: VecDeque<PanelEvent>,
    waker: Option<Waker>,
    closed: bool,
}

/// Std-only async FIFO queue carrying [`PanelEvent`]s onto an NSH engine thread.
#[derive(Clone, Default)]
pub(crate) struct EventQueue {
    inner: Arc<Mutex<QueueInner>>,
}

impl EventQueue {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push(&self, event: PanelEvent) -> bool {
        let waker = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if inner.closed {
                return false;
            }
            inner.events.push_back(event);
            inner.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
        true
    }

    pub(crate) fn close(&self) -> Vec<PanelEvent> {
        let (waker, remaining) = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.closed = true;
            let remaining = inner.events.drain(..).collect();
            (inner.waker.take(), remaining)
        };
        if let Some(waker) = waker {
            waker.wake();
        }
        remaining
    }

    pub(crate) async fn next(&self) -> Option<PanelEvent> {
        std::future::poll_fn(|cx: &mut Context<'_>| {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(event) = inner.events.pop_front() {
                return Poll::Ready(Some(event));
            }
            if inner.closed {
                return Poll::Ready(None);
            }
            inner.waker = Some(cx.waker().clone());
            Poll::Pending
        })
        .await
    }
}

#[derive(Clone)]
enum SubscriberTarget {
    Queue(EventQueue),
    Callback(Arc<dyn Fn(PanelEvent) + Send + Sync>),
}

impl SubscriberTarget {
    fn deliver(&self, event: PanelEvent) -> bool {
        match self {
            Self::Queue(queue) => queue.push(event),
            Self::Callback(callback) => {
                callback(event);
                true
            }
        }
    }
}

struct Subscriber {
    id: u64,
    kind: EventKind,
    target: SubscriberTarget,
}

#[derive(Default)]
struct PanelEventHub {
    next_id: u64,
    subscribers: Vec<Subscriber>,
    pending_handoffs: VecDeque<JsonValue>,
}

impl PanelEventHub {
    const fn new() -> Self {
        Self {
            next_id: 1,
            subscribers: Vec::new(),
            pending_handoffs: VecDeque::new(),
        }
    }

    fn subscribe(&mut self, kind: EventKind, target: SubscriberTarget) -> (u64, Vec<JsonValue>) {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.subscribers.push(Subscriber { id, kind, target });
        let drained = if kind == EventKind::MainAppHandoff {
            self.pending_handoffs.drain(..).collect()
        } else {
            Vec::new()
        };
        (id, drained)
    }

    fn unsubscribe(&mut self, id: u64) {
        self.subscribers.retain(|sub| sub.id != id);
    }

    fn targets_for(&self, kind: EventKind) -> Vec<(u64, SubscriberTarget)> {
        self.subscribers
            .iter()
            .filter(|sub| sub.kind == kind)
            .map(|sub| (sub.id, sub.target.clone()))
            .collect()
    }

    fn queue_handoff(&mut self, params: JsonValue) {
        if self.pending_handoffs.len() >= MAX_PENDING_HANDOFFS {
            self.pending_handoffs.pop_front();
        }
        self.pending_handoffs.push_back(params);
    }

    fn requeue_handoffs_front(&mut self, mut payloads: Vec<JsonValue>) {
        for params in payloads.drain(..).rev() {
            if self.pending_handoffs.len() < MAX_PENDING_HANDOFFS {
                self.pending_handoffs.push_front(params);
            }
        }
    }

    fn reset(&mut self) {
        self.pending_handoffs.clear();
    }
}

static HUB: Mutex<PanelEventHub> = Mutex::new(PanelEventHub::new());

fn hub() -> MutexGuard<'static, PanelEventHub> {
    HUB.lock().unwrap_or_else(|e| e.into_inner())
}

/// Clears queued cold-start **Main App Handoff** payloads.
pub(crate) fn reset_events() {
    hub().reset();
}

/// Subscribes an [`EventQueue`] to events of `kind` and returns its subscription id.
///
/// Any queued cold-start **Main App Handoff** payloads are pushed directly into `queue`
/// when `kind == EventKind::MainAppHandoff`.
pub(crate) fn subscribe_queue(kind: EventKind, queue: EventQueue) -> u64 {
    let (id, drained) = hub().subscribe(kind, SubscriberTarget::Queue(queue.clone()));
    for params in drained {
        queue.push(PanelEvent::MainAppHandoff(params));
    }
    id
}

/// Removes subscription `id` from the process-wide event hub.
pub(crate) fn unsubscribe(id: u64) {
    hub().unsubscribe(id);
}

/// Delivers **Main App Handoff** `payloads` to active subscribers, or buffers any undelivered
/// items (at the front when `requeue_front` is `true`, otherwise at the back).
///
/// Closed queue targets that reject delivery are pruned immediately so a dead subscription cannot
/// block fallback buffering, and the loop re-checks the subscriber list to avoid missing a
/// subscriber registered concurrently during teardown.
fn deliver_handoffs_or_buffer(mut pending: Vec<JsonValue>, requeue_front: bool) {
    while !pending.is_empty() {
        let targets = {
            let mut h = hub();
            let targets = h.targets_for(EventKind::MainAppHandoff);
            if targets.is_empty() {
                if requeue_front {
                    h.requeue_handoffs_front(pending);
                } else {
                    for params in pending {
                        h.queue_handoff(params);
                    }
                }
                return;
            }
            targets
        };
        let mut undelivered = Vec::new();
        let mut dead_ids = Vec::new();
        for params in pending {
            let mut delivered = false;
            for (id, target) in &targets {
                if target.deliver(PanelEvent::MainAppHandoff(params.clone())) {
                    delivered = true;
                } else if !dead_ids.contains(id) {
                    dead_ids.push(*id);
                }
            }
            if !delivered {
                undelivered.push(params);
            }
        }
        if !dead_ids.is_empty() {
            let mut h = hub();
            for id in dead_ids {
                h.unsubscribe(id);
            }
        }
        pending = undelivered;
    }
}

/// Returns undelivered **Main App Handoff** payloads to the front of the cold-start queue,
/// preserving FIFO ordering when a subscriber drops or hot-reloads before draining them.
pub(crate) fn requeue_handoffs(events: impl IntoIterator<Item = PanelEvent>) {
    let payloads: Vec<JsonValue> = events
        .into_iter()
        .filter_map(|event| match event {
            PanelEvent::MainAppHandoff(params) => Some(params),
            _ => None,
        })
        .collect();
    if !payloads.is_empty() {
        deliver_handoffs_or_buffer(payloads, true);
    }
}

fn dispatch_event(event: PanelEvent) {
    let kind = event.kind();
    let targets = hub().targets_for(kind);
    let mut dead_ids = Vec::new();
    for (id, target) in targets {
        if !target.deliver(event.clone()) {
            dead_ids.push(id);
        }
    }
    if !dead_ids.is_empty() {
        let mut h = hub();
        for id in dead_ids {
            h.unsubscribe(id);
        }
    }
}

/// Dispatches updated caller parameters to active `onParamsChange` subscribers.
pub(crate) fn dispatch_params_change(params: JsonValue) {
    dispatch_event(PanelEvent::ParamsChange(params));
}

/// Dispatches a **Cross-Window Blur** availability change to active `onBlurChange` subscribers.
pub(crate) fn dispatch_blur_change(enabled: bool) {
    dispatch_event(PanelEvent::BlurChange(enabled));
}

/// Delivers a **Main App Handoff** payload to active subscribers, or buffers it for cold start.
pub(crate) fn dispatch_main_app_handoff(params: JsonValue) {
    deliver_handoffs_or_buffer(vec![params], false);
}

// --- Rust listener registration ---------------------------------------------

type LocalListener = Rc<dyn Fn(PanelEvent)>;
type LocalListenerMap = RefCell<HashMap<u64, LocalListener>>;

thread_local! {
    static LOCAL_LISTENERS: LocalListenerMap = RefCell::new(HashMap::new());
}

static NEXT_LOCAL_ID: AtomicU64 = AtomicU64::new(1);

struct UnsubscribeGuard {
    id: u64,
    queue: EventQueue,
}

impl Drop for UnsubscribeGuard {
    fn drop(&mut self) {
        unsubscribe(self.id);
        let remaining = self.queue.close();
        requeue_handoffs(remaining);
    }
}

fn invoke_local(local_id: u64, event: PanelEvent) {
    let cb = LOCAL_LISTENERS.with(|map| map.borrow().get(&local_id).cloned());
    if let Some(cb) = cb {
        cb(event);
    }
}

/// Registers a Rust listener for `kind`, degrading to a no-op [`Stop`] when unsupported.
///
/// Inside an NSH engine (`try_os().is_some()`), events are delivered on the engine thread via
/// a spawned task so `!Send` signals can be updated directly and cleanup runs automatically on
/// owner teardown or `Stop`. Outside an engine (plain unit tests), events targeting the
/// registering thread invoke the closure after releasing the map borrow so self-unsubscription
/// and re-entrant subscription cannot panic.
pub(crate) fn subscribe_rust(kind: EventKind, listener: impl Fn(PanelEvent) + 'static) -> Stop {
    if !current_host().is_supported() {
        return Stop::new(|| {});
    }

    if nsh_core::element::try_os().is_some() {
        let queue = EventQueue::new();
        let sub_id = subscribe_queue(kind, queue.clone());
        let task_queue = queue.clone();
        let task = spawn(async move {
            let _guard = UnsubscribeGuard {
                id: sub_id,
                queue: task_queue.clone(),
            };
            while let Some(event) = task_queue.next().await {
                listener(event);
            }
        });
        return Stop::new(move || {
            unsubscribe(sub_id);
            let remaining = queue.close();
            requeue_handoffs(remaining);
            task.cancel();
        });
    }

    let local_id = NEXT_LOCAL_ID.fetch_add(1, Ordering::Relaxed);
    let thread_id = std::thread::current().id();
    LOCAL_LISTENERS.with(|map| {
        map.borrow_mut().insert(local_id, Rc::new(listener));
    });
    let callback: Arc<dyn Fn(PanelEvent) + Send + Sync> = Arc::new(move |event| {
        if std::thread::current().id() == thread_id {
            invoke_local(local_id, event);
        }
    });
    let (sub_id, drained) = hub().subscribe(kind, SubscriberTarget::Callback(callback));
    for params in drained {
        invoke_local(local_id, PanelEvent::MainAppHandoff(params));
    }
    Stop::new(move || {
        unsubscribe(sub_id);
        LOCAL_LISTENERS.with(|map| {
            map.borrow_mut().remove(&local_id);
        });
    })
}

#[cfg(test)]
pub(crate) fn test_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::FakePanelHost;

    #[test]
    fn non_engine_listener_can_self_unsubscribe_without_borrow_panic() {
        let _guard = test_lock();
        let fake = FakePanelHost::new();
        fake.install_as_host();
        fake.reset();

        let hits = Rc::new(Cell::new(0_u32));
        let slot: Rc<RefCell<Option<Stop>>> = Rc::new(RefCell::new(None));
        let hits_cb = hits.clone();
        let slot_cb = slot.clone();
        let stop = crate::Panel::on_blur_change(move |_| {
            hits_cb.set(hits_cb.get() + 1);
            slot_cb.borrow_mut().take();
        });
        *slot.borrow_mut() = Some(stop);

        fake.set_blur_supported(false);
        fake.set_blur_supported(true);
        assert_eq!(hits.get(), 1);
        fake.reset();
        set_host(None);
    }

    #[test]
    fn handoff_buffers_when_only_closed_queue_remains() {
        let _guard = test_lock();
        reset_events();

        let closed_queue = EventQueue::new();
        closed_queue.close();
        let stale_sub = subscribe_queue(EventKind::MainAppHandoff, closed_queue);

        let payload = JsonValue::from_iter([("route", JsonValue::from("deferred"))]);
        dispatch_main_app_handoff(payload.clone());
        requeue_handoffs([PanelEvent::MainAppHandoff(JsonValue::from_iter([(
            "route",
            JsonValue::from("earlier"),
        )]))]);

        unsubscribe(stale_sub);

        let fresh_queue = EventQueue::new();
        let fresh_sub = subscribe_queue(EventKind::MainAppHandoff, fresh_queue.clone());
        let drained = fresh_queue.close();
        assert_eq!(
            drained,
            vec![
                PanelEvent::MainAppHandoff(JsonValue::from_iter([(
                    "route",
                    JsonValue::from("earlier"),
                )])),
                PanelEvent::MainAppHandoff(payload),
            ]
        );
        unsubscribe(fresh_sub);
        reset_events();
    }
}
