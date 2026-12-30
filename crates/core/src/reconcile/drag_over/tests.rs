//! `onDragEnter` and `onDragLeave` through the op path, real layout and real
//! picking, on an inventory: items that can be dragged, over slots that hear
//! of it.

use bevy::camera::NormalizedRenderTarget;
use bevy::picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::{UiStack, ui_layout_system};
use bevy::window::WindowRef;
use crossbeam_channel::Sender;
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::PointerCapture;
use crate::bridge::JsBridge;
use crate::protocol::{op::Op, outbound::Outbound, outbound::UiEvent};
use crate::reconcile::clip_pick_tests::add_picking;
use crate::reconcile::test_util::{create, op_app_with, update};
use crate::reconcile::{ActiveDrag, apply_js_ops, collect_pointer_events};
use crate::touch_scroll::TouchScrollState;
use crate::transition::layout_tests::{add_layout, root_row};

const MOUSE: PointerId = PointerId::Mouse;
/// A `<surface>`'s pointer, as far as the core can tell.
const VIRTUAL: PointerId = PointerId::Custom(bevy::asset::uuid::Uuid::from_u128(7));
const PRESS: PointerAction = PointerAction::Press(PointerButton::Primary);
const RELEASE: PointerAction = PointerAction::Release(PointerButton::Primary);

/// The middles of the two slots, and a place beside both.
const LEFT: Vec2 = Vec2::new(50.0, 50.0);
const RIGHT: Vec2 = Vec2::new(150.0, 50.0);
const BESIDE: Vec2 = Vec2::new(250.0, 50.0);

struct Ui {
    app: App,
    ops: Sender<Vec<Op>>,
    events: UnboundedReceiver<Outbound>,
    window: Entity,
    /// Each element's name; its id is its place here.
    names: Vec<&'static str>,
}

/// The root and everything in it, back to front (bevy's own is private).
fn stack(
    roots: Query<Entity, (With<Node>, Without<ChildOf>)>,
    children: Query<&Children>,
    mut stack: ResMut<UiStack>,
) {
    stack.uinodes = roots
        .iter()
        .flat_map(|root| std::iter::once(root).chain(children.iter_descendants_depth_first(root)))
        .collect();
    stack.partition = std::iter::once(0..stack.uinodes.len()).collect();
}

fn item() -> Value {
    json!({ "onPointerDown": true, "onPointerMove": true, "onPointerUp": true })
}

fn slot() -> Value {
    json!({ "onDragEnter": true, "onDragLeave": true })
}

impl Ui {
    /// A window with nothing in it.
    fn empty() -> Self {
        let mut window = None;
        let (mut app, ops) = op_app_with(|app| {
            add_layout(app);
            window = Some(add_picking(app));
            app.init_resource::<UiStack>()
                .init_resource::<PointerCapture>()
                .init_resource::<ActiveDrag>()
                .init_resource::<TouchScrollState>()
                .add_systems(Update, collect_pointer_events.before(apply_js_ops))
                .add_systems(PostUpdate, stack.after(ui_layout_system));
        });
        let root = app
            .world_mut()
            .spawn((root_row(), InheritedVisibility::VISIBLE))
            .id();
        let (sender, events) = tokio::sync::mpsc::unbounded_channel();
        let mut bridge = app.world_mut().resource_mut::<JsBridge>();
        bridge.outbound_tx = sender;
        bridge.nodes.insert(0, root);
        Self {
            app,
            ops,
            events,
            window: window.unwrap(),
            names: vec!["root"],
        }
    }

    /// Two slots side by side, 100 px wide and high, and in front of each an
    /// item, 60 px wide and high.
    fn new() -> Self {
        let mut ui = Self::empty();
        ui.add("left", "root", [0, 0, 100], slot());
        ui.add("right", "root", [100, 0, 100], slot());
        ui.add("sword", "root", [20, 20, 60], item());
        ui.add("shield", "root", [120, 20, 60], item());
        ui
    }

    fn id(&self, name: &str) -> u32 {
        self.names.iter().position(|&n| n == name).unwrap() as u32
    }

