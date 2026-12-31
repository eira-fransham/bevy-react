//! The anchor styles through the op path and real layout, on a party of
//! rows and health bars.

use super::*;
use crate::bridge::JsBridge;
use crate::bridge::ReactInteraction;
use crate::protocol::op::Op;
use crate::reconcile::test_util::{create, ent, op_app_manual_time_with, update};
use crate::reconcile::{apply_interaction_styles, apply_js_ops};
use crate::transition::layout_tests::add_layout;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use crossbeam_channel::Sender;
use serde_json::{Value, json};

struct Ui {
    app: App,
    ops: Sender<Vec<Op>>,
}

const ROOT: u32 = 1;
const COLUMN: u32 = 2;
const VIEW: u32 = 3;
const BAR: u32 = 20;

impl Ui {
    /// Three rows of 20, 40 and 30 px, ids 11 to 13, in a column named
    /// `--party`, and beside it an empty view, a pixel of border around it.
    fn new() -> Self {
        let (mut app, ops) = op_app_manual_time_with(|app| {
            add_layout(app);
            crate::anchored::add_anchoring(app);
            app.add_systems(
                PostUpdate,
                crate::fixed::sync_fixed_nodes.before(ui_layout_system),
            );
            app.add_systems(Update, apply_interaction_styles.after(apply_js_ops));
        });
        let window = app
            .world_mut()
            .spawn(crate::transition::layout_tests::root_row())
            .id();
        app.world_mut()
            .resource_mut::<JsBridge>()
            .nodes
            .insert(0, window);
        let mut ui = Self { app, ops };
        ui.add(ROOT, 0, json!({ "style": { "width": 500, "height": 100 } }));
        let column = json!({ "flexDirection": "column", "width": 100, "anchorName": "--party" });
        ui.add(COLUMN, ROOT, json!({ "style": column }));
        ui.add(
            VIEW,
            ROOT,
            json!({ "style": { "width": 200, "border": 1 } }),
        );
        for (id, height) in [(11, 20), (12, 40), (13, 30)] {
            let style =
                json!({ "height": height, "flexShrink": 0, "anchorName": format!("--row-{id}") });
            ui.add(id, COLUMN, json!({ "style": style }));
        }
        ui
    }

    fn add(&mut self, id: u32, parent: u32, props: Value) {
        self.send(vec![
            create(id, "node", props),
            Op::Append { parent, child: id },
        ]);
    }

    fn send(&mut self, ops: Vec<Op>) {
        self.ops.send(ops).unwrap();
        self.app.update();
    }

    /// A bar in the view, that follows the second row with `more` styles.
    fn add_bar(&mut self, more: Value) {
        self.add(BAR, VIEW, bar("--row-12", more));
    }

    fn style(&mut self, id: u32, style: Value, unset: &[&str]) {
        self.send(vec![update(
            id,
            "node",
            json!({ "style": style }),
            &[],
            unset,
        )]);
    }

    fn rect(&self, id: u32) -> Rect {
        let entity = self.app.world().entity(ent(&self.app, id));
        Rect::from_center_size(
            entity.get::<UiGlobalTransform>().unwrap().translation,
            entity.get::<ComputedNode>().unwrap().size,
        )
    }

    fn rows(&self, id: u32) -> (f32, f32) {
        let rect = self.rect(id);
        (rect.min.y, rect.max.y)
    }
}

fn bar(anchor: &str, more: Value) -> Value {
    let mut style = json!({
        "positionType": "absolute",
        "positionAnchor": anchor,
        "positionArea": "center span-all",
        "width": 30,
    });
    for (key, value) in more.as_object().unwrap() {
        style[key] = value.clone();
    }
    json!({ "style": style })
}

#[test]
fn each_area_says_which_axes_follow() {
    let (row, height) = (Rect::new(0.0, 20.0, 100.0, 60.0), 9.0);
    for (area, expected) in [
        ("center span-all", Rect::new(104.0, 20.0, 134.0, 60.0)),
        ("span-all center", Rect::new(0.0, 4.0, 30.0, 4.0 + height)),
        ("center", Rect::new(0.0, 20.0, 30.0, 60.0)),
        ("top", Rect::new(104.0, 4.0, 134.0, 4.0 + height)),
    ] {
        let mut ui = Ui::new();
        let mut style = json!({ "positionArea": area });
        if !area.starts_with("center") {
            style["height"] = json!(height);
            style["top"] = json!(3);
        }
        if area != "span-all center" && area != "center" {
            style["left"] = json!(3);
        }
        ui.add_bar(style);
        assert_eq!(ui.rect(12), row);
        assert_eq!(ui.rect(BAR), expected, "{area}");
    }
}

