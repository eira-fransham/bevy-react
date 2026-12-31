//! The World on loan to the page's JS: small functions stand in for the
//! runtime, against an `App` that has only the loan. Runs on Node:
//!
//! ```sh
//! CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner \
//!   cargo test -p bevy_react_core --target wasm32-unknown-unknown \
//!   --test web_lending
//! ```

#![cfg(target_arch = "wasm32")]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use bevy::prelude::*;
use bevy::window::RequestRedraw;
use bevy_react_core::RedrawWaker;
use bevy_react_core::ecs::{Loan, ReactEcsAppExt};
use bevy_react_core::protocol::outbound::Outbound;
use bevy_react_core::web_host::{OutboundSender, spawn_lending};
use wasm_bindgen_test::wasm_bindgen_test;

const LONG: Duration = Duration::from_secs(10);

#[derive(Resource, Reflect)]
struct Count(u32);

#[derive(Resource, Reflect)]
struct Big(u64);

#[derive(Event, Reflect)]
struct Add(u32);

#[derive(Event, Reflect)]
struct Double;

#[derive(Event, Reflect)]
struct Resize {
    size: usize,
}

#[derive(Resource, Default)]
struct Size(usize);

struct Fixture {
    app: App,
    messages: OutboundSender,
    /// How often Bevy was woken.
    woken: Arc<AtomicU32>,
}

/// What every script starts with. `run` handles each message on loan.
const SETUP: &str = r#"
    const h = globalThis.__bevyHost;
    const seen = globalThis.seen = [];
    const emit = (value) => seen.push(value);
    const COUNT = "web_lending::Count";
    const send = (...items) => JSON.parse(h.op_ecs_apply(JSON.stringify(
      items.map(([name, value]) => ({ path: `web_lending::${name}`, value })))));
    const attempt = (f) => { try { return f(); } catch (e) { return String(e.message); } };
    const busy = (ms) => { const end = Date.now() + ms; while (Date.now() < end); };
    const run = (pass) => h.op_ecs_on_message(pass);
"#;

fn js(script: &str) -> String {
    let result = js_sys::Function::new_no_args(script)
        .call0(&wasm_bindgen::JsValue::NULL)
        .expect("the script threw");
    result.as_string().unwrap_or_default()
}

impl Fixture {
    fn new(limit: Duration, script: &str) -> Self {
        let waker = RedrawWaker::default();
        let woken = Arc::new(AtomicU32::new(0));
        waker.install({
            let woken = woken.clone();
            move || {
                woken.fetch_add(1, Ordering::Relaxed);
            }
        });
        let loan = Loan::new(limit, waker);
        let mut app = App::new();
        app.register_react_resource::<Count>()
            .register_react_resource::<Big>()
            .register_react_event::<Add>()
            .register_react_event::<Double>()
            .register_react_event::<Resize>()
            .insert_resource(Count(0))
            .insert_resource(Big(u64::MAX))
            .init_resource::<Size>()
            .add_message::<RequestRedraw>()
            .add_observer(|add: On<Add>, mut count: ResMut<Count>| count.0 += add.0)
            .add_observer(|_: On<Double>, mut count: ResMut<Count>| count.0 *= 2)
            .add_observer(|resize: On<Resize>, mut size: ResMut<Size>| size.0 = resize.size);
        let messages = spawn_lending(&mut app, loan);
        js(&format!("{SETUP} {script}"));
        Self {
            app,
            messages,
            woken,
        }
    }

    fn send(&self, name: &str) {
        self.messages
            .send(Outbound::Event {
                name: name.into(),
                value: serde_json::Value::Null,
            })
            .unwrap();
    }

    /// Runs a frame, and returns whether it asked for another.
    fn update_asks_for_more(&mut self) -> bool {
        self.app
            .world_mut()
            .resource_mut::<Messages<RequestRedraw>>()
            .clear();
        self.app.update();
        !self
            .app
            .world()
            .resource::<Messages<RequestRedraw>>()
            .is_empty()
    }

    /// Everything emitted since the last call.
    fn seen(&self) -> serde_json::Value {
        serde_json::from_str(&js(
            "return JSON.stringify(globalThis.seen.splice(0, Infinity))",
        ))
        .unwrap()
    }
}

#[wasm_bindgen_test]
fn js_reads_the_world_as_its_events_left_it() {
    let mut f = Fixture::new(
        LONG,
        r#"
        run((m) => {
          const w = h.op_ecs_watch("resource", COUNT);
          const before = h.op_ecs_read(w);
          const changed = send(["Add", 3]);
          emit([m.t, h.op_ecs_enabled(), before, changed.length === 1 && changed[0] === w, h.op_ecs_read(w), h.op_ecs_rect(1)]);
          h.op_ecs_unwatch(w);
        });
        "#,
    );
    f.send("go");
    f.app.update();
    assert_eq!(
        f.seen(),
        serde_json::json!([["event", true, "0", true, "3", null]])
    );
    assert_eq!(f.app.world().resource::<Count>().0, 3);
}

