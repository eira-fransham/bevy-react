//! Followers under real layout ([`layout_app`]), compared by where they and
//! their anchors end up in the window, after one update.

use super::*;
use crate::transition::layout_tests::layout_app;
use bevy::ui::{
    ComputedNode, ContentSize, FixedMeasure, LayoutConfig, NodeMeasure, UiGlobalTransform,
};

fn app() -> App {
    let mut app = layout_app();
    add_anchoring(&mut app);
    app
}

const Y: (bool, bool) = (false, true);
const X: (bool, bool) = (true, false);

fn following(anchor: Entity, (x, y): (bool, bool)) -> Anchored {
    Anchored {
        anchor: Some(anchor),
        x,
        y,
    }
}

fn px(width: f32, height: f32) -> Node {
    Node {
        width: Val::Px(width),
        height: Val::Px(height),
        flex_shrink: 0.0,
        ..default()
    }
}

/// An absolute node 30 px wide that begins 7 px from its parent's left.
fn absolute() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(7.0),
        width: Val::Px(30.0),
        ..default()
    }
}

fn spawn(app: &mut App, bundle: impl Bundle, parent: Entity) -> Entity {
    app.world_mut().spawn((bundle, ChildOf(parent))).id()
}

/// A window-sized row of a column, whose rows are 20, 40 and 30 px high, and
/// an empty view with a border, 5 px down.
struct Party {
    column: Entity,
    rows: [Entity; 3],
    view: Entity,
}

fn party(app: &mut App) -> Party {
    let root = app
        .world_mut()
        .spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        })
        .id();
    let column = spawn(
        app,
        Node {
            flex_direction: FlexDirection::Column,
            ..px(100.0, 90.0)
        },
        root,
    );
    let rows = [20.0, 40.0, 30.0].map(|height| spawn(app, px(100.0, height), column));
    let view = spawn(
        app,
        Node {
            margin: UiRect::top(Val::Px(5.0)),
            border: UiRect::all(Val::Px(3.0)),
            ..px(200.0, 50.0)
        },
        root,
    );
    Party { column, rows, view }
}

/// In the window, in physical pixels.
fn rect(app: &App, entity: Entity) -> Rect {
    let entity = app.world().entity(entity);
    Rect::from_center_size(
        entity.get::<UiGlobalTransform>().unwrap().translation,
        entity.get::<ComputedNode>().unwrap().size,
    )
}

fn rows_of(app: &App, entity: Entity) -> (f32, f32) {
    let rect = rect(app, entity);
    (rect.min.y, rect.max.y)
}

fn node_mut(app: &mut App, entity: Entity) -> Mut<'_, Node> {
    app.world_mut().get_mut(entity).unwrap()
}

#[test]
fn a_follower_spans_its_anchor_in_the_same_frame() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    let bar = spawn(&mut app, (absolute(), following(rows[1], Y)), view);
    app.update();
    assert_eq!(rows_of(&app, bar), (20.0, 60.0));
    node_mut(&mut app, rows[1]).height = Val::Px(55.0);
    app.update();
    assert_eq!(rows_of(&app, bar), (20.0, 75.0));
    node_mut(&mut app, rows[0]).height = Val::Px(25.0);
    app.update();
    assert_eq!(rows_of(&app, bar), rows_of(&app, rows[1]));
    assert_eq!(rows_of(&app, bar).0, 25.0);
    // To another anchor.
    app.world_mut()
        .entity_mut(bar)
        .insert(following(rows[2], Y));
    app.update();
    assert_eq!(rows_of(&app, bar), rows_of(&app, rows[2]));
}

#[test]
fn each_axis_follows_by_itself() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    let own = Node {
        top: Val::Px(11.0),
        height: Val::Px(13.0),
        ..absolute()
    };
    let without_y = Node {
        top: Val::Auto,
        height: Val::Auto,
        ..own.clone()
    };
    let without_x = Node {
        left: Val::Auto,
        width: Val::Auto,
        ..own
    };
    let neither = Node {
        left: Val::Auto,
        width: Val::Auto,
        ..without_y.clone()
    };
    let on_y = spawn(&mut app, (without_y, following(rows[1], Y)), view);
    let on_x = spawn(&mut app, (without_x, following(rows[1], X)), view);
    let both = spawn(&mut app, (neither, following(rows[1], (true, true))), view);
    app.update();
    let [view, row] = [view, rows[1]].map(|entity| rect(&app, entity));
    let left = view.min.x + 3.0 + 7.0;
    let top = view.min.y + 3.0 + 11.0;
    assert_eq!(
        rect(&app, on_y),
        Rect::new(left, row.min.y, left + 30.0, row.max.y)
    );
    assert_eq!(
        rect(&app, on_x),
        Rect::new(row.min.x, top, row.max.x, top + 13.0)
    );
    assert_eq!(rect(&app, both), row);
}

