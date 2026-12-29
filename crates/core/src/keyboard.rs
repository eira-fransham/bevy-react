//! Keyboard events: forward keystrokes to React, first to the focused
//! element and those around it, and then to the whole app.
//!
//! Bevy sends each key to the focused entity and bubbles it up to the window
//! (`InputDispatchPlugin`). [`follow_key`] notes the elements on the way with an
//! `onKeyDown` / `onKeyUp` handler, and whether a widget used the key: one that
//! does stops it short of the window. JS calls those handlers innermost
//! first, then the app-global listeners. Those hear of a message:
//!
//! ```ts
//! useMessage(KeyDown, (e) => { if (e.key === "Escape") close(); });
//! useMessage(KeyUp, (e) => { ... });
//! ```
//!
//! `bevy.on("keyDown", …)` is the same, for use outside a component.
//!
//! [`KeyDown`] / [`KeyUp`] are framework built-ins: the exporter
//! ([`ts_codegen`](crate::ts_codegen)) always seeds them into the generated
//! `bevy.ts`, so `bevy.on("keyDown", …)` is typed in every app with no
//! registration. Bevy's [`KeyboardInput`] fires on press/release/auto-repeat (not
//! every frame), so [`collect_keyboard_events`] stays quiet while nothing is typed.
//!
//! Without bevy's dispatch, or without a primary window (which it needs), keys
//! go to the app-global listeners alone ([`take_undispatched_keys`]).

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusedInput, InputFocusSystems};
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use serde::Serialize;
use ts_rs::TS;

use crate::bridge::{JsBridge, OutboundResource, ReactNode};
use crate::event::ReactEvent;
use crate::protocol::NodeId;
use crate::protocol::outbound::{Outbound, UiEvent};
use crate::react_event;

/// A key, much as in the web's `KeyboardEvent`.
// `rename_all` is set for both `serde` and `ts-rs` so the wire JSON and the
// generated TS type agree (`ctrl_key` → `ctrlKey`).
#[derive(Serialize, TS, Reflect, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct KeyboardEventData {
    /// Layout-aware logical key: the typed character (`"a"`, `"A"`) or a named
    /// key (`"Enter"`, `"ArrowLeft"`, `"Escape"`).
    key: String,
    /// Layout-independent physical key, W3C `code` style (`"KeyA"`, `"Enter"`).
    code: String,
    /// The text produced by the key, if any (respects modifiers/IME). `null` for
    /// keys that don't produce text (e.g. arrows, modifiers).
    text: Option<String>,
    /// Whether this is an OS auto-repeat while the key is held.
    repeat: bool,
    ctrl_key: bool,
    shift_key: bool,
    alt_key: bool,
    /// The "Meta"/"Super" key (Windows/Command).
    meta_key: bool,
    /// Whether a Bevy widget used the key: a text field typed it, or it is
    /// Enter or Space on a focused button.
    handled: bool,
}

/// A key was pressed, or repeats: `useMessage(KeyDown, (key) => …)`. Also an
/// event, `bevy.on("keyDown", cb)`.
#[react_event(name = "keyDown")]
#[derive(Message, Reflect, Debug, Clone, PartialEq)]
pub struct KeyDown(pub KeyboardEventData);

/// A key was released.
#[react_event(name = "keyUp")]
#[derive(Message, Reflect, Debug, Clone, PartialEq)]
pub struct KeyUp(pub KeyboardEventData);

/// Map Bevy's logical [`Key`] to a web-`KeyboardEvent.key`-like string: the raw
/// character for `Character`, else the variant name (`Enter`, `ArrowLeft`, …).
fn logical_key_string(key: &Key) -> String {
    match key {
        Key::Character(s) => s.to_string(),
        other => format!("{other:?}"),
    }
}

/// A key on its way to React.
struct DispatchedKey {
    input: KeyboardInput,
    /// The focused element and those around it that listen for the key,
    /// innermost first.
    path: Vec<NodeId>,
    handled: bool,
    /// The `<button>` it clicks. Sent after the key, as in the DOM: a click can
    /// unmount the elements the key is for.
    click: Option<NodeId>,
}

/// This frame's keys, in order.
#[derive(Resource, Default)]
pub(crate) struct DispatchedKeys(Vec<DispatchedKey>);

