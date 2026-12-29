//! The engine-agnostic bodies of the ops every engine exposes on
//! `globalThis.__bevyHost` (see `bridge.ts`'s `BevyHost`). An engine adapter
//! only marshals arguments and errors; what an op DOES lives here once.

use std::cell::Cell;
use std::future::Future;
use std::rc::Rc;

use tokio::sync::Mutex;
use tokio::sync::Notify;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::error::TryRecvError;

use crate::animations::AnimationCommand;
use crate::ecs::Loan;
use crate::host::{FlushInfo, HostSenders};
use crate::message::ReactMessage;
use crate::protocol::{op::OpBatch, outbound::Outbound};
use crate::request::RawRequest;

/// The Bevy→JS ends `op_next_event` waits on. They outlive individual runtimes
/// (shared by `Rc`), so events and reload signals survive a full-reload
/// rebuild; the async op clones them out and awaits without holding any engine
/// borrow.
#[derive(Clone)]
pub(super) struct EventLoop {
    pub outbound: Rc<Mutex<OutboundQueue>>,
    pub reload: Rc<Mutex<UnboundedReceiver<()>>>,
    /// Set when a reload was requested, so the outer loop rebuilds rather than
    /// exits.
    pub reload_flag: Rc<Cell<bool>>,
    /// Woken by `op_next_event` when it hands the JS loop the reload sentinel,
    /// so `pump` can break out of the engine's event loop even when perpetual
    /// timers (e.g. a `setInterval` clock) keep it from ever going idle.
    pub reload_notify: Rc<Notify>,
}

impl EventLoop {
    /// What JS is told when the reload channel gives `signal`.
    fn reloaded(&self, signal: Option<()>) -> Option<Outbound> {
        signal?; // reload sender dropped => shutdown
        self.reload_flag.set(true);
        // Wake `pump`: timers may be keeping the event loop from going idle,
        // so it can't notice the reload alone.
        self.reload_notify.notify_one();
        Some(Outbound::Reload)
    }
}

/// [`Host::next_event`] in an app that lends its world: everything but a
/// reload and a shutdown is handled on loan. JS asks for the next message when
/// its last pass is done, so this is where the loan ends.
async fn next_on_loan(handles: EventLoop, loan: &Loan) -> Option<Outbound> {
    let mut events = handles.outbound.lock().await;
    let mut reload = handles.reload.lock().await;
    let mut announced = false;
    let mut yielded = false;
    loop {
        if !loan.is_lent() {
            tokio::select! {
                signal = reload.recv() => return handles.reloaded(signal),
                () = loan.offered() => {
                    loan.accept();
                    yielded = false;
                }
                open = events.arrive(), if !announced => {
                    if !open {
                        return None;
                    }
                    announced = true;
                    loan.message_waits();
                }
            }
            continue;
        }
        match reload.try_recv() {
            Err(TryRecvError::Empty) => {}
            signal => {
                loan.give_back();
                return handles.reloaded(signal.ok());
            }
        }
        if loan.may_start_pass() {
            let next = match loan.take_pause() {
                Some(pause) => Some(Outbound::Pause {
                    changed: pause.changed,
                }),
                None => events.try_next(),
            };
            if next.is_some() {
                loan.pass_started();
                return next;
            }
            if !yielded {
                // Once, so that the microtasks the last pass left behind (a
                // resolved request's `then`, say) can still ask for a pass.
                yielded = true;
                tokio::task::yield_now().await;
                continue;
            }
        }
        loan.give_back();
        // What is left over is announced again, for the next loan.
        announced = false;
    }
}