#[wasm_bindgen_test]
fn reading_outside_a_pause_throws() {
    let mut f = Fixture::new(
        LONG,
        r#"
        let w;
        run(() => { w ??= h.op_ecs_watch("resource", COUNT); });
        globalThis.outside = () => emit([
          attempt(() => h.op_ecs_read(w ?? 0)),
          attempt(() => h.op_ecs_watch("resource", COUNT)),
          attempt(() => send(["Add", 1])),
          attempt(() => h.op_ecs_rect(1)),
        ]);
        "#,
    );
    js("globalThis.outside()");
    f.send("go");
    f.app.update();
    js("globalThis.outside()");
    let error = "the World can only be read during a React pass";
    assert_eq!(
        f.seen(),
        serde_json::json!([[error, error, error, error], [error, error, error, error]])
    );
    assert_eq!(f.app.world().resource::<Count>().0, 0);
}

#[wasm_bindgen_test]
fn a_function_that_throws_gives_the_world_back() {
    let mut f = Fixture::new(
        LONG,
        r#"
        run((m) => {
          if (m.name === "throw") throw new Error("a handler's own error");
          emit(m.name);
        });
        globalThis.outside = () => emit(attempt(() => send(["Add", 1])));
        "#,
    );
    f.send("throw");
    f.send("next");
    f.app.update();
    js("globalThis.outside()");
    assert_eq!(
        f.seen(),
        serde_json::json!(["next", "the World can only be read during a React pass"])
    );
}

#[wasm_bindgen_test]
fn messages_wait_for_the_page_and_for_the_limit() {
    let mut f = Fixture::new(
        Duration::from_millis(5),
        r#"
        globalThis.start = () => run((m) => { emit(m.name); busy(20); });
        "#,
    );
    f.send("one");
    f.send("two");
    f.app.update();
    assert_eq!(f.seen(), serde_json::json!([]));
    js("globalThis.start()");
    f.app.update();
    assert_eq!(f.seen(), serde_json::json!(["one"]));
    f.app.update();
    assert_eq!(f.seen(), serde_json::json!(["two"]));
    f.app.update();
    assert_eq!(f.seen(), serde_json::json!([]));
}

#[wasm_bindgen_test]
fn values_watches_and_events_work_as_on_native() {
    let mut f = Fixture::new(
        LONG,
        r#"
        let w;
        run((m) => {
          if (m.t === "pause") { emit([m.changed.length, m.changed[0] === w, h.op_ecs_read(w)]); return; }
          w = h.op_ecs_watch("resource", COUNT);
          emit(h.op_ecs_read(h.op_ecs_watch("resource", "web_lending::Big")));
          h.op_ecs_read(w);
          send(["Add", 3], ["Double", true], ["Add", 1]);
          emit(h.op_ecs_read(w));
          send(["Resize", { size: "\u00017" }]);
          send(["Resize", { size: "\u00014294967296" }]);
        });
        "#,
    );
    f.send("go");
    f.app.update();
    assert_eq!(
        f.seen(),
        serde_json::json!(["\"\\u000118446744073709551615\"", "7"])
    );
    // The second didn't fit into this target's 32 bits.
    assert_eq!(f.app.world().resource::<Size>().0, 7);

    f.app.update();
    f.app.world_mut().resource_mut::<Count>().0 = 9;
    f.app.update();
    f.app.update();
    assert_eq!(f.seen(), serde_json::json!([[1, true, "9"]]));

    js("globalThis.__bevyHost.op_ecs_hold()");
    f.app.update();
    assert_eq!(f.seen(), serde_json::json!([[0, false, "9"]]));
}

#[wasm_bindgen_test]
fn a_page_that_loads_late_wakes_bevy() {
    let mut f = Fixture::new(
        LONG,
        r#"
        globalThis.start = () => run((m) => emit(m.name));
        "#,
    );
    f.send("early");
    // There is nobody to draw for yet.
    assert!(!f.update_asks_for_more());
    assert_eq!(f.woken.load(Ordering::Relaxed), 0);
    js("globalThis.start()");
    assert_eq!(f.woken.load(Ordering::Relaxed), 1);
    f.app.update();
    assert_eq!(f.seen(), serde_json::json!(["early"]));
}

#[wasm_bindgen_test]
fn a_message_after_the_pause_asks_for_a_frame() {
    let mut f = Fixture::new(LONG, r#"run((m) => emit(m.name));"#);
    let messages = f.messages.clone();
    let mut sent = false;
    f.app.add_systems(PostUpdate, move || {
        if !std::mem::replace(&mut sent, true) {
            messages
                .send(Outbound::Event {
                    name: "late".into(),
                    value: serde_json::Value::Null,
                })
                .unwrap();
        }
    });
    assert!(f.update_asks_for_more());
    assert!(!f.update_asks_for_more());
    assert_eq!(f.seen(), serde_json::json!(["late"]));
}

#[wasm_bindgen_test]
fn slow_renders_in_every_frame_leave_room_for_input() {
    let mut f = Fixture::new(
        Duration::from_millis(2),
        r#"
        let w;
        run((m) => {
          if (m.t !== "pause") emit(m.name);
          w ??= h.op_ecs_watch("resource", COUNT);
          h.op_ecs_read(w);
          busy(5);
        });
        "#,
    );
    f.app
        .add_systems(First, |mut count: ResMut<Count>| count.0 += 1);
    f.send("first");
    for name in ["a", "b", "c"] {
        f.app.update();
        f.send(name);
    }
    f.app.update();
    assert_eq!(f.seen(), serde_json::json!(["first", "a", "b", "c"]));
}