/// Register everything that takes keys to React.
pub(crate) fn add_keyboard(app: &mut App) {
    app.init_resource::<DispatchedKeys>()
        .add_message::<KeyDown>()
        .add_message::<KeyUp>()
        .add_observer(follow_key)
        .add_systems(
            PreUpdate,
            // The ordering edge is also the sync point that runs `follow_key`.
            take_undispatched_keys
                .after(bevy::input::InputSystems)
                .after(InputFocusSystems::Dispatch),
        )
        .add_systems(Update, collect_keyboard_events);
}

/// Note a key and the elements above the focused one as it starts out, and
/// whether it gets to the window. One key bubbles all the way before the next
/// starts, so the last entry is the one under way.
///
/// The path is read off the tree rather than followed: a widget that uses the
/// key stops it, and the elements further out still hear of it, as `handled`.
///
/// Enter and Space belong to a focused `<button>` for as long as they are held.
/// They click it once, going down (the rule of bevy's widget `Button`, which
/// stops only that press). Bevy's own `Activate` is not forwarded instead: it
/// also fires for pointer clicks, which `collect_ui_events` already reports.
fn follow_key(
    key: On<FocusedInput<KeyboardInput>>,
    nodes: Query<&ReactNode>,
    buttons: Query<&ReactNode, (With<bevy::ui_widgets::Button>, Without<InteractionDisabled>)>,
    child_of: Query<&ChildOf>,
    windows: Query<(), With<Window>>,
    bridge: Option<Res<JsBridge>>,
    mut keys: ResMut<DispatchedKeys>,
) {
    let entity = key.focused_entity;
    let button = matches!(key.input.key_code, KeyCode::Enter | KeyCode::Space)
        .then(|| buttons.get(key.original_event_target()).ok())
        .flatten();
    if entity == key.original_event_target() {
        let listens = |id: &NodeId| {
            let props = bridge.as_ref().and_then(|b| b.props_cache.get(id));
            props.is_some_and(|props| match key.input.state {
                ButtonState::Pressed => props.on_key_down,
                ButtonState::Released => props.on_key_up,
            })
        };
        let path = std::iter::once(entity)
            .chain(child_of.iter_ancestors(entity))
            .filter_map(|entity| nodes.get(entity).ok().map(|node| node.0))
            .filter(listens)
            .collect();
        let clicks = key.input.state == ButtonState::Pressed && !key.input.repeat;
        keys.0.push(DispatchedKey {
            input: key.input.clone(),
            path,
            // Until it reaches the window.
            handled: true,
            click: button.filter(|_| clicks).map(|node| node.0),
        });
    }
    if windows.contains(entity)
        && button.is_none()
        && let Some(last) = keys.0.last_mut()
    {
        last.handled = false;
    }
}

/// Take the keys bevy didn't dispatch: all of a frame's, or none. Reads the
/// messages at the same point as the dispatch, so that neither sees a key the
/// other doesn't, and a key is sent once.
fn take_undispatched_keys(
    mut reader: MessageReader<KeyboardInput>,
    mut keys: ResMut<DispatchedKeys>,
) {
    if reader.is_empty() {
        return;
    }
    if keys.0.is_empty() {
        keys.0.extend(reader.read().map(|input| DispatchedKey {
            input: input.clone(),
            path: Vec::new(),
            handled: false,
            click: None,
        }));
    } else {
        reader.clear();
    }
}

