//! The World on loan to the JS thread: a synthetic script reads it and sends
//! it events, against an `App` that has only the loan.

use std::f32::consts::FRAC_PI_2;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_react_core::ecs::{Loan, ReactEcsAppExt, lend_world};
use bevy_react_core::protocol::outbound::Outbound;
use bevy_react_core::test_util::JsBridge;
use bevy_react_core::{JsEngine, RedrawWaker};

mod common;
use common::Js;

const SECOND: Duration = Duration::from_secs(1);
const LONG: Duration = Duration::from_secs(10);

#[derive(Resource, Reflect)]
struct Count(u32);

#[derive(Event, Reflect)]
struct Add(u32);

#[derive(Event, Reflect)]
struct Explode;

struct Fixture {
    app: App,
    js: Js,
}

/// What every script starts with. `pass` handles each message on loan.
const SETUP: &str = r#"
    const h = __bevyHost;
    const emit = (value) => h.op_emit("seen", value);
    const COUNT = "lending::Count";
    const add = (n) => h.op_ecs_apply(JSON.stringify([{ path: "lending::Add", value: n }]));
    const busy = (ms) => { const end = Date.now() + ms; while (Date.now() < end); };
    const attempt = (f) => { try { return f(); } catch (e) { return String(e.message); } };
    const run = async (pass) => {
      for (;;) {
        const m = await h.op_next_event();
        if (m == null || m.t === "reload") return m;
        pass(m);
      }
    };
"#;

impl Fixture {
    fn new(engine: JsEngine, test: &str, limit: Duration, script: &str) -> Self {
        let waker = RedrawWaker::default();
        let loan = Loan::new(limit, waker.clone());
        let mut app = App::new();
        app.register_react_resource::<Count>()
            .register_react_event::<Add>()
            .register_react_event::<Explode>()
            .insert_resource(Count(0))
            .insert_resource(loan.clone())
            .add_systems(Update, lend_world)
            .add_observer(|add: On<Add>, mut count: ResMut<Count>| count.0 += add.0)
            .add_observer(|_: On<Explode>| panic!("an observer's own panic"));
        let script = format!("{{ {SETUP} {script} }}");
        let js = Js::spawn_lending(engine, &format!("lending-{test}"), script, loan, waker);
        Self { app, js }
    }

    /// The next value the script emitted, which must be there already.
    fn seen(&self) -> serde_json::Value {
        self.js
            .emits
            .try_recv()
            .expect("nothing was emitted yet")
            .value
    }

    /// Updates until the script has emitted, for a script that is starting.
    fn update_until_seen(&mut self) -> serde_json::Value {
        let start = Instant::now();
        while start.elapsed() < LONG {
            self.app.update();
            if let Ok(message) = self.js.emits.try_recv() {
                return message.value;
            }
        }
        panic!("the script never emitted")
    }
}

#[test]
fn js_reads_the_world_as_its_events_left_it() {
    common::each_engine(|engine| {
        let mut f = Fixture::new(
            engine,
            "reads",
            LONG,
            r#"
            run(() => {
              const w = h.op_ecs_watch("resource", COUNT);
              const before = h.op_ecs_read(w);
              const changed = JSON.parse(add(3));
              emit([h.op_ecs_enabled(), before, changed.length === 1 && changed[0] === w, h.op_ecs_read(w)]);
              h.op_ecs_unwatch(w);
            });
            "#,
        );
        f.js.click();
        // The message may still be on its way to the first loan.
        assert_eq!(
            f.update_until_seen(),
            serde_json::json!([true, "0", true, "3"])
        );
        assert_eq!(f.app.world().resource::<Count>().0, 3);
    });
}

#[test]
fn two_changes_in_one_pause_are_both_reported() {
    common::each_engine(|engine| {
        let mut f = Fixture::new(
            engine,
            "two",
            LONG,
            r#"
            run(() => {
              const w = h.op_ecs_watch("resource", COUNT);
              h.op_ecs_read(w);
              const reports = [1, 2].map((n) => [JSON.parse(add(n)).length, h.op_ecs_read(w)]);
              emit(reports);
            });
            "#,
        );
        f.js.click();
        assert_eq!(
            f.update_until_seen(),
            serde_json::json!([[1, "1"], [1, "3"]])
        );
    });
}

#[test]
fn nothing_changes_during_a_slow_pass() {
    common::each_engine(|engine| {
        let mut f = Fixture::new(
            engine,
            "slow",
            Duration::from_millis(5),
            r#"
            let passes = 0;
            run(() => {
              passes++;
              const w = h.op_ecs_watch("resource", COUNT);
              const before = h.op_ecs_read(w);
              busy(50);
              emit([passes, before === h.op_ecs_read(w)]);
            });
            "#,
        );
        f.js.click();
        f.js.click();
        assert_eq!(f.update_until_seen(), serde_json::json!([1, true]));
        assert!(
            f.js.emits.is_empty(),
            "the second message waits for the next frame"
        );
        assert_eq!(f.update_until_seen(), serde_json::json!([2, true]));
    });
}

