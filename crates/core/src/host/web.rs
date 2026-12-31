//! Web JS host: React runs in the browser's own JS engine, so there is no
//! embedded engine, no thread, and no filesystem. We instead expose the op surface on
//! `globalThis.__bevyHost` (the same methods `bridge.ts` calls), back the JS→Bevy
//! ops with the shared crossbeam channels, and run React inside the frame, in
//! [`lend_world`].
//!
//! Boot order on web: the wasm module's entry point builds the `App` (this runs in
//! [`spawn`], installing `__bevyHost`) and starts Bevy; the HTML page then loads
//! `vendor.js` + `app.js`, which read `__bevyHost` already present on `globalThis`.

use std::cell::RefCell;
use std::collections::VecDeque;

use bevy::prelude::*;
use crossbeam_channel::{Receiver, Sender};
use js_sys::{Function, Object, Reflect};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::animations::AnimationCommand;

use crate::bridge::OutboundSender;
use crate::ecs::Loan;
use crate::message::ReactMessage;
use crate::protocol::{op::Op, op::OpBatch, outbound::Outbound};
use crate::request::RawRequest;

use super::{FlushInfo, HostConfig, HostSenders};

/// Singleton host state. wasm is single-threaded, so a thread-local is the natural
/// home: the op closures (called from JS) and the drain system (a Bevy system on
/// the same thread) both reach it here without `Send` plumbing.
struct WebHost {
    // JS → Bevy: the same crossbeam senders every target uses.
    ops: Sender<Vec<Op>>,
    flush: Sender<FlushInfo>,
    emit: Sender<ReactMessage>,
    request: Sender<RawRequest>,
    anim: Sender<AnimationCommand>,
    // The feature-registry handoff (`crate::ext`): installed on this (the
    // only) thread before the first decode.
    ext: crate::ext::ExtRegistrySlot,
    // `op_flush` batches (raw JSON + devtools flag) that arrived before the
    // registry did. On wasm Bevy defers `Plugin::finish` (which fills the
    // slot) until the renderer's async setup lands, while the page may start
    // React right after `init()` — decoding those batches without the
    // registry would drop every feature-owned prop key for good. They are
    // held here, in order, and decoded once the slot is filled.
    held_flushes: VecDeque<(String, bool)>,
    // Bevy → JS: the world on loan, and the page's function for each message,
    // once it has given it.
    loan: Loan,
    on_message: Option<Function>,
}

thread_local! {
    static HOST: RefCell<Option<WebHost>> = const { RefCell::new(None) };
}

/// Wire the web host into `app` and return the sender outbound producers use.
pub(crate) fn spawn(app: &mut App, config: HostConfig, senders: HostSenders) -> OutboundSender {
    console_error_panic_hook::set_once();

    // Bevy → JS over a crossbeam channel (no async needed: the page's engine runs
    // React on the same thread).
    let (outbound_tx, outbound_rx) = crossbeam_channel::unbounded::<Outbound>();

    HOST.with(|h| {
        *h.borrow_mut() = Some(WebHost {
            ops: senders.ops,
            flush: senders.flush,
            emit: senders.emit,
            request: senders.request,
            anim: senders.anim,
            ext: config.ext,
            held_flushes: VecDeque::new(),
            loan: senders.loan.expect("`ReactUiPlugin` lends the world"),
            on_message: None,
        });
    });

    let host_obj = install_host_object();
    let global: JsValue = js_sys::global().into();
    Reflect::set(&global, &JsValue::from_str("__bevyHost"), &host_obj)
        .expect("install globalThis.__bevyHost");

    app.insert_resource(OutboundDrain(outbound_rx))
        .add_systems(First, release_held_flushes)
        .add_systems(Last, request_loan_for_messages);

    outbound_tx
}

