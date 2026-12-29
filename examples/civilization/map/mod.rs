//! The map: a generated hex world (`world`), its meshes (`mesh`), and the
//! pointer on it (`pick`). Civs, cities and units become entities, which
//! `<anchor>`s follow.

pub mod hex;
pub mod mesh;
pub mod pick;
pub mod world;

use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy_react::prelude::*;

use mesh::{LAND, UNEXPLORED, civ_color};
use world::{CIVS, World};

use crate::camera::MINIMAP_LAYER;
use crate::game::{City, CityOf, Civ, Player, UnitKind, UnitOf, Unseen};

/// The entities of the cities and units, in `World` order.
#[derive(Resource)]
pub struct Spawned {
    pub cities: Vec<Entity>,
    pub units: Vec<Entity>,
}

/// The tile that a city or a unit is on.
#[derive(Component)]
pub struct OnTile(pub IVec2);

/// Whether the land is painted in its owners' colors.
#[derive(Resource, Reflect, Default)]
pub struct PoliticalLens(pub bool);

#[derive(Event, Reflect)]
pub struct SetPoliticalLens(pub bool);

/// The meshes the political lens repaints.
#[derive(Resource)]
struct LensMeshes {
    land: Handle<Mesh>,
    minimap: Handle<Mesh>,
}

/// The floor under the map, seen wherever no tile is explored and beyond
/// the map's edge: black, with blinking stars (`shaders/unexplored.wesl` —
/// all of it is the shader's).
#[derive(Asset, AsBindGroup, Reflect, Clone)]
struct StarsMaterial {}

impl Material for StarsMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/unexplored.wesl".into()
    }
}

pub struct MapPlugin;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.add_plugins(MaterialPlugin::<StarsMaterial>::default())
            .insert_resource(World::generate())
            .init_resource::<pick::Pointer>()
            .init_resource::<pick::Selected>()
            .init_resource::<PoliticalLens>()
            .add_systems(Startup, spawn_map)
            .add_systems(
                Update,
                pick::track_pointer.after(bevy_react::PointerCaptureSet),
            )
            .add_observer(on_lens)
            .add_observer(pick::on_select);
    }
}

pub fn register_bindings(app: &mut App) {
    app.register_react_component::<pick::HoveredTile>()
        .register_react_resource::<pick::Selected>()
        .register_react_resource::<PoliticalLens>()
        .register_react_event::<pick::Select>()
        .register_react_event::<SetPoliticalLens>();
}

fn spawn_map(
    mut commands: Commands,
    world: Res<World>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut stars: ResMut<Assets<StarsMaterial>>,
) {
    // Far wider than any window can see past the map's edge.
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(2000.0, 2000.0))),
        MeshMaterial3d(stars.add(StarsMaterial {})),
        Transform::from_xyz(0.0, UNEXPLORED, 0.0),
        NotShadowCaster,
    ));
    let land = meshes.add(mesh::land(&world, false));
    let minimap = meshes.add(mesh::minimap(&world, false));
    commands.insert_resource(LensMeshes {
        land: land.clone(),
        minimap: minimap.clone(),
    });
    let unlit = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(minimap),
        MeshMaterial3d(unlit),
        RenderLayers::layer(MINIMAP_LAYER),
    ));
    commands.spawn((
        Mesh3d(land),
        MeshMaterial3d(materials.add(StandardMaterial {
            perceptual_roughness: 0.92,
            ..default()
        })),
    ));
    commands.spawn((
        Mesh3d(meshes.add(mesh::water(&world))),
        MeshMaterial3d(materials.add(StandardMaterial {
            perceptual_roughness: 0.22,
            reflectance: 0.6,
            ..default()
        })),
        NotShadowCaster,
    ));
    commands.spawn((
        Mesh3d(meshes.add(mesh::borders(&world))),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        NotShadowCaster,
    ));

    let mut ring = |commands: &mut Commands, width: f32, color: Color, marker| {
        commands.spawn((
            Mesh3d(meshes.add(mesh::hex_ring(width))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color,
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                ..default()
            })),
            NotShadowCaster,
            Visibility::Hidden,
            marker,
        ));
    };
    ring(
        &mut commands,
        0.09,
        Color::srgba(1.0, 1.0, 1.0, 0.85),
        pick::Ring::Hover,
    );
    ring(
        &mut commands,
        0.14,
        Color::srgb(1.0, 0.84, 0.42),
        pick::Ring::Select,
    );

    let civs: Vec<Entity> = CIVS
        .iter()
        .enumerate()
        .map(|(i, civ)| {
            commands
                .spawn(Civ {
                    name: civ.name.into(),
                    leader: civ.leader.into(),
                    color: civ_color(i),
                })
                .id()
        })
        .collect();
    commands.entity(civs[0]).insert(Player);

    // A city's entity is the point above the town that its banner is pinned to.
    let cities = world
        .cities
        .iter()
        .enumerate()
        .map(|(i, city)| {
            let at = hex::center(city.tile);
            commands
                .spawn((
                    CityOf(civs[city.civ]),
                    City {
                        name: city.name.into(),
                        capital: city.capital,
                        population: city.population,
                        housing: city.population + 2,
                        tiles: world.tiles.iter().filter(|t| t.city == Some(i)).count() as u32,
                    },
                    world.city_yields(i),
                    OnTile(city.tile),
                    Transform::from_xyz(at.x, LAND + 0.75, at.y),
                ))
                .id()
        })
        .collect();

    let base = meshes.add(Cylinder::new(0.26, 0.05));
    let body = meshes.add(Capsule3d::new(0.09, 0.26));
    let head = meshes.add(Sphere::new(0.075));
    let cloth = materials.add(StandardMaterial {
        base_color: Color::srgb(0.88, 0.84, 0.74),
        perceptual_roughness: 0.8,
        ..default()
    });
    let colors: Vec<_> = (0..CIVS.len())
        .map(|civ| materials.add(civ_color(civ)))
        .collect();
    let units = world
        .units
        .iter()
        .map(|u| {
            let at = hex::center(u.tile);
            let tile = world.tile(u.tile).unwrap();
            let scale = if u.kind == UnitKind::Settler {
                0.85
            } else {
                1.0
            };
            let mut unit = commands.spawn((
                UnitOf(civs[u.civ]),
                u.kind,
                OnTile(u.tile),
                Transform::from_xyz(at.x, mesh::rim(tile) + 0.12, at.y)
                    .with_scale(Vec3::splat(scale)),
                Visibility::default(),
            ));
            if !tile.revealed {
                unit.insert((Unseen, Visibility::Hidden));
            }
            unit.with_children(|figure| {
                figure.spawn((Mesh3d(base.clone()), MeshMaterial3d(colors[u.civ].clone())));
                figure.spawn((
                    Mesh3d(body.clone()),
                    MeshMaterial3d(cloth.clone()),
                    Transform::from_xyz(0.0, 0.24, 0.0),
                ));
                figure.spawn((
                    Mesh3d(head.clone()),
                    MeshMaterial3d(colors[u.civ].clone()),
                    Transform::from_xyz(0.0, 0.5, 0.0),
                ));
            })
            .id()
        })
        .collect();
    commands.insert_resource(Spawned { cities, units });
}

fn on_lens(
    set: On<SetPoliticalLens>,
    mut lens: ResMut<PoliticalLens>,
    world: Res<World>,
    lensed: Res<LensMeshes>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    lens.0 = set.0;
    let _ = meshes.insert(&lensed.land, mesh::land(&world, lens.0));
    let _ = meshes.insert(&lensed.minimap, mesh::minimap(&world, lens.0));
}