/// The messages waiting for JS, in the order Bevy sent them. Moves and wheel
/// turns that piled up while JS was busy come out merged (see
/// [`Outbound::merge`]), so a render slower than a frame skips the positions
/// it missed instead of trailing further behind them. Merging happens only
/// when JS asks, so a JS side that keeps up finds nothing to merge.
pub(super) struct OutboundQueue {
    receiver: UnboundedReceiver<Outbound>,
    /// The message that ended the last merge, next in line.
    held: Option<Outbound>,
    /// The newest same-frame marker the last merge passed, next in line before
    /// [`Self::held`]. Reaching it stands for the older ones.
    passed: Option<u64>,
}

impl OutboundQueue {
    pub fn new(receiver: UnboundedReceiver<Outbound>) -> Self {
        Self {
            receiver,
            held: None,
            passed: None,
        }
    }

    /// The next message, or `None` once every sender is dropped and the queue
    /// is empty. Cancel-safe: nothing is taken before the only `await` is done.
    async fn next(&mut self) -> Option<Outbound> {
        if let Some(marker) = self.passed.take() {
            return Some(Outbound::Sync(marker));
        }
        let message = match self.held.take() {
            Some(held) => held,
            None => self.receiver.recv().await?,
        };
        Some(self.merged(message))
    }

    /// Waits until there is a message, without taking it. `false` once every
    /// sender is dropped and the queue is empty. Cancel-safe, as
    /// [`next`](Self::next).
    async fn arrive(&mut self) -> bool {
        if self.held.is_none() {
            self.held = self.receiver.recv().await;
        }
        self.held.is_some()
    }

    /// The next message, if one is there.
    fn try_next(&mut self) -> Option<Outbound> {
        let message = match self.held.take() {
            Some(held) => held,
            None => self.receiver.try_recv().ok()?,
        };
        Some(self.merged(message))
    }

    /// `message` with those after it that carry on the same gesture.
    fn merged(&mut self, mut message: Outbound) -> Outbound {
        while let Ok(later) = self.receiver.try_recv() {
            // Frames that gave up waiting left their markers between the moves.
            if let Outbound::Sync(marker) = later {
                self.passed = Some(marker);
                continue;
            }
            self.held = message.merge(later);
            if self.held.is_some() {
                break;
            }
        }
        message
    }
}

/// Everything an op reaches: the JS→Bevy senders, the feature-registry
/// handoff, and the Bevy→JS event loop. One clone per runtime.
#[derive(Clone)]
pub(super) struct Host {
    pub senders: HostSenders,
    pub ext: crate::ext::ExtRegistrySlot,
    pub event_loop: EventLoop,
}

impl Host {
    /// JS → Bevy: ship one commit's worth of mutation ops.
    ///
    /// The batch crosses as ONE JSON string (`JSON.stringify` in `bridge.ts`'s
    /// `flushRaw`, `serde_json` here) rather than an engine-object walk: the
    /// engine's native stringify plus one linear parse costs a fraction of the
    /// per-property API traffic (key interning, `Get`s, type probes) a value
    /// walk of the same tree pays — measured 60-75% off the boundary cost of
    /// every batch op on V8. The [`OpBatch`] wrapper decodes exactly like a
    /// `Vec<Op>` but stamps any decode-fallback warnings with their op's node
    /// id (see [`crate::diag`]); [`take_decode_warnings`] drains them. Those
    /// are value-level fallbacks; a *structurally* invalid batch is the `Err`
    /// here, which the adapter throws into the JS call as a `TypeError` —
    /// `bridge.ts` relies on that to isolate a hand-built (devtools edit) op
    /// without losing React's own pending ops.
    pub fn flush(&self, json: &str, devtools: bool) -> Result<(), String> {
        // The feature registry decodes feature-owned prop keys (`crate::ext`):
        // installed on this thread from the plugin's handoff slot on the first
        // flush — a bounded wait, `Startup` fills the slot before the first frame.
        if crate::ext::with_thread_registry(|r| r.is_none()) {
            crate::ext::set_thread_registry(self.ext.wait());
        }
        let ops: OpBatch = serde_json::from_str(json).map_err(|e| e.to_string())?;
        // The info goes first (see `HostSenders::flush`): the decode of `ops`
        // already happened, so the stamp marks pure channel-entry time.
        let _ = self.senders.flush.send(FlushInfo {
            sent: Some(std::time::Instant::now()),
            devtools,
        });
        let _ = self.senders.ops.send(ops.0);
        self.senders.waker.wake();
        Ok(())
    }

