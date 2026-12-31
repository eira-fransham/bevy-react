//! Lends the [`World`] to JS while Bevy waits.
//!
//! [`lend_world`] runs in `Update` and hands JS a pointer to the world. JS
//! then takes the waiting messages in *passes*: a handler, the events it sent,
//! and the render that follows, all before the next message. Between passes JS
//! gives the world back if the time limit has passed (see
//! [`next_pass`](Loan::next_pass)), but never within one, so what a pass reads
//! can't change under it.
//!
//! On native, JS has its own thread:
//!
//! 1. Bevy offers the world and waits, up to the limit, for JS to accept.
//! 2. Once it has, Bevy waits for as long as the passes take. While JS reads,
//!    Bevy does nothing. While Bevy applies JS's events, JS does nothing.
//! 3. JS gives the world back when no message is left.
//!
//! In the browser JS shares Bevy's thread, so Bevy calls it for each pass, and
//! JS calls back to read and to apply its events (see `host/web.rs`).

#![expect(unsafe_code, reason = "JS reads the world through a pointer")]

use std::collections::BTreeSet;
use std::ptr::NonNull;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::window::RequestRedraw;

use super::queue;
use super::rect::rect;
use super::value::ReactTypeRegistry;
use super::watch::Watches;
use crate::frame_sync::{ReactSyncSet, ReactSyncStats};
use crate::protocol::NodeId;
use crate::protocol::outbound::Outbound;
use crate::redraw::RedrawWaker;

const NOT_LENT: &str = "the World can only be read during a React pass";

/// The two sides' common ground: Bevy's thread lends through it, and the JS
/// host reads through it. Present in an app that lends its world.
#[derive(Resource, Clone)]
pub struct Loan(Arc<Shared>);

struct Shared {
    limit: Duration,
    waker: RedrawWaker,
    state: Mutex<State>,
    /// Signalled whenever the other thread may be waiting for `state`.
    changed: Condvar,
    /// Signalled when Bevy offers the world.
    #[cfg(not(target_arch = "wasm32"))]
    offered: tokio::sync::Notify,
}

#[derive(Default)]
struct State {
    phase: Phase,
    since: Option<Instant>,
    /// Whether this loan has had a pass yet, and one with a message.
    any_pass: bool,
    any_message: bool,
    watches: Watches,
    /// What changed since JS last ran.
    notice: BTreeSet<u32>,
    /// JS has work that needs a pass.
    held: bool,
    /// A message waits for a loan.
    waiting: bool,
    /// This frame's loan is still to come, so there is no need to wake Bevy.
    loan_ahead: bool,
    /// The JS side is gone.
    closed: bool,
    /// Events for Bevy to apply, and what came of it.
    request: Option<String>,
    reply: Option<Result<Vec<u32>, String>>,
}

#[derive(Clone, Copy, Default)]
enum Phase {
    #[default]
    Idle,
    #[cfg_attr(
        target_arch = "wasm32",
        expect(dead_code, reason = "the page is called directly")
    )]
    Offered(WorldPtr),
    Lent(WorldPtr),
}

/// The world, which its owner lends for as long as this is in [`State`].
#[derive(Clone, Copy)]
struct WorldPtr(NonNull<World>);

// SAFETY: `World` is `Send` and `Sync`. When the pointer may be followed, and
// by which thread, is up to `State`: see `lend` and `with_world`.
unsafe impl Send for WorldPtr {}

impl State {
    fn notice_changes(&mut self, world: &World) {
        let changed = self.watches.changed(world);
        self.notice.extend(changed);
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic elsewhere mustn't keep the world from being taken back.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Applies `json`'s events and messages, and returns what changed.
    ///
    /// # Safety
    ///
    /// `world` must be on loan, with neither side following its pointer.
    unsafe fn apply(&self, mut world: WorldPtr, json: &str) -> Result<Vec<u32>, String> {
        // SAFETY: the caller's.
        let world = unsafe { world.0.as_mut() };
        // Without the lock, as observers may need it.
        queue::apply(world, json)?;
        self.waker.wake();
        Ok(self.lock().watches.changed(world))
    }

    fn wake_unless_ahead(&self, state: MutexGuard<'_, State>) {
        let wake = !state.loan_ahead;
        drop(state);
        if wake {
            self.waker.wake();
        }
    }
}

impl Loan {
    /// `limit` is how long a frame may wait for JS to start, and how long JS
    /// may go on starting passes.
    pub fn new(limit: Duration, waker: RedrawWaker) -> Self {
        Self(Arc::new(Shared {
            limit,
            waker,
            state: Mutex::default(),
            changed: Condvar::new(),
            #[cfg(not(target_arch = "wasm32"))]
            offered: tokio::sync::Notify::new(),
        }))
    }