#[test]
fn what_is_not_a_name_or_an_area_warns() {
    use crate::diag::{take_decode_warnings, test_lock};
    let _lock = test_lock();
    let decoded = |style: Value| {
        let _ = take_decode_warnings();
        create(1, "node", json!({ "style": style }));
        take_decode_warnings()
            .into_iter()
            .map(|warning| warning.value)
            .collect::<Vec<_>>()
    };
    for key in ["anchorName", "positionAnchor"] {
        assert_eq!(decoded(json!({ key: "row" })), ["row"]);
        assert_eq!(decoded(json!({ key: "--" })), ["--"]);
        assert!(decoded(json!({ key: "--row" })).is_empty());
        assert!(decoded(json!({ key: null })).is_empty());
    }
    assert_eq!(decoded(json!({ "positionArea": "top" })), ["top"]);
    assert_eq!(
        decoded(json!({ "positionArea": "center center" })),
        ["center center"]
    );
    assert!(decoded(json!({ "positionArea": "span-all center" })).is_empty());
}

#[test]
fn a_name_that_nothing_has_is_missing_until_something_does() {
    let mut ui = Ui::new();
    ui.add(BAR, VIEW, bar("--boss", json!({})));
    assert_eq!(ui.rows(BAR), (1.0, 1.0));
    ui.style(13, json!({ "anchorName": "--boss" }), &[]);
    assert_eq!(ui.rows(BAR), (60.0, 90.0));
    ui.style(13, json!({}), &["anchorName"]);
    assert_eq!(ui.rows(BAR), (1.0, 1.0));
}

#[test]
fn insets_on_a_followed_axis_are_ignored_and_warned_of() {
    use crate::diag::{arm_runtime, take_runtime_warnings, test_lock};
    let _lock = test_lock();
    arm_runtime();
    let _ = take_runtime_warnings();
    let mut ui = Ui::new();
    let warned = || {
        take_runtime_warnings()
            .into_iter()
            .filter(|warning| warning.kind == "positionArea")
            .count()
    };
    ui.add_bar(json!({ "left": 5, "top": "auto" }));
    assert_eq!(warned(), 0);
    ui.style(BAR, json!({ "top": 5 }), &[]);
    assert_eq!(ui.rows(BAR), (20.0, 60.0));
    assert_eq!(warned(), 1);
}

#[test]
fn of_two_anchors_with_a_name_the_last_in_the_tree_counts() {
    let mut ui = Ui::new();
    ui.style(13, json!({ "anchorName": "--row-12" }), &[]);
    ui.add_bar(json!({}));
    assert_eq!(ui.rows(BAR), ui.rows(13));
    // React moves an element by inserting it again.
    ui.send(vec![Op::Insert {
        parent: COLUMN,
        child: 13,
        before: 11,
    }]);
    assert_eq!(ui.rows(13), (0.0, 30.0));
    assert_eq!(ui.rows(BAR), (50.0, 90.0));
    assert_eq!(ui.rows(BAR), ui.rows(12));
    // One that isn't shown doesn't count.
    ui.style(12, json!({ "display": "none" }), &[]);
    assert_eq!(ui.rows(BAR), ui.rows(13));
}

#[test]
fn a_name_in_another_window_is_not_this_one() {
    let mut ui = Ui::new();
    let world = ui.app.world_mut();
    let camera = world.query::<&Camera>().single(world).unwrap().clone();
    let camera = Camera {
        order: -1,
        ..camera
    };
    let camera = world.spawn((Camera2d, camera)).id();
    let window = (Node::default(), UiTargetCamera(camera));
    let window = world.spawn(window).id();
    world.resource_mut::<JsBridge>().nodes.insert(30, window);
    let elsewhere = json!({ "style": { "height": 5, "anchorName": "--row-12" } });
    ui.add(31, 30, elsewhere);
    ui.add_bar(json!({}));
    assert_eq!(ui.rows(BAR), (20.0, 60.0));
    ui.style(12, json!({}), &["anchorName"]);
    assert_eq!(ui.rows(BAR), (1.0, 1.0));
}

#[test]
fn an_anchor_or_a_follower_inside_a_follower_is_missing() {
    let mut ui = Ui::new();
    ui.add_bar(json!({}));
    ui.add(
        21,
        BAR,
        json!({ "style": { "height": 5, "anchorName": "--inside" } }),
    );
    ui.add(22, VIEW, bar("--inside", json!({})));
    ui.add(23, BAR, bar("--row-11", json!({})));
    assert_eq!(ui.rows(22), (1.0, 1.0));
    assert_eq!(ui.rows(23).0, 20.0);
    assert_eq!(ui.rect(23).height(), 0.0);
}

#[test]
fn an_anchor_that_scrolls_is_followed() {
    let mut ui = Ui::new();
    ui.style(COLUMN, json!({ "overflowY": "scroll", "height": 50 }), &[]);
    ui.add_bar(json!({}));
    let column = ent(&ui.app, COLUMN);
    ui.app
        .world_mut()
        .entity_mut(column)
        .insert(ScrollPosition(Vec2::new(0.0, 15.0)));
    ui.app.update();
    assert_eq!(ui.rows(12), (5.0, 45.0));
    assert_eq!(ui.rows(BAR), (5.0, 45.0));
}

#[test]
fn both_styles_are_needed() {
    for missing in ["positionAnchor", "positionArea"] {
        let mut ui = Ui::new();
        ui.add_bar(json!({ "top": 3, "height": 9, missing: null }));
        assert_eq!(ui.rows(BAR), (4.0, 13.0), "without {missing}");
    }
}