    /// Adds a square element at `[left, top]` of `parent`, in front of its
    /// other children.
    fn add(
        &mut self,
        name: &'static str,
        parent: &str,
        [left, top, size]: [i32; 3],
        mut props: Value,
    ) {
        let place = json!({ "positionType": "absolute", "left": left, "top": top, "width": size, "height": size });
        match props.get_mut("style").and_then(Value::as_object_mut) {
            Some(style) => style.extend(place.as_object().unwrap().clone()),
            None => props["style"] = place,
        }
        let (id, parent) = (self.names.len() as u32, self.id(parent));
        self.names.push(name);
        self.send(vec![
            create(id, "node", props),
            Op::Append { parent, child: id },
        ]);
    }

    fn send(&mut self, ops: Vec<Op>) {
        self.ops.send(ops).unwrap();
        self.frame();
        // Nothing here propagates visibility, and picking skips what is hidden.
        let world = self.app.world_mut();
        for mut visibility in world.query::<&mut InheritedVisibility>().iter_mut(world) {
            *visibility = InheritedVisibility::VISIBLE;
        }
    }

    fn location(&self, position: Vec2) -> Location {
        Location {
            target: NormalizedRenderTarget::Window(
                WindowRef::Entity(self.window).normalize(None).unwrap(),
            ),
            position,
        }
    }

    /// Queues some input of `pointer`, which comes into being for it.
    fn input(&mut self, pointer: PointerId, position: Vec2, action: PointerAction) {
        let location = self.location(position);
        let world = self.app.world_mut();
        if !world
            .query::<&PointerId>()
            .iter(world)
            .any(|&id| id == pointer)
        {
            world.spawn(pointer);
        }
        if pointer == MOUSE {
            let mut window = world.get_mut::<Window>(self.window).unwrap();
            window.set_cursor_position(Some(position));
        }
        world.write_message(PointerInput::new(pointer, location, action));
    }

    fn move_to(&mut self, pointer: PointerId, position: Vec2) {
        self.input(pointer, position, PointerAction::Move { delta: Vec2::ONE });
    }

    /// Moves `pointer` to `position`, and does `action` there a frame later.
    fn at(&mut self, pointer: PointerId, position: Vec2, action: PointerAction) -> Vec<String> {
        self.move_to(pointer, position);
        let mut events = self.frame();
        self.input(pointer, position, action);
        events.extend(self.frame());
        events
    }

    /// Runs a frame, and returns what it sent as `"<kind> <element>"`.
    fn frame(&mut self) -> Vec<String> {
        self.events()
            .iter()
            .map(|event| format!("{} {}", event.kind, self.names[event.id as usize]))
            .collect()
    }

    fn events(&mut self) -> Vec<UiEvent> {
        self.app.update();
        std::iter::from_fn(|| self.events.try_recv().ok())
            .map(|message| match message {
                Outbound::UiEvent { event } => event,
                other => panic!("expected a UiEvent, got {other:?}"),
            })
            .collect()
    }
}

/// The items take presses and hear nothing of drags, so they don't hide the
/// slots behind them.
#[test]
fn an_element_that_only_takes_presses_lets_a_drag_through() {
    let mut ui = Ui::new();
    assert_eq!(
        ui.at(MOUSE, LEFT, PRESS),
        ["pointerDown sword", "dragEnter left"]
    );
    ui.move_to(MOUSE, RIGHT);
    assert_eq!(
        ui.frame(),
        ["dragLeave left", "dragEnter right", "pointerMove sword"]
    );
    ui.input(MOUSE, RIGHT, RELEASE);
    assert_eq!(ui.frame(), ["pointerUp sword", "dragLeave right"]);
    ui.move_to(MOUSE, LEFT);
    assert!(ui.frame().is_empty(), "the drag is over");
}

/// Positions are within the slot, and the rest is as for the drag's moves.
#[test]
fn drag_events_say_where_and_by_which_button() {
    let mut ui = Ui::new();
    ui.at(MOUSE, LEFT, PRESS);
    ui.move_to(MOUSE, Vec2::new(175.0, 50.0));
    let events = ui.events();
    let entered = events.iter().find(|e| e.kind == "dragEnter").unwrap();
    assert_eq!((entered.x, entered.y), (Some(0.75), Some(0.5)));
    assert_eq!(
        (entered.client_x, entered.client_y),
        (Some(175.0), Some(50.0))
    );
    assert_eq!((entered.button, entered.pointer), (Some(0), Some(MOUSE)));
    assert_eq!(entered.shift_key, Some(false));
}

