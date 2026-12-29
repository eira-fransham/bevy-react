use bevy::prelude::*;
use bevy_react::prelude::*;

use crate::scene::Scene;

/// Upper bound on the cube count.
const MAX_CUBES: u32 = 8;
const CUBE_SPACING: f32 = 2.25;

/// The cube hues every cube scene shares, so the gallery reads as one family:
/// the UI's demo-subject palette (`Colors` in `ui/src/theme.ts` — cyan, rose,
/// mint, amber, violet, sky, ember) plus a neutral.
pub(crate) const PALETTE: [Color; 8] = [
    Color::srgb_u8(0x5c, 0xd9, 0xff),
    Color::srgb_u8(0xff, 0x6b, 0x8b),
    Color::srgb_u8(0x5e, 0xe6, 0xa8),
    Color::srgb_u8(0xff, 0xc8, 0x57),
    Color::srgb_u8(0xa8, 0x8b, 0xff),
    Color::srgb_u8(0x6e, 0xa8, 0xff),
    Color::srgb_u8(0xff, 0x8a, 0x4c),
    Color::srgb_u8(0xcc, 0xd1, 0xdb),
];

pub struct CubesScenePlugin;

impl Plugin for CubesScenePlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.add_systems(Startup, setup_cube_assets)
            .add_systems(Update, (sync_cubes, spin).run_if(in_state(Scene::Cubes)));
    }
}

/// Register this demo's React bindings (shared with the `--export-bindings` path).
pub fn register_bindings(app: &mut App) {
    app.insert_resource(CubeCount(3))
        .register_react_resource::<CubeCount>()
        .register_react_event::<SetCubeCount>()
        .add_observer(set_cube_count);
}

/// How many cubes there should be.
#[derive(Resource, Reflect)]
struct CubeCount(u32);

/// Asks for another number of cubes, up to 8.
#[derive(Event, Reflect)]
struct SetCubeCount(u32);

/// Shared cube mesh + a color palette, created once.
#[derive(Resource)]
struct CubeAssets {
    mesh: Handle<Mesh>,
    materials: Vec<Handle<StandardMaterial>>,
}

/// A cube tumbling around its own X and Y axes, rad/s (also the marker the
/// cubes scene counts/rebuilds).
#[derive(Component)]
pub(crate) struct Spinner {
    pub(crate) x_speed: f32,
    pub(crate) y_speed: f32,
}

fn set_cube_count(set: On<SetCubeCount>, mut count: ResMut<CubeCount>) {
    count.0 = set.0.min(MAX_CUBES);
}

/// Create the shared cube mesh + color palette once at startup.
fn setup_cube_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(CubeAssets {
        mesh: meshes.add(Cuboid::new(1.5, 1.5, 1.5)),
        materials: PALETTE
            .into_iter()
            .map(|c| {
                materials.add(StandardMaterial {
                    base_color: c,
                    // Push each cube's color into HDR (>1.0) so the camera's bloom
                    // pulls a soft glow off its edges. The multiplier sets glow
                    // strength; tune alongside the camera's `Bloom` intensity.
                    emissive: LinearRgba::from(c) * 4.0,
                    ..default()
                })
            })
            .collect(),
    });
}

/// Rebuild the row of cubes whenever there aren't [`CubeCount`] of them,
/// spreading them evenly along X and centered on the origin. Cubes are
/// scoped to `Scene::Cubes` so they despawn when another scene is selected.
fn sync_cubes(
    mut commands: Commands,
    count: Res<CubeCount>,
    assets: Res<CubeAssets>,
    cubes: Query<Entity, With<Spinner>>,
) {
    let n = count.0 as usize;
    if cubes.iter().count() == n {
        return;
    }
    for entity in &cubes {
        commands.entity(entity).despawn();
    }
    for i in 0..n {
        let x = (i as f32 - (n as f32 - 1.0) / 2.0) * CUBE_SPACING;
        commands.spawn((
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.materials[i % assets.materials.len()].clone()),
            Transform::from_xyz(x, 0.0, 0.0),
            Spinner {
                x_speed: 0.4 + i as f32 * 0.15,
                y_speed: 0.9 - i as f32 * 0.08,
            },
            DespawnOnExit(Scene::Cubes),
        ));
    }
}

pub(crate) fn spin(time: Res<Time>, mut query: Query<(&mut Transform, &Spinner)>) {
    let dt = time.delta_secs();
    for (mut transform, spinner) in &mut query {
        transform.rotate_x(spinner.x_speed * dt);
        transform.rotate_y(spinner.y_speed * dt);
    }
}