    /// JS → Bevy: emit a named app message (e.g. "count") for ECS systems to read.
    // TODO(review): the app-message path (emit/request/event) double-converts
    // the JS value → `serde_json::Value` → the typed `T` (here, and again in
    // message::dispatch / request::dispatch; outbound mirrors it in
    // event::send), two extra allocations per message — unlike the `flush`
    // hot path, which deserializes straight into `protocol::Op`. Routing-by-name
    // needs the type erased, but high-frequency events still pay for it.
    pub fn emit(&self, name: String, value: serde_json::Value) {
        let _ = self.senders.emit.send(ReactMessage { name, value });
        self.senders.waker.wake();
    }

    /// JS → Bevy: send a correlated request. The reply comes back
    /// asynchronously as an [`Outbound::Response`] with the same `id`, which
    /// the JS event loop matches to the pending promise.
    pub fn request(&self, id: u64, name: String, value: serde_json::Value) {
        let _ = self.senders.request.send(RawRequest { id, name, value });
        self.senders.waker.wake();
    }

    /// JS → Bevy: declare/start/stop a shared-value animation. Fire-and-forget
    /// (like [`Self::emit`]); the animations plugin drains the channel and
    /// drives the value each frame, so per-frame interpolation never crosses back.
    pub fn animate(&self, cmd: AnimationCommand) {
        let _ = self.senders.anim.send(cmd);
        self.senders.waker.wake();
    }

    /// Whether the app lends JS its world (see [`crate::ecs`]).
    pub fn ecs_enabled(&self) -> bool {
        self.senders.loan.is_some()
    }

    fn loan(&self) -> Result<&Loan, String> {
        self.senders
            .loan
            .as_ref()
            .ok_or_else(|| "the app doesn't lend its World: see ReactUiPlugin::lend_world".into())
    }

    /// Start watching a component or a resource, by its type path.
    pub fn ecs_watch(&self, target: &str, path: &str) -> Result<u32, String> {
        self.loan()?.watch(target, path)
    }

    /// The watched value as JSON, or `None` if it is absent.
    pub fn ecs_read(&self, handle: u32) -> Result<Option<String>, String> {
        self.loan()?.read(handle)
    }

    pub fn ecs_unwatch(&self, handle: u32) {
        if let Some(loan) = &self.senders.loan {
            loan.unwatch(handle);
        }
    }

    /// Apply events and messages, and return the handles that changed as a
    /// JSON array.
    pub fn ecs_apply(&self, json: String) -> Result<String, String> {
        let changed = self.loan()?.apply(json)?;
        serde_json::to_string(&changed).map_err(|e| e.to_string())
    }

    /// Ask for a pass, as work waits for one.
    pub fn ecs_hold(&self) {
        if let Some(loan) = &self.senders.loan {
            loan.hold();
        }
    }

    /// Bevy → JS: the next outbound message (UI event, app event, request
    /// response), the reload sentinel, or `None` on shutdown (all senders
    /// dropped). Async so the JS loop parks on it cheaply.
    pub fn next_event(&self) -> impl Future<Output = Option<Outbound>> + use<> {
        let handles = self.event_loop.clone();
        let synced = self.senders.synced.clone();
        let loan = self.senders.loan.clone();
        async move {
            if let Some(loan) = loan {
                return next_on_loan(handles, &loan).await;
            }
            let mut events = handles.outbound.lock().await;
            let mut reload = handles.reload.lock().await;
            loop {
                let event = tokio::select! {
                    ev = events.next() => ev, // Some(outbound), or None on shutdown
                    r = reload.recv() => handles.reloaded(r),
                };
                let Some(Outbound::Sync(marker)) = event else {
                    return event;
                };
                // Everything sent before the marker has been handled. Yield
                // once so the engine also drains the microtasks it left behind
                // (a resolved request's `then`, say) before Bevy goes on.
                tokio::task::yield_now().await;
                let _ = synced.send(marker);
            }
        }
    }
}