#[test]
fn a_frame_goes_on_while_js_is_busy() {
    common::each_engine(|engine| {
        let mut f = Fixture::new(
            engine,
            "busy",
            Duration::from_millis(5),
            r#"
            let w;
            run((m) => {
              if (m.t === "pause") return emit(["changed", m.changed.includes(w), h.op_ecs_read(w)]);
              w = h.op_ecs_watch("resource", COUNT);
              emit(h.op_ecs_read(w));
              // After the loan, as a timer would be.
              setTimeout(() => { emit("busy"); busy(200); }, 20);
            });
            "#,
        );
        f.js.click();
        assert_eq!(f.update_until_seen(), "0");
        assert_eq!(f.js.emitted("seen", LONG), "busy");

        f.app.world_mut().resource_mut::<Count>().0 = 7;
        let start = Instant::now();
        f.app.update();
        assert!(start.elapsed() < Duration::from_millis(100));
        assert!(f.js.emits.is_empty());
        assert_eq!(
            f.update_until_seen(),
            serde_json::json!(["changed", true, "7"])
        );
    });
}

#[test]
fn reading_outside_a_pause_throws() {
    common::each_engine(|engine| {
        let mut f = Fixture::new(
            engine,
            "outside",
            LONG,
            r#"
            run(() => {
              const w = h.op_ecs_watch("resource", COUNT);
              setTimeout(() => emit([
                attempt(() => h.op_ecs_read(w)),
                attempt(() => h.op_ecs_watch("resource", COUNT)),
                attempt(() => add(1)),
              ]), 20);
              emit(attempt(() => h.op_ecs_watch("1", COUNT)));
            });
            "#,
        );
        f.js.click();
        assert_eq!(
            f.update_until_seen(),
            "lending::Count is not registered as a component"
        );
        let expected = "the World can only be read during a React pass";
        assert_eq!(
            f.js.emitted("seen", LONG),
            serde_json::json!([expected, expected, expected])
        );
        assert_eq!(f.app.world().resource::<Count>().0, 0);
    });
}

#[test]
fn js_reads_where_an_element_is() {
    common::each_engine(|engine| {
        let mut f = Fixture::new(
            engine,
            "rect",
            LONG,
            r#"
            run(() => {
              emit([1, 2, 3, 4, 5].map((id) => JSON.parse(h.op_ecs_rect(id))));
              setTimeout(() => emit(attempt(() => h.op_ecs_rect(1))), 20);
            });
            "#,
        );
        let world = f.app.world_mut();
        let node = |size: Vec2| ComputedNode {
            size,
            inverse_scale_factor: 0.5,
            ..default()
        };
        // In physical pixels, two to a logical one, around the middle.
        let upright = world.spawn((
            node(Vec2::new(200.0, 80.0)),
            UiGlobalTransform::from_translation(Vec2::new(140.0, 60.0)),
        ));
        let upright = upright.id();
        let turned = world.spawn((
            node(Vec2::new(200.0, 80.0)),
            UiGlobalTransform::from(Affine2::from_angle_translation(
                FRAC_PI_2,
                Vec2::new(140.0, 160.0),
            )),
        ));
        let turned = turned.id();
        let (no_layout, gone) = (world.spawn_empty().id(), world.spawn_empty().id());
        world.despawn(gone);
        let (_, ops) = crossbeam_channel::unbounded();
        let (outbound, _) = tokio::sync::mpsc::unbounded_channel();
        let mut bridge = JsBridge::new(ops, outbound, Entity::PLACEHOLDER);
        bridge
            .nodes
            .extend([(1, upright), (2, turned), (3, no_layout), (4, gone)]);
        world.insert_resource(bridge);

        f.js.click();
        let seen = f.update_until_seen();
        // The second is turned, so this is the box around it.
        let expected = [[20.0, 10.0, 100.0, 40.0], [50.0, 30.0, 40.0, 100.0]];
        for (i, expected) in expected.into_iter().enumerate() {
            let rect: [f32; 4] = serde_json::from_value(seen[i].clone()).unwrap();
            for (found, expected) in rect.into_iter().zip(expected) {
                assert!((found - expected).abs() < 1e-3, "{rect:?}");
            }
        }
        for nothing in 2..5 {
            assert_eq!(seen[nothing], serde_json::Value::Null);
        }
        assert_eq!(
            f.js.emitted("seen", LONG),
            "the World can only be read during a React pass"
        );
    });
}

