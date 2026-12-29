//! The JS thread on a synthetic bundle, for the headless runtime tests: the
//! app script written to a temp dir beside an empty `vendor.js`, every
//! Bevy-side channel end kept here.

#![allow(dead_code)] // each test binary links this module; not all use all of it

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bevy_react_core::animations::AnimationCommand;
use bevy_react_core::ecs::Loan;
use bevy_react_core::js_thread::{FlushInfo, HostSenders, JsEngine, spawn_js_thread};
use bevy_react_core::protocol::op::Op;
use bevy_react_core::protocol::outbound::{Outbound, UiEvent};
use bevy_react_core::{RawRequest, ReactMessage, RedrawWaker};
use crossbeam_channel::{Receiver, RecvTimeoutError};
use tokio::sync::mpsc::UnboundedSender;

/// A JS thread running a synthetic bundle, seen from Bevy's side.
pub struct Js {
    pub ops: Receiver<Vec<Op>>,
    pub emits: Receiver<ReactMessage>,
    pub flushes: Receiver<FlushInfo>,
    pub reload: UnboundedSender<()>,
    /// Answers to [`Self::sync`].
    pub synced: Receiver<u64>,
    /// What the JS host wakes after queueing work.
    pub waker: RedrawWaker,
    /// The app script: rewrite it, then signal [`Self::reload`].
    pub app: PathBuf,
    // Held open: a dropped outbound sender reads as shutdown to a parked
    // `op_next_event`.
    outbound: UnboundedSender<Outbound>,
    _requests: Receiver<RawRequest>,
    _anims: Receiver<AnimationCommand>,
}

impl Js {
    /// Write `app` into a fresh temp dir named after `test` and spawn the JS
    /// thread on it, running `engine`, with the core's built-in registry.
    pub fn spawn(engine: JsEngine, test: &str, app: impl AsRef<[u8]>) -> Self {
        Self::spawn_behind(engine, test, app, Vec::new())
    }

    /// [`Self::spawn`] with `queued` already waiting for the app, as if it had
    /// been busy while Bevy sent them.
    pub fn spawn_behind(
        engine: JsEngine,
        test: &str,
        app: impl AsRef<[u8]>,
        queued: Vec<Outbound>,
    ) -> Self {
        Self::spawn_with(engine, test, app, queued, None)
    }

    /// [`Self::spawn`] in an app that lends its world through `loan`.
    pub fn spawn_lending(
        engine: JsEngine,
        test: &str,
        app: impl AsRef<[u8]>,
        loan: Loan,
        waker: RedrawWaker,
    ) -> Self {
        Self::spawn_with(engine, test, app, Vec::new(), Some((loan, waker)))
    }

    fn spawn_with(
        engine: JsEngine,
        test: &str,
        app: impl AsRef<[u8]>,
        queued: Vec<Outbound>,
        lending: Option<(Loan, RedrawWaker)>,
    ) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "bevy-react-{test}-{engine:?}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp bundle dir");
        let vendor = dir.join("vendor.js");
        let app_path = dir.join("app.js");
        std::fs::write(&vendor, "").expect("write vendor");
        std::fs::write(&app_path, app).expect("write app");

        let (ops_tx, ops) = crossbeam_channel::unbounded();
        let (flush_tx, flushes) = crossbeam_channel::unbounded();
        let (emit_tx, emits) = crossbeam_channel::unbounded();
        let (request_tx, _requests) = crossbeam_channel::unbounded();
        let (anim_tx, _anims) = crossbeam_channel::unbounded();
        let (synced_tx, synced) = crossbeam_channel::unbounded();
        let (outbound, outbound_rx) = tokio::sync::mpsc::unbounded_channel();
        for message in queued {
            outbound.send(message).expect("the receiver is held");
        }
        let (reload, reload_rx) = tokio::sync::mpsc::unbounded_channel();
        let (loan, waker) = match lending {
            Some((loan, waker)) => (Some(loan), waker),
            None => (None, RedrawWaker::default()),
        };
        let senders = HostSenders {
            ops: ops_tx,
            flush: flush_tx,
            emit: emit_tx,
            request: request_tx,
            anim: anim_tx,
            synced: synced_tx,
            loan,
            waker: waker.clone(),
        };
        spawn_js_thread(
            engine,
            bevy_react_core::ext::ExtRegistrySlot::ready(bevy_react_core::ext::builtin_registry()),
            vendor,
            app_path.clone(),
            senders,
            outbound_rx,
            reload_rx,
        );
        Self {
            ops,
            emits,
            flushes,
            reload,
            synced,
            waker,
            app: app_path,
            outbound,
            _requests,
            _anims,
        }
    }

    /// Queue `message` for the app.
    pub fn send(&self, message: Outbound) {
        self.outbound.send(message).expect("JS thread gone");
    }

    /// Report a click (the synthetic apps don't care on which node).
    pub fn click(&self) {
        self.send(Outbound::UiEvent {
            event: UiEvent {
                id: 1,
                kind: "click".into(),
                ..Default::default()
            },
        });
    }

    /// Queue a same-frame marker behind everything sent so far.
    pub fn sync(&self, marker: u64) {
        self.outbound
            .send(Outbound::Sync(marker))
            .expect("JS thread gone");
    }

    /// The value of the next emit named `name` (others are skipped); panics
    /// when none arrives within `timeout`.
    pub fn emitted(&self, name: &str, timeout: Duration) -> serde_json::Value {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.emits.recv_timeout(left) {
                Ok(msg) if msg.name == name => return msg.value,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => panic!("no {name:?} emit within {timeout:?}"),
                Err(RecvTimeoutError::Disconnected) => panic!("JS thread died before {name:?}"),
            }
        }
    }
}

/// Run `test` once per JS engine compiled into this build, naming the engine
/// when it fails.
pub fn each_engine(test: fn(JsEngine)) {
    for &engine in JsEngine::COMPILED {
        if let Err(panic) = std::panic::catch_unwind(|| test(engine)) {
            eprintln!("^ failed on the {engine:?} engine");
            std::panic::resume_unwind(panic);
        }
    }
}