/// [`spawn`] and [`install`](crate::ecs::loan::install), with nobody behind the
/// channels that aren't the loan's.
#[doc(hidden)]
pub fn spawn_lending(app: &mut App, loan: Loan) -> OutboundSender {
    let config = HostConfig {
        ext: default(),
        bundle: default(),
        hot_reload: false,
    };
    let senders = HostSenders {
        ops: crossbeam_channel::unbounded().0,
        flush: crossbeam_channel::unbounded().0,
        emit: crossbeam_channel::unbounded().0,
        request: crossbeam_channel::unbounded().0,
        anim: crossbeam_channel::unbounded().0,
        loan: Some(loan.clone()),
        waker: default(),
    };
    crate::ecs::loan::install(app, loan);
    spawn(app, config, senders)
}

/// Build the `__bevyHost` object: the same methods `bridge.ts` calls, each
/// backed by a Rust closure. The closures are leaked (`forget`) — the host lives
/// for the whole program, so there is nothing to free.
fn install_host_object() -> Object {
    let host = Object::new();

    // op_flush(json, devtools): JS → Bevy, a commit's worth of mutation ops as
    // ONE `JSON.stringify`ed batch (same wire as the native host — see
    // `js_thread::op_flush`), flagged with its origin (the panel's own container
    // vs the app). The flag is sent first so the aligned FIFOs never desync
    // (see `HostSenders::flush`). A structurally invalid batch throws into the JS call
    // (native semantics: `bridge.ts` isolates hand-built devtools edits on it);
    // value-level fallbacks only warn (see `crate::diag`).
    let flush = Closure::<dyn Fn(JsValue, JsValue)>::new(|json: JsValue, devtools: JsValue| {
        let Some(json) = json.as_string() else {
            wasm_bindgen::throw_str("op_flush: expected the op batch as a JSON string");
        };
        let devtools = devtools.as_bool().unwrap_or(false);
        // Hold the batch until the feature registry is installed (see
        // `WebHost::held_flushes`); a batch behind held ones waits too, so
        // decode order is commit order.
        if !registry_ready() || with_host(|h| !h.held_flushes.is_empty()) {
            with_host(|h| h.held_flushes.push_back((json, devtools)));
            release_held_flushes();
            return;
        }
        if let Err(e) = decode_and_send(&json, devtools) {
            wasm_bindgen::throw_str(&e);
        }
    });
    set_method(&host, "op_flush", flush.as_ref());
    flush.forget();

    // op_take_decode_warnings(): drain the invalid-value warnings collected while
    // decoding the most recent op_flush batch (same thread — wasm is
    // single-threaded). Called by the dev-only devtools bridge tap.
    let take_warnings = Closure::<dyn Fn() -> JsValue>::new(|| {
        crate::diag::take_decode_warnings()
            .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
            .unwrap_or(JsValue::NULL)
    });
    set_method(&host, "op_take_decode_warnings", take_warnings.as_ref());
    take_warnings.forget();

    // op_emit(name, value): JS → Bevy, a named app message.
    let emit = Closure::<dyn Fn(JsValue, JsValue)>::new(|name: JsValue, value: JsValue| {
        let name = name.as_string().unwrap_or_default();
        let value = serde_wasm_bindgen::from_value(value).unwrap_or(serde_json::Value::Null);
        with_host(|h| {
            let _ = h.emit.send(ReactMessage { name, value });
        });
    });
    set_method(&host, "op_emit", emit.as_ref());
    emit.forget();

    // op_request(id, name, value): JS → Bevy, a correlated request. `id` is a BigInt.
    let request =
        Closure::<dyn Fn(JsValue, JsValue, JsValue)>::new(|id: JsValue, name: JsValue, value| {
            let id = bigint_to_u64(&id);
            let name = name.as_string().unwrap_or_default();
            let value = serde_wasm_bindgen::from_value(value).unwrap_or(serde_json::Value::Null);
            with_host(|h| {
                let _ = h.request.send(RawRequest { id, name, value });
            });
        });
    set_method(&host, "op_request", request.as_ref());
    request.forget();

    // op_animate(cmd): JS → Bevy, an animation command.
    let animate = Closure::<dyn Fn(JsValue)>::new(|cmd: JsValue| {
        match serde_wasm_bindgen::from_value::<AnimationCommand>(cmd) {
            Ok(cmd) => with_host(|h| {
                let _ = h.anim.send(cmd);
            }),
            Err(e) => error(&format!("op_animate decode: {e}")),
        }
    });
    set_method(&host, "op_animate", animate.as_ref());
    animate.forget();

    install_ecs_methods(&host);
    host
}