#[test]
fn margins_inset_a_follower() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    let bars = [AlignSelf::Auto, AlignSelf::Stretch].map(|align_self| {
        let node = Node {
            margin: UiRect::vertical(Val::Px(2.0)),
            align_self,
            ..absolute()
        };
        spawn(&mut app, (node, following(rows[1], Y)), view)
    });
    app.update();
    for bar in bars {
        assert_eq!(rows_of(&app, bar), (22.0, 58.0));
    }
}

/// Scrolls `entity` down by `by`.
fn scroll(app: &mut App, entity: Entity, by: f32) {
    node_mut(app, entity).overflow = Overflow::scroll_y();
    app.world_mut()
        .entity_mut(entity)
        .insert(ScrollPosition(Vec2::new(0.0, by)));
}

#[test]
fn the_parents_border_and_scroll_are_allowed_for() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    spawn(&mut app, px(10.0, 400.0), view);
    let bar = spawn(&mut app, (absolute(), following(rows[1], Y)), view);
    let ignoring = (IgnoreScroll(BVec2::TRUE), following(rows[1], Y));
    let sticky = spawn(&mut app, (absolute(), ignoring), view);
    scroll(&mut app, view, 17.0);
    node_mut(&mut app, view).scrollbar_width = 6.0;
    app.update();
    // As they are drawn. One in the scrolled content was laid out lower.
    assert_eq!(rows_of(&app, bar), (20.0, 60.0));
    assert_eq!(rows_of(&app, sticky), (20.0, 60.0));
    assert_eq!(node_mut(&mut app, view).overflow.y, OverflowAxis::Scroll);
}

#[test]
fn an_anchor_in_a_scroll_container_is_followed() {
    let mut app = app();
    let party = party(&mut app);
    let bar = spawn(
        &mut app,
        (absolute(), following(party.rows[1], Y)),
        party.view,
    );
    node_mut(&mut app, party.column).height = Val::Px(50.0);
    for by in [0.0, 12.0, 30.0] {
        scroll(&mut app, party.column, by);
        app.update();
        assert_eq!(rows_of(&app, bar), (20.0 - by, 60.0 - by));
    }
}

#[test]
fn a_missing_anchor_leaves_the_insets_automatic() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    let bar = spawn(&mut app, (absolute(), following(rows[1], Y)), view);
    let icon = spawn(&mut app, px(5.0, 5.0), rows[2]);
    let insets = |app: &App| {
        let node = app.world().get::<Node>(bar).unwrap();
        (node.top, node.bottom)
    };
    let missing = (Val::Auto, Val::Auto);
    app.update();
    assert_ne!(insets(&app), missing);

    app.world_mut().get_mut::<Anchored>(bar).unwrap().anchor = None;
    app.update();
    assert_eq!(insets(&app), missing);
    // At the top of the view, inside its border.
    assert_eq!(rows_of(&app, bar), (8.0, 8.0));

    app.world_mut().entity_mut(bar).insert(following(icon, Y));
    app.update();
    assert_ne!(insets(&app), missing);
    node_mut(&mut app, rows[2]).display = Display::None;
    app.update();
    assert_eq!(insets(&app), missing);

    app.world_mut()
        .entity_mut(bar)
        .insert(following(rows[1], Y));
    app.update();
    assert_ne!(insets(&app), missing);
    app.world_mut().entity_mut(rows[1]).despawn();
    app.update();
    assert_eq!(insets(&app), missing);
}

#[test]
fn an_anchor_on_another_camera_is_missing() {
    let mut app = app();
    let Party { view, .. } = party(&mut app);
    let world = app.world_mut();
    let mut cameras = world.query::<&Camera>();
    let camera = cameras.single(world).unwrap().clone();
    let camera = world
        .spawn((
            Camera2d,
            Camera {
                order: -1,
                ..camera
            },
        ))
        .id();
    let elsewhere = world.spawn((px(10.0, 90.0), UiTargetCamera(camera))).id();
    let bar = spawn(&mut app, (absolute(), following(elsewhere, Y)), view);
    app.update();
    assert_eq!(app.world().get::<Node>(bar).unwrap().bottom, Val::Auto);
    assert_eq!(rect(&app, elsewhere).height(), 90.0);
}