    // --- What JS calls ---

    fn with_world<T>(
        &self,
        f: impl FnOnce(&World, &mut Watches) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut state = self.0.lock();
        let Phase::Lent(world) = state.phase else {
            return Err(NOT_LENT.into());
        };
        // SAFETY: in `Lent`, the lender waits, and follows its own pointer only
        // to apply the events that this side has asked for, and is waiting
        // for. The lock is held, so the loan can't end meanwhile.
        f(unsafe { world.0.as_ref() }, &mut state.watches)
    }

    /// Starts watching part of the world. See [`Watches::add`].
    pub(crate) fn watch(&self, target: &str, path: &str) -> Result<u32, String> {
        self.with_world(|world, watches| watches.add(world, target, path))
    }

    pub(crate) fn read(&self, handle: u32) -> Result<Option<String>, String> {
        self.with_world(|world, watches| watches.read(world, handle))
    }

    /// Where the element `id` is, in logical pixels: `[x, y, width, height]`
    /// as JSON, or `None` if it has no layout. Nothing watches it.
    pub(crate) fn rect(&self, id: NodeId) -> Result<Option<String>, String> {
        let rect = self.with_world(|world, _| Ok(rect(world, id)))?;
        Ok(rect.map(|rect| {
            let (at, size) = (rect.min, rect.size());
            serde_json::json!([at.x, at.y, size.x, size.y]).to_string()
        }))
    }

    /// Doesn't need the world.
    pub(crate) fn unwatch(&self, handle: u32) {
        let mut state = self.0.lock();
        state.watches.remove(handle);
        state.notice.remove(&handle);
    }

    /// Asks for a pass, as JS has work that waits for one.
    pub(crate) fn hold(&self) {
        let mut state = self.0.lock();
        state.held = true;
        self.0.wake_unless_ahead(state);
    }

    /// Applies `json`'s events and messages, and returns what changed.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn apply(&self, json: String) -> Result<Vec<u32>, String> {
        let Phase::Lent(world) = self.0.lock().phase else {
            return Err(NOT_LENT.into());
        };
        // SAFETY: the lender is waiting in `lend`, and JS, which has called
        // this, can't read before it returns.
        unsafe { self.0.apply(world, &json) }
    }

