//! Tests of `preserveAspectRatio="none"` and `vectorEffect`, which draw a
//! shape the same whatever the element's size: the real ops, raster and
//! picking, on a drawing 10 units wide and 1 high in a box of 100 by 50
//! logical pixels.

use bevy::camera::{Camera, ImageRenderTarget, NormalizedRenderTarget};
use bevy::ecs::system::RunSystemOnce;
use bevy::picking::backend::{HitData, PointerHits};
use bevy::picking::pointer::{Location, PointerId, PointerLocation, PointerMap};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use serde_json::{Value, json};

use crate::op_tests::{create_kind, update_kind};
use crate::pick::{SvgPointerShapeHits, refine_svg_pointer_hits};
use crate::raster_tests::{jsx_app, texel};
use bevy_react_core::protocol::{ROOT_ID, op::Op};
use bevy_react_core::test_util::ent;

const BOX: Vec2 = Vec2::new(100.0, 50.0);

/// The app, a drawing in it, and how many physical pixels a logical one is.
struct Drawing {
    app: App,
    ops: crossbeam_channel::Sender<Vec<Op>>,
    scale: f32,
}

impl Drawing {
    /// Draws an `<svg>` (node 1) with `svg`'s attributes and `shapes`, which
    /// are nodes 2 and up, each the child of the node it names.
    fn new(scale: f32, svg: Value, shapes: &[(u32, &str, Value)]) -> Self {
        let (app, ops) = jsx_app();
        let mut drawing = Self { app, ops, scale };
        drawing.app.init_resource::<PointerMap>();
        drawing.app.init_resource::<Messages<PointerHits>>();
        drawing.app.init_resource::<SvgPointerShapeHits>();
        let mut batch = vec![
            create_kind(1, "svg", svg),
            Op::Append {
                parent: ROOT_ID,
                child: 1,
            },
        ];
        for (id, (parent, kind, attrs)) in (2..).zip(shapes) {
            batch.push(create_kind(id, kind, attrs.clone()));
            batch.push(Op::Append {
                parent: *parent,
                child: id,
            });
        }
        drawing.send(batch);
        let root = drawing.root();
        drawing.app.world_mut().entity_mut(root).insert((
            ComputedNode {
                size: BOX * scale,
                inverse_scale_factor: scale.recip(),
                ..default()
            },
            UiGlobalTransform::from_translation(BOX * scale / 2.0),
        ));
        drawing.app.update();
        drawing
    }

    fn send(&mut self, batch: Vec<Op>) {
        self.ops.send(batch).unwrap();
        self.app.update();
    }

    fn root(&self) -> Entity {
        ent(&self.app, 1)
    }

    /// Whether a physical pixel is painted.
    fn painted(&self, x: u32, y: u32) -> bool {
        texel(&self.app, self.root(), x, y)[3] > 127
    }

    /// How many physical pixels are painted in the row at `y` logical pixels.
    fn across(&self, y: f32) -> usize {
        let size = (BOX * self.scale).as_uvec2();
        let y = (y * self.scale) as u32;
        (0..size.x).filter(|&x| self.painted(x, y)).count()
    }

    /// How many are in the column at `x`.
    fn down(&self, x: f32) -> usize {
        let size = (BOX * self.scale).as_uvec2();
        let x = (x * self.scale) as u32;
        (0..size.y).filter(|&y| self.painted(x, y)).count()
    }

    /// Whether the pointer hits a shape at a place in logical pixels.
    fn hits(&mut self, x: f32, y: f32) -> bool {
        const POINTER: PointerId = PointerId::Custom(bevy::asset::uuid::Uuid::from_u128(1));
        let root = self.root();
        let position = Vec2::new(x, y) * self.scale;
        let world = self.app.world_mut();
        let camera = world.spawn(Camera::default()).id();
        let target = NormalizedRenderTarget::Image(ImageRenderTarget {
            handle: Handle::default(),
            scale_factor: 1.0,
        });
        let location = PointerLocation::new(Location { target, position });
        let pointer = world.spawn((POINTER, location)).id();
        world.write_message(PointerHits::new(
            POINTER,
            vec![(root, HitData::new(camera, 0.0, None, None))],
            0.5,
        ));
        world.run_system_once(refine_svg_pointer_hits).unwrap();
        world.resource_mut::<Messages<PointerHits>>().clear();
        world.despawn(pointer);
        world.despawn(camera);
        let found = &world.resource::<SvgPointerShapeHits>().hits;
        found.contains_key(&POINTER)
    }
}

fn whole() -> (u32, &'static str, Value) {
    (
        1,
        "rect",
        json!({ "width": 10, "height": 1, "fill": "red" }),
    )
}