#[test]
fn what_follows_cannot_be_followed_and_holds_no_followers() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    let bar = spawn(&mut app, (absolute(), following(rows[1], Y)), view);
    let inside = spawn(&mut app, px(5.0, 5.0), bar);
    let nested = spawn(&mut app, (absolute(), following(rows[0], Y)), bar);
    let of_a_follower = spawn(&mut app, (absolute(), following(bar, Y)), view);
    let of_its_child = spawn(&mut app, (absolute(), following(inside, Y)), view);
    app.update();
    for follower in [nested, of_a_follower, of_its_child] {
        assert_eq!(app.world().get::<Node>(follower).unwrap().top, Val::Auto);
    }
    // Only an absolute node follows, so another with the component counts for nothing.
    node_mut(&mut app, bar).position_type = PositionType::Relative;
    app.update();
    assert_eq!(rows_of(&app, nested), (0.0, 20.0));
}

#[test]
fn a_node_that_is_not_absolute_keeps_its_insets() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    let node = Node {
        top: Val::Px(4.0),
        ..px(10.0, 10.0)
    };
    let bar = spawn(&mut app, (node, following(rows[1], Y)), view);
    app.update();
    assert_eq!(rows_of(&app, bar), (12.0, 22.0));
}

#[test]
fn transforms_are_ignored() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    let bar = spawn(&mut app, (absolute(), following(rows[1], Y)), view);
    let turned = UiTransform {
        rotation: Rot2::degrees(30.0),
        translation: Val2::px(5.0, 50.0),
        ..default()
    };
    app.world_mut().entity_mut(rows[1]).insert(turned);
    app.update();
    assert_eq!(rows_of(&app, bar), (20.0, 60.0));
}

#[test]
fn a_fixed_node_can_follow() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    let bar = spawn(
        &mut app,
        (absolute(), FixedNode, following(rows[1], Y)),
        view,
    );
    app.update();
    assert_eq!(rect(&app, bar), Rect::new(7.0, 20.0, 37.0, 60.0));
}

/// A leaf that is measured, as text is. Bevy takes the measure as it reads it.
fn measured(width: f32, height: f32) -> ContentSize {
    let mut content = ContentSize::default();
    content.set(NodeMeasure::Fixed(FixedMeasure {
        size: Vec2::new(width, height),
    }));
    content
}

#[test]
fn text_keeps_its_size() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    spawn(&mut app, (absolute(), following(rows[1], Y)), view);
    let node = Node {
        align_self: AlignSelf::FlexStart,
        flex_shrink: 0.0,
        ..default()
    };
    let text = spawn(&mut app, (node, measured(80.0, 30.0)), rows[0]);
    for _ in 0..2 {
        app.update();
        assert_eq!(rect(&app, text).size(), Vec2::new(80.0, 30.0));
        // So that there is a second pass on both.
        node_mut(&mut app, rows[1]).height = Val::Px(44.0);
    }
}

#[test]
fn a_child_replaced_in_one_frame_is_still_laid_out() {
    let mut app = app();
    let Party { rows, view, .. } = party(&mut app);
    let bar = spawn(&mut app, (absolute(), following(rows[0], Y)), view);
    let old = spawn(&mut app, px(30.0, 10.0), rows[2]);
    app.update();
    app.world_mut().entity_mut(old).despawn();
    let new = spawn(&mut app, px(30.0, 10.0), rows[2]);
    // With a second pass in the same frame.
    node_mut(&mut app, rows[0]).height = Val::Px(25.0);
    app.update();
    assert_eq!(rows_of(&app, bar), (0.0, 25.0));
    node_mut(&mut app, new).width = Val::Px(45.0);
    app.update();
    assert_eq!(rect(&app, new).width(), 45.0);
}

/// With places between pixels, and with everything rounded or nothing.
#[test]
fn scales_line_up() {
    for rounding in [true, false] {
        for scale in [
            1.0, 1.1, 1.15, 1.25, 1.3333334, 1.5, 1.6666666, 1.75, 2.0, 2.25, 2.625, 3.5,
        ] {
            let mut app = app();
            app.insert_resource(UiScale(scale));
            let Party { rows, view, .. } = party(&mut app);
            let root = app.world().get::<ChildOf>(view).unwrap().parent();
            app.world_mut().entity_mut(root).insert(LayoutConfig {
                use_rounding: rounding,
            });
            for (row, height) in rows.iter().zip([21.3, 40.4, 30.7]) {
                node_mut(&mut app, *row).height = Val::Px(height);
            }
            let bars = rows.map(|row| spawn(&mut app, (absolute(), following(row, Y)), view));
            // Half a pixel off at some scales.
            for top in (0..60).map(|i| i as f32 * 0.4) {
                node_mut(&mut app, view).margin.top = Val::Px(top);
                app.update();
                for (bar, row) in bars.into_iter().zip(rows) {
                    let ((from, to), (top, bottom)) = (rows_of(&app, bar), rows_of(&app, row));
                    let off = (from - top).abs().max((to - bottom).abs());
                    let most = if rounding { 0.0 } else { 0.001 };
                    assert!(off <= most, "{off} px off at {scale}, rounding {rounding}");
                }
            }
        }
    }
}