/// The methods over the loan (see [`crate::ecs`]). Nothing here may borrow
/// [`HOST`] while it uses the world: observers run in `op_ecs_apply`.
fn install_ecs_methods(host: &Object) {
    fn loan() -> Result<Loan, JsValue> {
        with_host(|h| Some(h.loan.clone()))
            .ok_or_else(|| js_error("this host lends no World".into()))
    }
    fn js_error(message: String) -> JsValue {
        js_sys::Error::new(&message).into()
    }

    let enabled = Closure::<dyn Fn() -> bool>::new(|| loan().is_ok());
    set_method(host, "op_ecs_enabled", enabled.as_ref());
    enabled.forget();

    let watch = Closure::<dyn Fn(String, String) -> Result<u32, JsValue>>::new(
        |target: String, path: String| loan()?.watch(&target, &path).map_err(js_error),
    );
    set_method(host, "op_ecs_watch", watch.as_ref());
    watch.forget();

    let read = Closure::<dyn Fn(u32) -> Result<JsValue, JsValue>>::new(|handle| {
        let value = loan()?.read(handle).map_err(js_error)?;
        Ok(value.map_or(JsValue::NULL, |json| JsValue::from_str(&json)))
    });
    set_method(host, "op_ecs_read", read.as_ref());
    read.forget();

    let rect = Closure::<dyn Fn(u32) -> Result<JsValue, JsValue>>::new(|id| {
        let rect = loan()?.rect(id).map_err(js_error)?;
        Ok(rect.map_or(JsValue::NULL, |json| JsValue::from_str(&json)))
    });
    set_method(host, "op_ecs_rect", rect.as_ref());
    rect.forget();

    let unwatch = Closure::<dyn Fn(u32)>::new(|handle| {
        if let Ok(loan) = loan() {
            loan.unwatch(handle);
        }
    });
    set_method(host, "op_ecs_unwatch", unwatch.as_ref());
    unwatch.forget();

    let apply = Closure::<dyn Fn(String) -> Result<String, JsValue>>::new(|json| {
        let changed = loan()?.apply(json).map_err(js_error)?;
        serde_json::to_string(&changed).map_err(|e| js_error(e.to_string()))
    });
    set_method(host, "op_ecs_apply", apply.as_ref());
    apply.forget();

    let hold = Closure::<dyn Fn()>::new(|| {
        if let Ok(loan) = loan() {
            loan.hold();
        }
    });
    set_method(host, "op_ecs_hold", hold.as_ref());
    hold.forget();

    // op_ecs_on_message(handle): the page's function for each message, called
    // during a loan. Messages may be waiting for it.
    let on_message = Closure::<dyn Fn(Function)>::new(|handle| {
        with_host(|h| h.on_message = Some(handle));
        if let Ok(loan) = loan() {
            loan.message_waits();
        }
    });
    set_method(host, "op_ecs_on_message", on_message.as_ref());
    on_message.forget();
}

/// Lends the world to the page's JS, and calls it for each pass. Does nothing
/// without a [`Loan`]. Until the page has given its function, messages wait.
pub fn lend_world(world: &mut World) {
    let Some(loan) = world.get_resource::<Loan>().cloned() else {
        return;
    };
    let (Some(on_message), Some(messages)) = (
        with_host(|h| h.on_message.clone()),
        world
            .get_resource::<OutboundDrain>()
            .map(|drain| drain.0.clone()),
    ) else {
        loan.skip();
        return;
    };
    loan.lend(world, || {
        while let Some(message) = loan.next_pass(|| messages.try_recv().ok()) {
            if let Some(message) = to_js(&message)
                && let Err(e) = on_message.call1(&JsValue::NULL, &message)
            {
                web_sys::console::error_2(&JsValue::from_str("[js] error in a pass:"), &e);
            }
        }
        if !messages.is_empty() {
            loan.message_waits();
        }
    });
}

