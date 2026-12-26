//! Keys through bevy's focus dispatch and its own widgets: the elements a
//! key passes, and whether something used it.

use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::{ButtonState, InputPlugin};
use bevy::input_focus::{FocusCause, InputDispatchPlugin, InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use serde_json::json;

use super::{add_keyboard, collect_keyboard_events};
use crate::bridge::OutboundResource;
use crate::protocol::op::Op;
use crate::protocol::outbound::Outbound;
use crate::protocol::{NodeId, ROOT_ID};
use crate::reconcile::test_util::{create, ent, op_app_with};
use crate::reconcile::{apply_js_ops, sync_focus};

const OUTER: NodeId = 1;
const MIDDLE: NodeId = 2;
const FIELD: NodeId = 3;
const BUTTON: NodeId = 4;

struct Scene {
    app: App,
    out: tokio::sync::mpsc::UnboundedReceiver<Outbound>,
}

/// What React is sent: a key with the elements it passes and whether it was
/// used, or an element's own event.
#[derive(Debug, PartialEq)]
enum Sent {
    Key(String, Vec<NodeId>, bool),
    Element(NodeId, String),
}

fn down(path: &[NodeId], handled: bool) -> Sent {
    Sent::Key("keyDown".into(), path.into(), handled)
}

fn up(path: &[NodeId], handled: bool) -> Sent {
    Sent::Key("keyUp".into(), path.into(), handled)
}

impl Scene {
    /// `outer(onKeyDown) > middle > field(onKeyDown), button`, the field
    /// focused, with bevy's own text input and button widgets.
    fn new() -> Self {
        Self::with(|app| {
            app.add_plugins(InputDispatchPlugin);
        })
    }

    fn with(setup: impl FnOnce(&mut App)) -> Self {
        let (mut app, tx) = op_app_with(|app| {
            app.add_plugins((
                InputPlugin,
                bevy::ui_widgets::ButtonPlugin,
                bevy::ui_widgets::TextInputPlugin,
            ))
            .init_resource::<InputFocus>()
            .init_resource::<InputFocusVisible>()
            // What the dispatch and the widgets read in a full app.
            .init_resource::<Time<bevy::time::Real>>()
            .init_resource::<bevy::picking::events::PointerState>()
            .init_resource::<bevy::ui::UiScale>()
            .add_message::<bevy::window::Ime>()
            .add_message::<bevy::picking::events::PointerRelease>()
            .add_message::<bevy::input::gamepad::GamepadButtonChangedEvent>()
            .add_message::<bevy::input::mouse::MouseWheel>()
            .add_systems(
                Update,
                sync_focus
                    .after(apply_js_ops)
                    .after(collect_keyboard_events),
            );
            add_keyboard(app);
            setup(app);
        });
        let (sender, out) = tokio::sync::mpsc::unbounded_channel();
        app.insert_resource(OutboundResource(sender));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let append = |parent, child| Op::Append { parent, child };
        tx.send(vec![
            create(OUTER, "node", json!({ "onKeyDown": true })),
            create(MIDDLE, "node", json!({})),
            create(
                FIELD,
                "editableText",
                json!({ "onKeyDown": true, "onBlur": true }),
            ),
            create(BUTTON, "button", json!({ "tabIndex": 0, "onClick": true })),
            append(ROOT_ID, OUTER),
            append(OUTER, MIDDLE),
            append(MIDDLE, FIELD),
            append(MIDDLE, BUTTON),
        ])
        .unwrap();
        app.update();
        let mut scene = Self { app, out };
        scene.focus(FIELD);
        scene.sent();
        scene
    }

    fn focus(&mut self, id: NodeId) {
        let entity = ent(&self.app, id);
        self.app
            .world_mut()
            .resource_mut::<InputFocus>()
            .set(entity, FocusCause::Navigated);
        self.app.update();
    }

    fn write(&mut self, key_code: KeyCode, logical_key: Key, state: ButtonState) {
        self.write_key(key_code, logical_key, state, false);
    }

    fn write_repeat(&mut self, key_code: KeyCode, logical_key: Key) {
        self.write_key(key_code, logical_key, ButtonState::Pressed, true);
    }

    fn write_key(&mut self, key_code: KeyCode, logical_key: Key, state: ButtonState, repeat: bool) {
        let text = match &logical_key {
            Key::Character(c) => Some(c.clone()),
            _ => None,
        };
        self.app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state,
            text,
            repeat,
            window: Entity::PLACEHOLDER,
        });
    }

    /// Press a key, run one frame, and give what React is sent.
    fn press(&mut self, key_code: KeyCode, logical_key: Key) -> Vec<Sent> {
        self.write(key_code, logical_key, ButtonState::Pressed);
        self.app.update();
        self.sent()
    }

    fn sent(&mut self) -> Vec<Sent> {
        std::iter::from_fn(|| self.out.try_recv().ok())
            .filter_map(|out| match out {
                Outbound::Key { event, path, value } => {
                    Some(Sent::Key(event, path, value["handled"].as_bool().unwrap()))
                }
                Outbound::ElementEvent { id, event, .. } => Some(Sent::Element(id, event)),
                Outbound::UiEvent { event } => Some(Sent::Element(event.id, event.kind)),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn a_key_bubbles_through_the_elements_that_listen() {
    let mut scene = Scene::new();
    assert_eq!(
        scene.press(KeyCode::F5, Key::F5),
        [down(&[FIELD, OUTER], false)]
    );
}

#[test]
fn a_key_the_field_types_is_handled() {
    let mut scene = Scene::new();
    assert_eq!(
        scene.press(KeyCode::KeyA, Key::Character("a".into())),
        [down(&[FIELD, OUTER], true)]
    );
}

#[test]
fn only_listeners_for_that_event_are_on_the_path() {
    let mut scene = Scene::new();
    scene.write(KeyCode::F5, Key::F5, ButtonState::Released);
    scene.app.update();
    assert_eq!(scene.sent(), [up(&[], false)]);
}

/// The key goes to the element that had the focus before it, and first.
#[test]
fn escape_goes_to_the_field_it_blurs() {
    let mut scene = Scene::new();
    assert_eq!(
        scene.press(KeyCode::Escape, Key::Escape),
        [
            down(&[FIELD, OUTER], false),
            Sent::Element(FIELD, "blur".into())
        ]
    );
}

#[test]
fn with_nothing_focused_a_key_has_no_path() {
    let mut scene = Scene::new();
    scene.app.world_mut().resource_mut::<InputFocus>().clear();
    scene.app.update();
    scene.sent();
    assert_eq!(scene.press(KeyCode::F5, Key::F5), [down(&[], false)]);
}

#[test]
fn without_dispatch_keys_still_arrive() {
    let mut scene = Scene::with(|_| {});
    assert_eq!(scene.press(KeyCode::F5, Key::F5), [down(&[], false)]);
}

#[test]
fn without_a_primary_window_keys_still_arrive() {
    let mut scene = Scene::new();
    let mut windows = scene
        .app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>();
    let window = windows.single(scene.app.world()).unwrap();
    scene.app.world_mut().despawn(window);
    assert_eq!(scene.press(KeyCode::F5, Key::F5), [down(&[], false)]);
}

/// Bevy reads the focus once for all of a frame's keys, so F5 still goes to
/// the field that Escape blurs.
#[test]
fn keys_of_one_frame_keep_their_order_and_paths() {
    let mut scene = Scene::new();
    scene.write(KeyCode::Escape, Key::Escape, ButtonState::Pressed);
    scene.write(
        KeyCode::KeyA,
        Key::Character("a".into()),
        ButtonState::Released,
    );
    scene.write(KeyCode::F5, Key::F5, ButtonState::Pressed);
    scene.app.update();
    assert_eq!(
        scene.sent(),
        [
            down(&[FIELD, OUTER], false),
            up(&[], true),
            down(&[FIELD, OUTER], false),
            Sent::Element(FIELD, "blur".into())
        ]
    );
}

/// The key comes first, as in the DOM: a click that unmounts what is around the
/// button must not free the key from it.
#[test]
fn enter_on_a_focused_button_is_handled_and_then_clicks() {
    let mut scene = Scene::new();
    scene.focus(BUTTON);
    scene.sent();
    assert_eq!(
        scene.press(KeyCode::Enter, Key::Enter),
        [down(&[OUTER], true), Sent::Element(BUTTON, "click".into())]
    );
}

#[test]
fn a_key_held_on_a_button_is_handled_until_it_is_released() {
    let mut scene = Scene::new();
    scene.focus(BUTTON);
    scene.press(KeyCode::Space, Key::Space);
    scene.sent();
    scene.write_repeat(KeyCode::Space, Key::Space);
    scene.write(KeyCode::Space, Key::Space, ButtonState::Released);
    scene.app.update();
    assert_eq!(scene.sent(), [down(&[OUTER], true), up(&[], true)]);
}

#[test]
fn a_disabled_button_uses_no_key() {
    let mut scene = Scene::new();
    scene.focus(BUTTON);
    scene.sent();
    let button = ent(&scene.app, BUTTON);
    let mut button = scene.app.world_mut().entity_mut(button);
    button.insert(bevy::ui::InteractionDisabled);
    assert_eq!(
        scene.press(KeyCode::Enter, Key::Enter)[0],
        down(&[OUTER], false)
    );
}

/// A key that arrives after the dispatch ran waits for the next frame's, and
/// is sent once.
#[test]
fn a_late_key_is_sent_once() {
    #[derive(Resource)]
    struct Late(Option<KeyboardInput>);
    fn write(mut late: ResMut<Late>, mut keys: MessageWriter<KeyboardInput>) {
        if let Some(key) = late.0.take() {
            keys.write(key);
        }
    }
    let mut scene = Scene::with(|app| {
        app.add_plugins(InputDispatchPlugin)
            .insert_resource(Late(None))
            .add_systems(Update, write.before(collect_keyboard_events));
    });
    scene.app.insert_resource(Late(Some(KeyboardInput {
        key_code: KeyCode::F5,
        logical_key: Key::F5,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    })));
    scene.app.update();
    scene.app.update();
    scene.app.update();
    assert_eq!(scene.sent(), [down(&[FIELD, OUTER], false)]);
}
