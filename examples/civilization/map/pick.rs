//! The pointer on the map: the tile under it (a ring marks it, which knows
//! what is there and which React pins its tooltip to), and the city or unit
//! that is selected, with a ring of its own.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_react::PointerCapture;

use super::hex;
use super::mesh::rim;
use super::world::{Feature, Relief, World};
use super::{OnTile, Spawned};
use crate::camera::{MainCamera, Rig, ground_at};
use crate::game::{City, Yields};

/// A click that moves the pointer further than this is a drag (it pans).
const CLICK_SLOP: f32 = 6.0;

#[derive(Component)]
pub enum Ring {
    Hover,
    Select,
}

/// What the ring under the pointer lies on.
#[derive(Component, Reflect, Clone, PartialEq, Debug)]
pub struct HoveredTile {
    /// Its terrain: `Grassland · Hills · Woods`.
    pub name: String,
    /// Of an unexplored tile, nothing else should be shown.
    pub explored: bool,
    pub passable: bool,
    pub yields: Yields,
    pub farm: bool,
    /// The city whose territory it is.
    pub city: Option<Entity>,
    pub unit: Option<Entity>,
}

/// The selected city or unit.
#[derive(Resource, Reflect, Default)]
pub struct Selected(pub Option<Entity>);

/// Select a city or a unit, or nothing. The camera flies to a city.
#[derive(Event, Reflect)]
pub struct Select(pub Option<Entity>);

#[derive(Resource, Default)]
pub struct Pointer {
    tile: Option<IVec2>,
    /// Where a press on the map began, and how far it has moved since.
    press: Option<(Vec2, f32)>,
    /// `--shoot`: the hovered tile, whatever the cursor does.
    pub pinned: Option<Option<IVec2>>,
}

fn describe(world: &World, spawned: &Spawned, t: IVec2) -> HoveredTile {
    let tile = world.tile(t).unwrap();
    let explored = tile.revealed;
    let relief = match tile.relief {
        Relief::Flat => None,
        Relief::Hills => Some("Hills"),
        Relief::Mountains => Some("Mountains"),
    };
    let feature = match tile.feature {
        Feature::None => None,
        Feature::Woods => Some("Woods"),
        Feature::Rainforest => Some("Rainforest"),
    };
    let name: Vec<&str> = [Some(tile.terrain.name()), relief, feature]
        .into_iter()
        .flatten()
        .collect();
    HoveredTile {
        name: name.join(" · "),
        explored,
        passable: tile.relief != Relief::Mountains,
        yields: world.yields(t),
        farm: world.farm(t),
        city: tile.city.map(|c| spawned.cities[c]),
        unit: world.unit_at(t).map(|u| spawned.units[u]),
    }
}

/// Put a ring on `t`, or hide it.
fn place(
    world: &World,
    t: Option<IVec2>,
    (transform, visibility): (&mut Transform, &mut Visibility),
) {
    if let Some(tile) = t.and_then(|t| world.tile(t)) {
        let at = hex::center(t.unwrap());
        // A hill's slope rises inward: lift the ring clear of it.
        let lift = if tile.relief == Relief::Hills {
            0.07
        } else {
            0.03
        };
        transform.translation = Vec3::new(at.x, rim(tile) + lift, at.y);
        *visibility = Visibility::Inherited;
    } else {
        *visibility = Visibility::Hidden;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn track_pointer(
    mut commands: Commands,
    world: Res<World>,
    spawned: Res<Spawned>,
    mut pointer: ResMut<Pointer>,
    capture: Res<PointerCapture>,
    buttons: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut rings: Query<(Entity, &Ring, &mut Transform, &mut Visibility)>,
) {
    let cursor = window.cursor_position();
    let (camera, eye) = *camera;
    let over_map = cursor
        .filter(|_| !capture.is_captured())
        .and_then(|p| ground_at(camera, eye, p))
        .map(hex::tile_at)
        .filter(|&t| World::in_bounds(t));
    let tile = pointer.pinned.unwrap_or(over_map);

    if tile != pointer.tile {
        pointer.tile = tile;
        for (entity, ring, mut transform, mut visibility) in &mut rings {
            if matches!(ring, Ring::Hover) {
                place(&world, tile, (&mut transform, &mut visibility));
                let mut ring = commands.entity(entity);
                match tile {
                    Some(t) => ring.insert(describe(&world, &spawned, t)),
                    None => ring.remove::<HoveredTile>(),
                };
            }
        }
    }

    // A click is a press and release on the map that didn't drag.
    if buttons.just_pressed(MouseButton::Left) {
        pointer.press = cursor.filter(|_| over_map.is_some()).map(|p| (p, 0.0));
    }
    if let (Some((last, travel)), Some(now)) = (pointer.press, cursor) {
        pointer.press = Some((now, travel + now.distance(last)));
    }
    let press = pointer
        .press
        .filter(|_| buttons.just_released(MouseButton::Left));
    if let (Some((_, travel)), Some(t)) = (press, over_map)
        && travel < CLICK_SLOP
    {
        let city = world.city_at(t).map(|c| spawned.cities[c]);
        let unit = world
            .unit_at(t)
            .filter(|_| world.tile(t).is_some_and(|tile| tile.revealed))
            .map(|u| spawned.units[u]);
        commands.trigger(Select(city.or(unit)));
    }
    if !buttons.pressed(MouseButton::Left) {
        pointer.press = None;
    }
}

pub fn on_select(
    select: On<Select>,
    mut selected: ResMut<Selected>,
    world: Res<World>,
    places: Query<(&OnTile, Has<City>)>,
    mut rings: Query<(&Ring, &mut Transform, &mut Visibility)>,
    mut rig: ResMut<Rig>,
) {
    selected.0 = select.0;
    let place_of = select.0.and_then(|entity| places.get(entity).ok());
    let tile = place_of.map(|(on, _)| on.0);
    for (ring, mut transform, mut visibility) in &mut rings {
        if matches!(ring, Ring::Select) {
            place(&world, tile, (&mut transform, &mut visibility));
        }
    }
    if let Some((on, true)) = place_of {
        rig.fly_to(on.0, Some(0.2));
    }
}