/// Margins that end halfway between two pixels round the same way beside every row.
#[test]
fn margins_round_alike() {
    for (scale, margin) in [
        (1.25, 2.0),
        (1.5, 1.0),
        (2.5, 1.0),
        (1.1, 5.0),
        (1.75, 2.0),
        (3.5, 1.0),
        (2.25, 2.0),
        (2.625, 4.0),
    ] {
        let mut app = app();
        app.insert_resource(UiScale(scale));
        let Party { column, view, .. } = party(&mut app);
        let node = Node {
            margin: UiRect::vertical(Val::Px(margin)),
            ..absolute()
        };
        let pairs: Vec<_> = (0..40)
            .map(|_| {
                let row = spawn(&mut app, px(100.0, 13.0), column);
                let bar = spawn(&mut app, (node.clone(), following(row, Y)), view);
                (row, bar)
            })
            .collect();
        app.update();
        // Half a pixel below a whole one, always the next.
        let gap = (margin * scale + 0.5).floor();
        for (row, bar) in pairs {
            let (row, bar) = (rows_of(&app, row), rows_of(&app, bar));
            assert_eq!(bar.0 - row.0, gap, "at {scale}: {row:?} and {bar:?}");
        }
    }
}

#[derive(Resource, Default)]
struct Changes(usize);

#[test]
fn nothing_changed_lays_out_once() {
    let mut app = app();
    app.insert_resource(UiScale(1.25));
    let Party { rows, view, .. } = party(&mut app);
    for row in rows {
        spawn(&mut app, (absolute(), following(row, Y)), view);
    }
    app.init_resource::<Changes>();
    app.add_systems(
        Last,
        |nodes: Query<(), Changed<Node>>, mut changes: ResMut<Changes>| {
            changes.0 = nodes.iter().count();
        },
    );
    app.update();
    assert_ne!(app.world().resource::<Changes>().0, 0);
    for _ in 0..3 {
        app.update();
        assert_eq!(app.world().resource::<Changes>().0, 0);
    }
}

/// Bevy lays out what is under a ghost node as if it were in the ghost's
/// parent, here on both sides.
#[cfg(feature = "ghost_nodes")]
#[test]
fn ghosts_between_nodes_change_nothing() {
    use bevy::ui::experimental::GhostNode;

    let mut app = app();
    let Party { column, view, .. } = party(&mut app);
    let ghost = spawn(&mut app, GhostNode, column);
    let row = spawn(&mut app, px(100.0, 25.0), ghost);
    let ghost = spawn(&mut app, GhostNode, view);
    let bar = spawn(&mut app, (absolute(), following(row, Y)), ghost);
    app.update();
    // The column is 90 px high, all of which the rows above fill.
    assert_eq!(rows_of(&app, row), (90.0, 115.0));
    assert_eq!(rows_of(&app, bar), (90.0, 115.0));

    node_mut(&mut app, row).height = Val::Px(35.0);
    app.update();
    assert_eq!(rows_of(&app, bar), (90.0, 125.0));
}

/// Both passes read of the ghosts that were removed in this frame.
#[cfg(feature = "ghost_nodes")]
#[test]
fn a_ghost_that_becomes_a_node_keeps_its_children() {
    use bevy::ui::experimental::GhostNode;

    let mut app = app();
    let Party { column, view, .. } = party(&mut app);
    let ghost = spawn(&mut app, GhostNode, column);
    let row = spawn(&mut app, px(100.0, 25.0), ghost);
    let bar = spawn(&mut app, (absolute(), following(row, Y)), view);
    app.update();

    app.world_mut()
        .entity_mut(ghost)
        .remove::<GhostNode>()
        .insert(Node {
            padding: UiRect::top(Val::Px(10.0)),
            ..px(100.0, 50.0)
        });
    app.update();
    assert_eq!(rows_of(&app, row), (100.0, 125.0));
    assert_eq!(rows_of(&app, bar), (100.0, 125.0));
}