    /// Applies `json`'s events and messages, and returns what changed.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn apply(&self, json: String) -> Result<Vec<u32>, String> {
        let mut state = self.0.lock();
        if !matches!(state.phase, Phase::Lent(_)) {
            return Err(NOT_LENT.into());
        }
        state.reply = None;
        state.request = Some(json);
        self.0.changed.notify_all();
        loop {
            if let Some(reply) = state.reply.take() {
                return reply;
            }
            state = self.0.wait(state);
        }
    }

    // --- The JS host's side of the loan ---

    /// Resolves once Bevy has offered the world, or soon after.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) async fn offered(&self) {
        self.0.offered.notified().await;
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Takes the world, if it is still offered.
    pub(crate) fn accept(&self) {
        let mut state = self.0.lock();
        if let Phase::Offered(world) = state.phase {
            state.phase = Phase::Lent(world);
            state.any_pass = false;
            state.any_message = false;
            state.waiting = false;
            self.0.changed.notify_all();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn is_lent(&self) -> bool {
        matches!(self.0.lock().phase, Phase::Lent(_))
    }

    /// What the next pass is for: work that JS has without a message, or else
    /// the next `message`. `None` if there is neither, or if the time limit has
    /// passed.
    ///
    /// Whatever the limit, a loan has room for one of each. Otherwise a slow
    /// render that is needed in every frame would leave input waiting for ever.
    pub(crate) fn next_pass(&self, message: impl FnOnce() -> Option<Outbound>) -> Option<Outbound> {
        let mut state = self.0.lock();
        let in_time = state
            .since
            .is_some_and(|since| since.elapsed() < self.0.limit);
        if in_time || !state.any_pass {
            let held = std::mem::take(&mut state.held);
            let changed: Vec<_> = std::mem::take(&mut state.notice).into_iter().collect();
            if held || !changed.is_empty() {
                state.any_pass = true;
                return Some(Outbound::Pause { changed });
            }
        }
        if in_time || !state.any_message {
            let message = message()?;
            state.any_pass = true;
            state.any_message = true;
            return Some(message);
        }
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn give_back(&self) {
        let mut state = self.0.lock();
        state.phase = Phase::Idle;
        self.0.changed.notify_all();
    }

    /// A message has to wait for the next loan.
    pub(crate) fn message_waits(&self) {
        let mut state = self.0.lock();
        state.waiting = true;
        self.0.wake_unless_ahead(state);
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// JS has ended, so Bevy won't wait for it again.
    pub(crate) fn close(&self) {
        let mut state = self.0.lock();
        state.closed = true;
        state.phase = Phase::Idle;
        self.0.changed.notify_all();
    }

    // --- Bevy's side ---

    /// Lends `world` until JS gives it back. Returns whether JS took it.
    #[cfg(not(target_arch = "wasm32"))]
    fn lend(&self, world: &mut World) -> bool {
        let shared = &*self.0;
        // From here on, `world` is only reached through this pointer.
        let world = WorldPtr(NonNull::from(world));
        let since = Instant::now();
        let deadline = since + shared.limit;
        // However this ends, a panicking observer included. Before `state`, so
        // that the lock is free when it drops.
        let _taken_back = TakeBack(shared);
        let mut state = shared.lock();
        state.loan_ahead = false;
        if state.closed {
            return true;
        }
        // SAFETY: nothing else has the pointer yet.
        state.notice_changes(unsafe { world.0.as_ref() });
        state.since = Some(since);
        state.phase = Phase::Offered(world);
        shared.offered.notify_one();

        while let Phase::Offered(_) = state.phase {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                state.phase = Phase::Idle;
                return false;
            }
            state = shared
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        while let Phase::Lent(_) = state.phase {
            if let Some(json) = state.request.take() {
                drop(state);
                // SAFETY: JS waits for the reply, so it isn't reading.
                let reply = unsafe { shared.apply(world, &json) };
                state = shared.lock();
                state.reply = Some(reply);
                shared.changed.notify_all();
            } else {
                state = shared.wait(state);
            }
        }
        true
    }

    /// This frame has no loan, as there is no JS to lend to yet.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn skip(&self) {
        self.0.lock().loan_ahead = false;
    }

    /// Lends `world` while `passes` runs.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn lend(&self, world: &mut World, passes: impl FnOnce()) {
        // From here on, `world` is only reached through this pointer.
        let world = WorldPtr(NonNull::from(world));
        let _taken_back = TakeBack(&self.0);
        {
            let mut state = self.0.lock();
            state.loan_ahead = false;
            // SAFETY: nothing else has the pointer yet.
            state.notice_changes(unsafe { world.0.as_ref() });
            state.since = Some(Instant::now());
            state.any_pass = false;
            state.any_message = false;
            state.waiting = false;
            state.phase = Phase::Lent(world);
        }
        // Without the lock, as JS calls back in.
        passes();
    }
}

/// Ends the loan when dropped.
struct TakeBack<'a>(&'a Shared);

impl Drop for TakeBack<'_> {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        state.phase = Phase::Idle;
        state.request = None;
        if std::thread::panicking() {
            state.reply = Some(Err("Bevy panicked while it applied the events".into()));
        }
        self.0.changed.notify_all();
    }
}

/// Lends the world to JS until its passes are done. Does nothing without a
/// [`Loan`].
#[cfg(not(target_arch = "wasm32"))]
pub fn lend_world(world: &mut World) {
    let Some(loan) = world.get_resource::<Loan>().cloned() else {
        return;
    };
    let started = Instant::now();
    let taken = loan.lend(world);
    if let Some(mut stats) = world.get_resource_mut::<ReactSyncStats>() {
        stats.waited = started.elapsed();
        stats.timeouts += u64::from(!taken);
    }
}

/// Adds `loan` to `app`, with the systems that lend the world each frame.
pub(crate) fn install(app: &mut App, loan: Loan) {
    app.insert_resource(loan)
        .init_resource::<ReactTypeRegistry>()
        .init_resource::<ReactSyncStats>()
        .add_systems(First, expect_loan)
        .add_systems(Update, super::lend_world.in_set(ReactSyncSet))
        .add_systems(Last, request_next_loan);
}

/// In `First`: whatever comes up before this frame's loan needs no other one.
fn expect_loan(loan: Res<Loan>) {
    loan.0.lock().loan_ahead = true;
}

/// In `Last`: asks for another frame if JS has something to do in it, such as
/// drawing a change made after the loan.
fn request_next_loan(world: &mut World) {
    let wanted = {
        let mut state = world.resource::<Loan>().0.lock();
        state.notice_changes(world);
        !state.closed && (state.held || state.waiting || !state.notice.is_empty())
    };
    if wanted {
        world.write_message(RequestRedraw);
    }
}