#[test]
fn only_an_absolute_element_follows() {
    let mut ui = Ui::new();
    ui.add_bar(json!({ "positionType": "relative", "top": 3, "height": 9 }));
    assert_eq!(ui.rows(BAR), (4.0, 13.0));
    ui.style(
        BAR,
        json!({ "positionType": "fixed", "left": 7 }),
        &["top", "height"],
    );
    assert_eq!(ui.rect(BAR), Rect::new(7.0, 20.0, 37.0, 60.0));
}

#[test]
fn no_longer_following_restores_the_insets() {
    let mut ui = Ui::new();
    ui.add_bar(json!({ "height": 9 }));
    assert_eq!(ui.rows(BAR).0, 20.0);
    ui.style(BAR, json!({ "top": 5 }), &["positionArea"]);
    assert_eq!(ui.rows(BAR), (6.0, 15.0));
    // And without any of its own.
    ui.style(BAR, json!({ "positionArea": "center span-all" }), &["top"]);
    assert_eq!(ui.rows(BAR).0, 20.0);
    ui.style(BAR, json!({}), &["positionAnchor"]);
    assert_eq!(ui.rows(BAR), (1.0, 10.0));
}

#[test]
fn hover_style_can_change_the_anchor() {
    let mut ui = Ui::new();
    let mut props = bar("--row-12", json!({}));
    props["hoverStyle"] = json!({ "positionAnchor": "--row-13" });
    ui.add(BAR, VIEW, props);
    let bar = ent(&ui.app, BAR);
    for (interaction, row) in [
        (ReactInteraction::Hovered, 13),
        (ReactInteraction::None, 12),
    ] {
        ui.app.world_mut().entity_mut(bar).insert(interaction);
        ui.app.update();
        assert_eq!(ui.rows(BAR), ui.rows(row));
    }
}

#[derive(Resource, Default)]
struct Changed(Vec<Entity>);

#[test]
fn a_repaint_leaves_the_layout_alone() {
    let mut ui = Ui::new();
    ui.app.init_resource::<Changed>();
    ui.app.add_systems(
        Last,
        |nodes: Query<Entity, bevy::prelude::Changed<Node>>, mut changed: ResMut<Changed>| {
            changed.0 = nodes.iter().collect();
        },
    );
    ui.add_bar(json!({}));
    assert!(!ui.app.world().resource::<Changed>().0.is_empty());
    ui.style(BAR, json!({ "backgroundColor": "red" }), &[]);
    assert!(ui.app.world().resource::<Changed>().0.is_empty());
    assert_eq!(ui.rows(BAR), (20.0, 60.0));
    // One that does change the layout doesn't lose the place for a pass.
    ui.style(BAR, json!({ "width": 31 }), &[]);
    assert_eq!(ui.rows(BAR), (20.0, 60.0));
}

#[test]
fn a_layout_transition_eases_to_the_anchor() {
    use crate::transition::layout_tests::step;
    let mut ui = Ui::new();
    let easing = json!({ "layout": { "duration": 1000, "easing": "linear" } });
    ui.add(21, VIEW, bar("--row-12", json!({ "transition": easing })));
    ui.add_bar(json!({}));
    ui.ops
        .send(vec![update(
            11,
            "node",
            json!({ "style": { "height": 30 } }),
            &[],
            &[],
        )])
        .unwrap();
    step(&mut ui.app, 0.0);
    assert_eq!(ui.rows(BAR), (30.0, 70.0));
    assert_eq!(ui.rect(21).center().y, 40.0);
    step(&mut ui.app, 0.5);
    assert!((ui.rect(21).center().y - 45.0).abs() < 0.1);
    step(&mut ui.app, 1.0);
    assert_eq!(ui.rows(21), (30.0, 70.0));
}

/// The whole party is one anchor, whatever is in it.
#[test]
fn a_container_is_an_anchor_as_large_as_what_it_holds() {
    let mut ui = Ui::new();
    ui.style(COLUMN, json!({ "alignSelf": "flexStart" }), &[]);
    ui.add(BAR, VIEW, bar("--party", json!({})));
    assert_eq!(ui.rows(BAR), (0.0, 90.0));
    ui.send(vec![Op::Remove {
        parent: COLUMN,
        child: 12,
    }]);
    assert_eq!(ui.rows(BAR), (0.0, 50.0));
}

/// Between an app's own nodes and React's, say.
#[cfg(feature = "ghost_nodes")]
#[test]
fn an_anchor_under_a_ghost_is_found() {
    let mut ui = Ui::new();
    ui.add_bar(json!({}));
    let ghost = ui
        .app
        .world_mut()
        .spawn(bevy::ui::experimental::GhostNode)
        .id();
    let [column, row] = [COLUMN, 12].map(|id| ent(&ui.app, id));
    ui.app.world_mut().entity_mut(ghost).insert(ChildOf(column));
    ui.app.world_mut().entity_mut(row).insert(ChildOf(ghost));
    ui.app.update();
    assert_eq!(ui.rows(12), (50.0, 90.0));
    assert_eq!(ui.rows(BAR), (50.0, 90.0));
}