#[test]
fn areas_take_no_presses() {
    let mut ui = Ui::empty();
    ui.add("chest", "root", [0, 0, 100], item());
    ui.add("slot", "chest", [0, 0, 50], slot());
    assert_eq!(
        ui.at(MOUSE, Vec2::splat(25.0), PRESS),
        ["pointerDown chest", "dragEnter slot"]
    );
}

#[test]
fn a_drag_is_followed_within_one_frame() {
    let mut ui = Ui::new();
    ui.at(MOUSE, LEFT, PRESS);
    ui.move_to(MOUSE, RIGHT);
    ui.input(MOUSE, RIGHT, RELEASE);
    assert_eq!(
        ui.frame(),
        [
            "dragLeave left",
            "dragEnter right",
            "pointerUp sword",
            "dragLeave right"
        ]
    );
}

#[test]
fn returning_to_the_first_area_enters_it_again() {
    let mut ui = Ui::new();
    ui.at(MOUSE, LEFT, PRESS);
    ui.move_to(MOUSE, BESIDE);
    assert_eq!(ui.frame(), ["dragLeave left", "pointerMove sword"]);
    ui.move_to(MOUSE, LEFT);
    assert_eq!(ui.frame(), ["dragEnter left", "pointerMove sword"]);
}

#[test]
fn areas_nest() {
    let mut ui = Ui::empty();
    ui.add("bag", "root", [0, 0, 100], slot());
    ui.add("pocket", "bag", [50, 0, 50], slot());
    ui.add("sword", "root", [200, 0, 50], item());
    ui.at(MOUSE, Vec2::new(225.0, 25.0), PRESS);
    ui.move_to(MOUSE, Vec2::new(25.0, 25.0));
    assert_eq!(ui.frame(), ["dragEnter bag", "pointerMove sword"]);
    ui.move_to(MOUSE, Vec2::new(75.0, 25.0));
    assert_eq!(ui.frame(), ["dragEnter pocket", "pointerMove sword"]);
    ui.move_to(MOUSE, BESIDE);
    assert_eq!(
        ui.frame(),
        ["dragLeave pocket", "dragLeave bag", "pointerMove sword"]
    );
    ui.move_to(MOUSE, Vec2::new(75.0, 25.0));
    assert_eq!(
        ui.frame(),
        ["dragEnter bag", "dragEnter pocket", "pointerMove sword"]
    );
}

#[test]
fn an_area_in_front_takes_over() {
    let mut ui = Ui::new();
    ui.add("popup", "root", [120, 20, 60], slot());
    ui.at(MOUSE, LEFT, PRESS);
    ui.move_to(MOUSE, Vec2::new(110.0, 50.0));
    assert_eq!(
        ui.frame(),
        ["dragLeave left", "dragEnter right", "pointerMove sword"]
    );
    ui.move_to(MOUSE, RIGHT);
    assert_eq!(
        ui.frame(),
        ["dragLeave right", "dragEnter popup", "pointerMove sword"]
    );
}

#[test]
fn a_blocking_element_hides_an_area() {
    let mut ui = Ui::new();
    let blocks = json!({ "style": { "focusPolicy": "block" } });
    ui.add("panel", "root", [120, 20, 60], blocks);
    ui.at(MOUSE, LEFT, PRESS);
    ui.move_to(MOUSE, RIGHT);
    assert_eq!(ui.frame(), ["dragLeave left", "pointerMove sword"]);
}

/// Only the handlers an element has are called.
#[test]
fn an_area_can_have_one_of_the_handlers() {
    let mut ui = Ui::new();
    ui.send(vec![update(
        ui.id("left"),
        "node",
        json!({}),
        &["onDragLeave"],
        &[],
    )]);
    ui.send(vec![update(
        ui.id("right"),
        "node",
        json!({}),
        &["onDragEnter"],
        &[],
    )]);
    assert_eq!(
        ui.at(MOUSE, LEFT, PRESS),
        ["pointerDown sword", "dragEnter left"]
    );
    ui.move_to(MOUSE, RIGHT);
    assert_eq!(ui.frame(), ["pointerMove sword"]);
    ui.move_to(MOUSE, BESIDE);
    assert_eq!(ui.frame(), ["dragLeave right", "pointerMove sword"]);
}

