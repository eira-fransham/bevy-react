//! The same-frame marker: the JS host answers it only once the events sent
//! before it are handled and their commits queued. Drives the JS thread
//! directly.

use std::time::Duration;

use bevy_react_core::JsEngine;
use bevy_react_core::protocol::outbound::{Outbound, UiEvent};

mod common;
use common::Js;

#[test]
fn a_marker_is_answered_after_the_commits_before_it() {
    common::each_engine(a_marker_is_answered_after_the_commits_before_it_on);
}

fn a_marker_is_answered_after_the_commits_before_it_on(engine: JsEngine) {
    // Each event commits twice: in its handler, and from a chain of
    // microtasks, as a resolved request's `then` would.
    let js = Js::spawn(
        engine,
        "frame-sync",
        r#"
        (async () => {
          for (;;) {
            const m = await __bevyHost.op_next_event();
            if (m == null) break;
            if (m.t !== "uiEvent") throw new Error("the marker reached JS");
            __bevyHost.op_flush("[]", false);
            Promise.resolve().then(() => {}).then(() => __bevyHost.op_flush("[]", false));
          }
        })();
        "#,
    );
    for marker in 1..=50 {
        js.click();
        js.click();
        js.sync(marker);
        let reached = js
            .synced
            .recv_timeout(Duration::from_secs(10))
            .expect("the marker was never answered");
        assert_eq!(reached, marker);
        assert_eq!(
            js.ops.try_iter().count(),
            4,
            "a commit came after the marker"
        );
    }
}

#[test]
fn markers_between_merged_moves_are_answered_once() {
    common::each_engine(markers_between_merged_moves_are_answered_once_on);
}

/// Frames that gave up leave their markers between the moves that wait. The
/// moves still merge, and the newest marker they passed is answered once the
/// merged move's commit is queued: Bevy takes it for the older ones too.
fn markers_between_merged_moves_are_answered_once_on(engine: JsEngine) {
    let event = |kind: &str, x| Outbound::UiEvent {
        event: UiEvent {
            id: 1,
            kind: kind.into(),
            client_x: Some(x),
            ..Default::default()
        },
    };
    let spawn = |test: &str, queued| {
        Js::spawn_behind(
            engine,
            test,
            r#"
            (async () => {
              for (;;) {
                const m = await __bevyHost.op_next_event();
                if (m == null) break;
                __bevyHost.op_emit("seen", `${m.event.kind} ${m.event.clientX}`);
                __bevyHost.op_flush("[]", false);
              }
            })();
            "#,
            queued,
        )
    };
    let answers = |js: &Js, count| -> Vec<u64> {
        (0..count)
            .map(|_| js.synced.recv_timeout(Duration::from_secs(10)))
            .collect::<Result<_, _>>()
            .expect("a marker was never answered")
    };
    let seen = |js: &Js| js.emitted("seen", Duration::from_secs(10));

    let js = spawn(
        "frame-sync-merged",
        vec![
            event("pointerMove", 1.0),
            Outbound::Sync(1),
            event("pointerMove", 2.0),
            Outbound::Sync(2),
            event("pointerMove", 3.0),
            Outbound::Sync(3),
        ],
    );
    assert_eq!(answers(&js, 1), [3]);
    assert_eq!(
        js.ops.try_iter().count(),
        1,
        "one commit, before the answer"
    );
    assert_eq!(seen(&js), "pointerMove 3");

    // A release ends the merge, and is answered for by its own marker.
    let js = spawn(
        "frame-sync-release",
        vec![
            event("pointerMove", 1.0),
            Outbound::Sync(1),
            event("pointerMove", 2.0),
            Outbound::Sync(2),
            event("pointerUp", 3.0),
            Outbound::Sync(3),
            event("pointerMove", 4.0),
            Outbound::Sync(4),
        ],
    );
    assert_eq!(answers(&js, 3), [2, 3, 4]);
    assert_eq!(js.ops.try_iter().count(), 3);
    for expected in ["pointerMove 2", "pointerUp 3", "pointerMove 4"] {
        assert_eq!(seen(&js), expected);
    }
}