/// A line across the middle and one down it, 2 wide, drawn `shrunk` times
/// smaller.
fn cross(parent: u32, shrunk: f32) -> [(u32, &'static str, Value); 2] {
    [[0.0, 0.5, 10.0, 0.5], [5.0, 0.0, 5.0, 1.0]].map(|line| {
        let [x1, y1, x2, y2] = line.map(|at| at / shrunk);
        (
            parent,
            "line",
            json!({
                "x1": x1, "y1": y1, "x2": x2, "y2": y2,
                "stroke": "red", "strokeWidth": 2, "vectorEffect": "non-scaling-stroke",
            }),
        )
    })
}

fn stretched() -> Value {
    json!({ "viewBox": "0 0 10 1", "preserveAspectRatio": "none" })
}

#[test]
fn a_stretched_view_box_fills_the_box() {
    let drawing = Drawing::new(1.0, stretched(), &[whole()]);
    assert_eq!((drawing.across(0.0), drawing.down(0.0)), (100, 50));
    for svg in [
        json!({ "viewBox": "0 0 10 1" }),
        json!({ "viewBox": "0 0 10 1", "preserveAspectRatio": "xMidYMid meet" }),
    ] {
        let drawing = Drawing::new(1.0, svg, &[whole()]);
        assert_eq!((drawing.across(25.0), drawing.down(50.0)), (100, 10));
        assert!(!drawing.painted(50, 19) && drawing.painted(50, 20));
    }
}

#[test]
fn a_stretched_view_box_starts_at_its_corner() {
    let svg = json!({ "viewBox": "20 3 10 1", "preserveAspectRatio": "none" });
    let half = json!({ "x": 20, "y": 3, "width": 5, "height": 0.5, "fill": "red" });
    let mut drawing = Drawing::new(1.0, svg, &[(1, "rect", half)]);
    assert_eq!((drawing.across(0.0), drawing.down(0.0)), (50, 25));
    assert!(drawing.hits(49.0, 24.0));
    assert!(!drawing.hits(51.0, 24.0) && !drawing.hits(49.0, 26.0));
}

#[test]
fn a_non_scaling_stroke_is_as_wide_everywhere() {
    for scale in [1.0, 2.0] {
        let width = 2 * scale as usize;
        let plain = Drawing::new(scale, stretched(), &cross(1, 1.0));
        assert_eq!((plain.down(20.0), plain.across(10.0)), (width, width));

        let [across, down] = cross(2, 4.0);
        let group = (1, "g", json!({ "transform": "scale(4)" }));
        let grouped = Drawing::new(scale, stretched(), &[group, across, down]);
        assert_eq!((grouped.down(20.0), grouped.across(10.0)), (width, width));

        // The shape's own transform doesn't change it either.
        let own = cross(1, 4.0).map(|(parent, kind, mut attrs)| {
            attrs["transform"] = json!("scale(4)");
            (parent, kind, attrs)
        });
        let own = Drawing::new(scale, stretched(), &own);
        assert_eq!((own.down(20.0), own.across(10.0)), (width, width));
    }
}

#[test]
fn a_non_scaling_stroke_is_hit_where_it_is_painted() {
    for scale in [1.0, 2.0] {
        let [across, down] = cross(2, 4.0);
        let group = (1, "g", json!({ "transform": "scale(4)" }));
        let mut drawing = Drawing::new(scale, stretched(), &[group, across, down]);
        for side in [-1.0, 1.0] {
            assert!(drawing.hits(20.0, 25.0 + side * 0.9), "at scale {scale}");
            assert!(!drawing.hits(20.0, 25.0 + side * 1.1), "at scale {scale}");
            assert!(drawing.hits(50.0 + side * 0.9, 10.0), "at scale {scale}");
            assert!(!drawing.hits(50.0 + side * 1.1, 10.0), "at scale {scale}");
        }
    }
}

#[test]
fn changing_either_attribute_paints_again() {
    let mut drawing = Drawing::new(1.0, json!({ "viewBox": "0 0 10 1" }), &[whole()]);
    assert_eq!(drawing.down(50.0), 10);
    let stretch = json!({ "preserveAspectRatio": "none" });
    drawing.send(vec![update_kind(1, "svg", stretch, &[])]);
    assert_eq!(drawing.down(50.0), 50);
    drawing.send(vec![update_kind(
        1,
        "svg",
        json!({}),
        &["preserveAspectRatio"],
    )]);
    assert_eq!(drawing.down(50.0), 10);

    let [across, _] = cross(1, 1.0);
    let mut drawing = Drawing::new(1.0, stretched(), &[across]);
    assert_eq!(drawing.down(50.0), 2);
    let scaling = json!({ "vectorEffect": "none" });
    drawing.send(vec![update_kind(2, "line", scaling, &[])]);
    // Two units high: the whole box.
    assert_eq!(drawing.down(50.0), 50);
}