/// JS → Bevy-side state: drain the invalid-value warnings collected while
/// decoding the most recent flush batch (same thread, so "most recent" is
/// exact). Called by the dev-only devtools bridge tap right after each flush;
/// production bundles never call it. Empty outside dev/devtools builds.
pub(super) fn take_decode_warnings() -> Vec<crate::diag::Warning> {
    crate::diag::take_decode_warnings()
}

/// JS → Bevy log: surface a `console.*` call. `level` is one of
/// "error" | "warn" | "info" | "debug" (mapped from the console method in the
/// prelude). The `target: "bevy_react_core::js"` marks the line as coming from
/// the React app, and the tracing level keeps `console.log` and
/// `console.error` visually distinct (INFO vs the red ERROR).
pub(super) fn log(level: &str, msg: &str) {
    match level {
        "error" => tracing::error!(target: "bevy_react_core::js", "{msg}"),
        "warn" => tracing::warn!(target: "bevy_react_core::js", "{msg}"),
        "debug" => tracing::debug!(target: "bevy_react_core::js", "{msg}"),
        _ => tracing::info!(target: "bevy_react_core::js", "{msg}"),
    }
    // Mirror into the devtools console ring (dev builds only; no-op stub
    // otherwise) — this single op is the funnel for ALL JS console output,
    // including the runtime's own error handlers.
    crate::console_log::push(
        crate::console_log::Source::Js,
        crate::console_log::Level::from_js(level),
        msg,
    );
}

/// Sleep `ms` milliseconds. Backs the prelude's `setTimeout`/`setInterval`;
/// driven by the engine's event loop (kept alive by the always-pending
/// `op_next_event`), so timers fire even when the app is otherwise idle.
pub(super) async fn sleep(ms: f64) {
    let ms = ms.max(0.0) as u64;
    tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
}

/// A monotonic high-resolution clock in milliseconds since the first call
/// (sub-millisecond, `f64`). Backs the prelude's `performance.now` where the
/// engine has none (deno_core): without it every JS-side timing (benchmark
/// legs, React's scheduler clock, the devtools bridge tap) would fall back to
/// `Date.now()` and be quantized to whole milliseconds.
pub(super) fn now() -> f64 {
    static ORIGIN: std::sync::LazyLock<std::time::Instant> =
        std::sync::LazyLock::new(std::time::Instant::now);
    ORIGIN.elapsed().as_secs_f64() * 1000.0
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use tokio::sync::mpsc::unbounded_channel;

    use super::*;
    use crate::protocol::outbound::UiEvent;

    /// A marker the merge passed is answered for by its own message, before
    /// the message that ended the merge, which arrived after it.
    #[test]
    fn a_passed_marker_comes_before_the_message_that_ended_the_merge() {
        let (sender, receiver) = unbounded_channel();
        let message = |kind: &str| Outbound::UiEvent {
            event: UiEvent {
                id: 1,
                kind: kind.into(),
                ..Default::default()
            },
        };
        for outbound in [
            message("pointerMove"),
            Outbound::Sync(1),
            message("pointerUp"),
        ] {
            sender.send(outbound).unwrap();
        }
        let mut queue = OutboundQueue::new(receiver);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let order: Vec<_> = (0..3)
            .map(|_| match runtime.block_on(queue.next()) {
                Some(Outbound::UiEvent { event }) => event.kind,
                Some(Outbound::Sync(marker)) => format!("sync {marker}"),
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        assert_eq!(order, ["pointerMove", "sync 1", "pointerUp"]);
    }
}