/// A cancelled pointer hovers nothing any more, so the slot is left before the
/// item hears that its drag is over: nothing is dropped there.
#[test]
fn cancelling_leaves_first() {
    let mut ui = Ui::new();
    ui.at(MOUSE, LEFT, PRESS);
    ui.input(MOUSE, LEFT, PointerAction::Cancel);
    assert_eq!(ui.frame(), ["dragLeave left", "pointerUp sword"]);
}

#[test]
fn a_touch_taken_by_scrolling_leaves() {
    let mut ui = Ui::new();
    ui.at(PointerId::Touch(3), LEFT, PRESS);
    ui.app
        .world_mut()
        .resource_mut::<TouchScrollState>()
        .steal_for_test(3);
    assert_eq!(ui.frame(), ["dragLeave left"]);
}

/// Bevy's hover map keeps naming what the mouse was last over.
#[test]
fn outside_the_window_nothing_is_entered() {
    let mut ui = Ui::new();
    ui.at(MOUSE, LEFT, PRESS);
    ui.app
        .world_mut()
        .get_mut::<Window>(ui.window)
        .unwrap()
        .set_cursor_position(None);
    assert_eq!(ui.frame(), ["dragLeave left"]);
    let location = ui.location(LEFT);
    ui.app
        .world_mut()
        .write_message(PointerInput::new(MOUSE, location, RELEASE));
    assert_eq!(ui.frame(), ["pointerUp sword"]);
}

#[test]
fn a_despawned_area_is_forgotten() {
    let mut ui = Ui::new();
    ui.add("popup", "root", [0, 0, 100], slot());
    ui.at(MOUSE, RIGHT, PRESS);
    ui.move_to(MOUSE, LEFT);
    assert_eq!(
        ui.frame(),
        ["dragLeave right", "dragEnter popup", "pointerMove shield"]
    );
    let popup = ui.id("popup");
    ui.ops
        .send(vec![Op::Remove {
            parent: 0,
            child: popup,
        }])
        .unwrap();
    let events: Vec<_> = (0..3).flat_map(|_| ui.frame()).collect();
    assert_eq!(events, ["dragEnter left"]);
}

/// The dragged element can go, and the drag goes on without it.
#[test]
fn a_despawned_item_still_leaves() {
    let mut ui = Ui::new();
    ui.at(MOUSE, LEFT, PRESS);
    let sword = ui.id("sword");
    ui.ops
        .send(vec![Op::Remove {
            parent: 0,
            child: sword,
        }])
        .unwrap();
    assert!(ui.frame().is_empty());
    ui.input(MOUSE, LEFT, RELEASE);
    assert_eq!(ui.frame(), ["dragLeave left"]);
}

#[test]
fn two_fingers_drag_over_two_areas() {
    let mut ui = Ui::new();
    let [one, two] = [1, 2].map(PointerId::Touch);
    assert_eq!(
        ui.at(one, LEFT, PRESS),
        ["pointerDown sword", "dragEnter left"]
    );
    assert_eq!(
        ui.at(two, RIGHT, PRESS),
        ["pointerDown shield", "dragEnter right"]
    );
    ui.move_to(one, BESIDE);
    assert_eq!(ui.frame(), ["dragLeave left", "pointerMove sword"]);
    ui.input(two, RIGHT, RELEASE);
    assert_eq!(ui.frame(), ["pointerUp shield", "dragLeave right"]);
}

/// A `<surface>`'s pointer is moved out of the way in the frame its press
/// ends, before anything is picked.
#[test]
fn a_parked_pointer_ends_its_drag_where_it_was() {
    let mut ui = Ui::new();
    ui.at(VIRTUAL, LEFT, PRESS);
    ui.move_to(VIRTUAL, RIGHT);
    ui.frame();
    ui.input(VIRTUAL, RIGHT, RELEASE);
    ui.move_to(VIRTUAL, Vec2::splat(-1.0));
    assert_eq!(ui.frame(), ["pointerUp sword", "dragLeave right"]);
}

#[test]
fn without_a_drag_nothing_is_sent() {
    let mut ui = Ui::new();
    ui.move_to(MOUSE, LEFT);
    assert!(ui.frame().is_empty(), "no button is down");
    // In a slot, beside its item.
    assert!(ui.at(MOUSE, Vec2::splat(5.0), PRESS).is_empty());
    ui.move_to(MOUSE, RIGHT);
    assert!(ui.frame().is_empty(), "nothing took the press");
}