#[test]
fn a_message_after_the_pause_wakes_bevy() {
    common::each_engine(|engine| {
        static WOKEN: AtomicBool = AtomicBool::new(false);
        let mut f = Fixture::new(engine, "wakes", LONG, r#"run((m) => emit(m.t));"#);
        f.js.click();
        assert_eq!(f.update_until_seen(), "uiEvent");
        f.js.waker.install(|| WOKEN.store(true, Ordering::SeqCst));
        WOKEN.store(false, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(20));
        assert!(!WOKEN.load(Ordering::SeqCst), "nothing waits");

        f.js.click();
        let start = Instant::now();
        while !WOKEN.load(Ordering::SeqCst) {
            assert!(start.elapsed() < LONG, "Bevy was never woken");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(f.js.emits.is_empty(), "it waits for the loan");
        f.app.update();
        assert_eq!(f.seen(), "uiEvent");
    });
}

#[test]
fn held_work_gets_a_pass_of_its_own() {
    common::each_engine(|engine| {
        let mut f = Fixture::new(
            engine,
            "held",
            LONG,
            r#"
            run((m) => {
              emit(m);
              // As a promise that settles after its pass.
              if (m.t !== "pause") Promise.resolve().then(() => {}).then(() => h.op_ecs_hold());
            });
            "#,
        );
        f.js.click();
        assert_eq!(f.update_until_seen()["t"], "uiEvent");
        assert_eq!(
            f.seen(),
            serde_json::json!({ "t": "pause", "changed": [] }),
            "in the same loan"
        );
    });
}

#[test]
fn a_panicking_observer_ends_the_loan() {
    common::each_engine(|engine| {
        let mut f = Fixture::new(
            engine,
            "panic",
            LONG,
            r#"
            run((m) => {
              const w = h.op_ecs_watch("resource", COUNT);
              if (m.event.kind === "click") return emit("ready");
              const sent = attempt(() => h.op_ecs_apply('[{ "path": "lending::Explode", "value": true }]'));
              emit([sent, attempt(() => h.op_ecs_read(w))]);
            });
            "#,
        );
        f.js.click();
        assert_eq!(f.update_until_seen(), "ready");
        f.js.send(Outbound::UiEvent {
            event: bevy_react_core::protocol::outbound::UiEvent {
                id: 1,
                kind: "explode".into(),
                ..Default::default()
            },
        });
        // Until the message has reached JS, updates are uneventful.
        let start = Instant::now();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            while start.elapsed() < LONG {
                f.app.update();
            }
        }));
        assert!(panicked.is_err(), "the observer's panic was swallowed");
        assert_eq!(
            f.js.emitted("seen", LONG),
            serde_json::json!([
                "Bevy panicked while it applied the events",
                "the World can only be read during a React pass"
            ])
        );
    });
}

#[test]
fn reload_and_shutdown_give_the_world_back() {
    common::each_engine(|engine| {
        // The reload arrives while the script has the world.
        let mut f = Fixture::new(
            engine,
            "reload",
            LONG,
            r#"
            run(() => { emit("pass"); busy(100); }).then((m) => emit(m == null ? "end" : m.t));
            "#,
        );
        f.js.click();
        let reload = f.js.reload.clone();
        let emits = f.js.emits.clone();
        let signal = std::thread::spawn(move || {
            assert_eq!(emits.recv_timeout(LONG).unwrap().value, "pass");
            reload.send(()).unwrap();
        });
        let start = Instant::now();
        while !signal.is_finished() {
            f.app.update();
            assert!(start.elapsed() < LONG);
        }
        signal.join().unwrap();
        assert_eq!(f.js.emitted("seen", LONG), "reload");
        // The script runs again and takes the world again.
        f.js.click();
        assert_eq!(f.update_until_seen(), "pass");

        // Every sender goes: the thread ends, and Bevy doesn't wait for it.
        let Fixture { mut app, js } = f;
        let emits = js.emits.clone();
        drop(js);
        while emits.recv_timeout(LONG).is_ok() {}
        let start = Instant::now();
        app.update();
        assert!(start.elapsed() < SECOND, "waited for a thread that is gone");
    });
}

#[test]
fn slow_renders_in_every_frame_leave_room_for_input() {
    common::each_engine(|engine| {
        let mut f = Fixture::new(
            engine,
            "starves",
            Duration::from_millis(5),
            r#"
            let w;
            run((m) => {
              if (m.t !== "pause") emit(m.t);
              w ??= h.op_ecs_watch("resource", COUNT);
              h.op_ecs_read(w);
              busy(10);
            });
            "#,
        );
        f.app
            .add_systems(First, |mut count: ResMut<Count>| count.0 += 1);
        f.js.click();
        assert_eq!(f.update_until_seen(), "uiEvent");
        for _ in 0..10 {
            f.app.update();
        }
        f.js.click();
        // One more than needed, as the message may still be on its way.
        for _ in 0..3 {
            f.app.update();
        }
        assert_eq!(f.seen(), "uiEvent");
    });
}