/// In `Last`: asks for another frame if a message was sent after the loan.
fn request_loan_for_messages(
    drain: Res<OutboundDrain>,
    mut redraws: MessageWriter<bevy::window::RequestRedraw>,
) {
    if !drain.0.is_empty() && with_host(|h| h.on_message.is_some()) {
        redraws.write(bevy::window::RequestRedraw);
    }
}

/// Install the feature registry on this thread once the plugin's slot is
/// filled; whether it is installed.
fn registry_ready() -> bool {
    if crate::ext::with_thread_registry(|r| r.is_some()) {
        return true;
    }
    match with_host(|h| h.ext.get()) {
        Some(registry) => {
            crate::ext::set_thread_registry(registry);
            true
        }
        None => false,
    }
}

/// Decode one `op_flush` batch and hand it to Bevy. A structurally invalid
/// batch is an `Err` (the live call throws it into JS; a held batch, whose
/// caller is gone, logs it).
fn decode_and_send(json: &str, devtools: bool) -> Result<(), String> {
    // `OpBatch` decodes exactly like `Vec<Op>` but stamps decode-fallback
    // warnings with their op's node id (see `crate::diag`).
    let batch =
        serde_json::from_str::<OpBatch>(json).map_err(|e| format!("op_flush decode: {e}"))?;
    with_host(|h| {
        let _ = h.flush.send(FlushInfo {
            sent: None,
            devtools,
        });
        let _ = h.ops.send(batch.0);
    });
    Ok(())
}

/// Decode the batches held while the registry was missing, in order, once it
/// is installed. Runs from `op_flush` and in `First` (so held batches land
/// even if React never flushes again), ahead of the op drain in `Update`.
fn release_held_flushes() {
    if !registry_ready() {
        return;
    }
    while let Some((json, devtools)) = with_host(|h| h.held_flushes.pop_front()) {
        if let Err(e) = decode_and_send(&json, devtools) {
            error(&e);
        }
    }
}

/// The Bevy → JS receiver, drained by [`lend_world`].
#[derive(Resource)]
struct OutboundDrain(Receiver<Outbound>);

/// What the native host's JSON gives: plain JS objects (not `Map`s, or the
/// bridge can't read serde_json `Value`s), `None`/unit as `null` (not
/// `undefined`, which slips past an `x !== null` check), u64 ids as numbers.
fn to_js(message: &Outbound) -> Option<JsValue> {
    message
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .inspect_err(|e| error(&format!("outbound encode: {e}")))
        .ok()
}

/// Run `f` with the installed host. The host is set in [`spawn`] before any op can
/// fire, so absence is a bug; we no-op rather than panic across the JS boundary.
fn with_host<R: Default>(f: impl FnOnce(&mut WebHost) -> R) -> R {
    HOST.with(|h| match h.borrow_mut().as_mut() {
        Some(host) => f(host),
        None => R::default(),
    })
}

/// Convert a JS `BigInt` (how `bridge.ts` passes request ids) to `u64` via its
/// base-10 string — ids stay well under 2^53 in practice.
fn bigint_to_u64(v: &JsValue) -> u64 {
    js_sys::BigInt::new(v)
        .ok()
        .and_then(|b| b.to_string(10).ok())
        .map(String::from)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

fn set_method(host: &Object, name: &str, f: &JsValue) {
    Reflect::set(host.as_ref(), &JsValue::from_str(name), f).expect("set host method");
}

fn error(msg: &str) {
    web_sys::console::error_1(&JsValue::from_str(msg));
}
