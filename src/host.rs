//! Platform-host seam, default non-Android fallback, and process-wide **Panel Session** event hub.

use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    future::Future,
    pin::Pin,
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
struct UnsupportedHost;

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

/// Returns the active [`PanelHost`], falling back to [`UnsupportedHost`] when none is installed.
pub(crate) fn current_host() -> Arc<dyn PanelHost> {
    HOST.read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| Arc::new(UnsupportedHost))
}

/// Kinds of events broadcast through the process-wide event hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum EventKind {
    ParamsChange,
    BlurChange,
    MainAppHandoff,
}

/// Event delivered to **Panel** subscribers.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PanelEvent {
    ParamsChange(JsonValue),
    BlurChange(bool),
    MainAppHandoff(JsonValue),
}

impl PanelEvent {
    fn kind(&self) -> EventKind {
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

    pub(crate) fn close(&self) {
        let waker = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.closed = true;
            inner.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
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

    fn targets_for(&self, kind: EventKind) -> Vec<SubscriberTarget> {
        self.subscribers
            .iter()
            .filter(|sub| sub.kind == kind)
            .map(|sub| sub.target.clone())
            .collect()
    }

    fn queue_handoff(&mut self, params: JsonValue) {
        if self.pending_handoffs.len() >= MAX_PENDING_HANDOFFS {
            self.pending_handoffs.pop_front();
        }
        self.pending_handoffs.push_back(params);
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

fn dispatch_event(event: PanelEvent) {
    let kind = event.kind();
    let targets = hub().targets_for(kind);
    for target in targets {
        target.deliver(event.clone());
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
    let targets = {
        let mut h = hub();
        let targets = h.targets_for(EventKind::MainAppHandoff);
        if targets.is_empty() {
            h.queue_handoff(params);
            return;
        }
        targets
    };
    for target in targets {
        target.deliver(PanelEvent::MainAppHandoff(params.clone()));
    }
}

// --- Rust listener registration ---------------------------------------------

type LocalListenerMap = RefCell<HashMap<u64, Box<dyn Fn(PanelEvent)>>>;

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
        self.queue.close();
    }
}

/// Registers a Rust listener for `kind`, degrading to a no-op [`Stop`] when unsupported.
///
/// Inside an NSH engine (`try_os().is_some()`), events are delivered on the engine thread via
/// a spawned task so `!Send` signals can be updated directly and cleanup runs automatically on
/// owner teardown or `Stop`. Outside an engine (plain unit tests), events targeting the
/// registering thread invoke the closure synchronously.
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
            queue.close();
            task.cancel();
        });
    }

    let local_id = NEXT_LOCAL_ID.fetch_add(1, Ordering::Relaxed);
    let thread_id = std::thread::current().id();
    LOCAL_LISTENERS.with(|map| {
        map.borrow_mut().insert(local_id, Box::new(listener));
    });
    let callback: Arc<dyn Fn(PanelEvent) + Send + Sync> = Arc::new(move |event| {
        if std::thread::current().id() == thread_id {
            LOCAL_LISTENERS.with(|map| {
                if let Some(cb) = map.borrow().get(&local_id) {
                    cb(event);
                }
            });
        }
    });
    let (sub_id, drained) = hub().subscribe(kind, SubscriberTarget::Callback(callback));
    for params in drained {
        LOCAL_LISTENERS.with(|map| {
            if let Some(cb) = map.borrow().get(&local_id) {
                cb(PanelEvent::MainAppHandoff(params));
            }
        });
    }
    Stop::new(move || {
        unsubscribe(sub_id);
        LOCAL_LISTENERS.with(|map| {
            map.borrow_mut().remove(&local_id);
        });
    })
}