/// Send this frame's keys to React ([`KeyDown`] / [`KeyUp`]), and the clicks
/// they make.
pub fn collect_keyboard_events(
    mut dispatched: ResMut<DispatchedKeys>,
    keys: Res<ButtonInput<KeyCode>>,
    out: Res<OutboundResource>,
    mut downs: MessageWriter<KeyDown>,
    mut ups: MessageWriter<KeyUp>,
) {
    // Cheap when idle: no keys → the modifier snapshot below is skipped.
    // `ButtonInput` reflects this frame's end state (updated in `PreUpdate`),
    // which is what a keydown's own modifier flags should report.
    if dispatched.0.is_empty() {
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let meta = keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]);

    for key in dispatched.0.drain(..) {
        let ev = key.input;
        let data = KeyboardEventData {
            key: logical_key_string(&ev.logical_key),
            code: format!("{:?}", ev.key_code),
            text: ev.text.as_ref().map(|t| t.to_string()),
            repeat: ev.repeat,
            ctrl_key: ctrl,
            shift_key: shift,
            alt_key: alt,
            meta_key: meta,
            handled: key.handled,
        };
        let (event, value) = match ev.state {
            ButtonState::Pressed => {
                let value = serde_json::to_value(&data);
                downs.write(KeyDown(data));
                (KeyDown::NAME, value)
            }
            ButtonState::Released => {
                let value = serde_json::to_value(&data);
                ups.write(KeyUp(data));
                (KeyUp::NAME, value)
            }
        };
        match value {
            Ok(value) => {
                let _ = out.0.send(Outbound::Key {
                    event: event.to_owned(),
                    path: key.path,
                    value,
                });
            }
            Err(e) => tracing::error!("serialize key event {event:?}: {e}"),
        }
        if let Some(id) = key.click {
            let _ = out.0.send(Outbound::UiEvent {
                event: UiEvent {
                    id,
                    kind: "click".to_owned(),
                    ..default()
                },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    /// Build a headless `App` whose outbound channel we can drain, with the
    /// keyboard system registered. Returns the app and the receiving end.
    fn test_app() -> (App, UnboundedReceiver<Outbound>) {
        let mut app = App::new();
        crate::schedule_shuffle::shuffle_schedules(&mut app);
        app.add_plugins(MinimalPlugins);
        // `collect_keyboard_events` needs the `KeyboardInput` message + the
        // `ButtonInput<KeyCode>` resource; register both without full `DefaultPlugins`.
        app.add_message::<KeyboardInput>();
        app.init_resource::<ButtonInput<KeyCode>>();

        // A tokio unbounded channel stands in for the real outbound sender so the
        // test can assert what crossed the boundary. On this (non-wasm) target
        // `OutboundSender` is `tokio::sync::mpsc::UnboundedSender`.
        let (tx, rx) = unbounded_channel::<Outbound>();
        app.insert_resource(OutboundResource(tx));
        add_keyboard(&mut app);
        (app, rx)
    }

    fn write_key(app: &mut App, key_code: KeyCode, logical: Key, state: ButtonState) {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: logical,
            state,
            text: match state {
                ButtonState::Pressed => Some("a".into()),
                ButtonState::Released => None,
            },
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
    }

    #[test]
    fn key_press_and_release_produce_named_events() {
        let (mut app, mut rx) = test_app();

        write_key(
            &mut app,
            KeyCode::KeyA,
            Key::Character("a".into()),
            ButtonState::Pressed,
        );
        app.update();

        let ev = rx.try_recv().expect("a keyDown event");
        match ev {
            Outbound::Key { event, path, value } => {
                assert_eq!(event, "keyDown");
                assert!(path.is_empty());
                assert_eq!(value["key"], "a");
                assert_eq!(value["code"], "KeyA");
                assert_eq!(value["text"], "a");
                assert_eq!(value["repeat"], false);
                assert_eq!(value["ctrlKey"], false);
                assert_eq!(value["handled"], false);
            }
            other => panic!("expected Outbound::Key, got {other:?}"),
        }

        write_key(
            &mut app,
            KeyCode::KeyA,
            Key::Character("a".into()),
            ButtonState::Released,
        );
        app.update();

        match rx.try_recv().expect("a keyUp event") {
            Outbound::Key { event, .. } => assert_eq!(event, "keyUp"),
            other => panic!("expected Outbound::Key, got {other:?}"),
        }
    }

    #[test]
    fn named_key_maps_to_variant_name() {
        let (mut app, mut rx) = test_app();
        write_key(&mut app, KeyCode::Escape, Key::Escape, ButtonState::Pressed);
        app.update();

        match rx.try_recv().expect("a keyDown event") {
            Outbound::Key { value, .. } => {
                assert_eq!(value["key"], "Escape");
                assert_eq!(value["code"], "Escape");
            }
            other => panic!("expected Outbound::Key, got {other:?}"),
        }
    }

    #[test]
    fn idle_frame_sends_nothing() {
        let (mut app, mut rx) = test_app();
        app.update();
        assert!(rx.try_recv().is_err());
    }
}

#[cfg(test)]
mod dispatch_tests;
