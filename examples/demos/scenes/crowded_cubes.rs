use std::f32::consts::{PI, TAU};

use bevy::camera::ScalingMode;
use bevy::camera::visibility::RenderLayers;
use bevy::image::Image;
use bevy::prelude::*;
use bevy_react::prelude::*;
use bevy_react::{PortalCamera, RenderMode, RenderTargetSpec, RenderTargets, Resolution};

use super::cubes::PALETTE;
use crate::scene::Scene;

/// The two render-target names this scene drives. React displays them with
/// `<portal target="follow" />` / `<portal target="minimap" />`.
const FOLLOW: &str = "follow";
const MINIMAP: &str = "minimap";

/// Render layer the minimap's 2D camera and its sprite markers live on, so they
/// are isolated from the 3D world (the main + follow cameras stay on layer 0).
const MINIMAP_LAYER: usize = 1;

/// How many cubes wander the plane (each gets its own anchored badge).
const CUBE_COUNT: usize = 100;
/// Half-extent of the square the cubes roam, in world units.
const PLANE_HALF: f32 = 12.0;
const CUBE_SIZE: f32 = 0.6;
/// Total spread of per-cube random size (centered on 1.0), so scales land in
/// `[1 - SIZE_VARIATION/2, 1 + SIZE_VARIATION/2]` — a 30% spread.
const SIZE_VARIATION: f32 = 0.30;

pub struct CrowdedCubesScenePlugin;

impl Plugin for CrowdedCubesScenePlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.init_resource::<FollowTarget>()
            .add_systems(Startup, setup_cube_assets)
            .add_systems(OnEnter(Scene::CrowdedCubes), spawn_cubes)
            .add_systems(OnExit(Scene::CrowdedCubes), forget_cubes)
            .add_systems(
                Update,
                (
                    wander,
                    follow_camera,
                    sync_minimap_markers,
                    highlight_selected.run_if(resource_changed::<SelectedCube>),
                    set_follow_mode.run_if(resource_changed::<FollowLive>),
                )
                    .run_if(in_state(Scene::CrowdedCubes)),
            );
    }
}

/// Register this demo's React bindings (shared with the `--export-bindings` path).
pub fn register_bindings(app: &mut App) {
    app.init_resource::<Cubes>()
        .init_resource::<SelectedCube>()
        .insert_resource(FollowLive(true))
        .register_react_resource::<Cubes>()
        .register_react_resource::<SelectedCube>()
        .register_react_resource::<FollowLive>()
        .register_react_event::<SelectCube>()
        .register_react_event::<FollowAnother>()
        .register_react_event::<SetFollowLive>()
        .add_observer(
            |select: On<SelectCube>, mut selected: ResMut<SelectedCube>| {
                selected.0 = select.0;
            },
        )
        .add_observer(|set: On<SetFollowLive>, mut live: ResMut<FollowLive>| live.0 = set.0)
        .add_observer(follow_another);
}

/// Selects a cube, or none.
#[derive(Event, Reflect)]
struct SelectCube(Option<Entity>);

/// Makes the follow portal track a different (pseudo-random) cube.
#[derive(Event, Reflect)]
struct FollowAnother;

/// Starts or stops the follow portal's continuous rendering.
#[derive(Event, Reflect)]
struct SetFollowLive(bool);

/// Whether the follow portal renders continuously ([`RenderMode::Live`]) or
/// shows a still ([`RenderMode::Snapshot`]).
#[derive(Resource, Reflect)]
struct FollowLive(bool);

impl FollowLive {
    fn mode(&self) -> RenderMode {
        if self.0 {
            RenderMode::Live
        } else {
            RenderMode::Snapshot
        }
    }
}

/// The cube the follow portal currently tracks.
#[derive(Resource, Default)]
struct FollowTarget(Option<Entity>);

/// The selected cube, which glows.
#[derive(Resource, Reflect, Default)]
struct SelectedCube(Option<Entity>);

/// Every wandering cube, in spawn order. Empty while the scene isn't showing.
#[derive(Resource, Reflect, Default)]
pub struct Cubes(pub Vec<Entity>);

/// Marks the follow portal's camera so [`follow_camera`] moves only it (not the
/// minimap camera or the shared main camera).
#[derive(Component)]
struct FollowCam;

/// Point the follow portal at a different cube and re-snapshot it. Picks a
/// pseudo-random index via the same cheap [`hash01`] the cubes are seeded with,
/// advancing a counter so repeated clicks keep moving.
fn follow_another(
    _: On<FollowAnother>,
    cubes: Res<Cubes>,
    mut follow: ResMut<FollowTarget>,
    mut targets: ResMut<RenderTargets>,
    mut nth: Local<u32>,
) {
    if cubes.0.is_empty() {
        return;
    }
    *nth = nth.wrapping_add(1);
    let idx = (hash01(*nth) * cubes.0.len() as f32) as usize % cubes.0.len();
    follow.0 = Some(cubes.0[idx]);
    targets.invalidate(FOLLOW); // re-render the (possibly frozen) snapshot
}

/// Put the selected cube in its emissive palette color, and every other cube
/// in the shared base material. Cube `i` wears palette color `i % 8`.
fn highlight_selected(
    selected: Res<SelectedCube>,
    cubes: Res<Cubes>,
    assets: Res<CubeAssets>,
    mut worn: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    for (i, &cube) in cubes.0.iter().enumerate() {
        let palette = if selected.0 == Some(cube) {
            &assets.emissive
        } else {
            &assets.materials
        };
        if let Ok(mut material) = worn.get_mut(cube) {
            material.set_if_neq(MeshMaterial3d(palette[i % palette.len()].clone()));
        }
    }
}

fn set_follow_mode(live: Res<FollowLive>, mut targets: ResMut<RenderTargets>) {
    targets.set_mode(FOLLOW, live.mode());
}

/// The cubes went with the scene.
fn forget_cubes(mut cubes: ResMut<Cubes>, mut selected: ResMut<SelectedCube>) {
    cubes.0.clear();
    selected.0 = None;
}

/// Per-cube random-walk state: a heading that gently wobbles over time.
#[derive(Component)]
struct Wander {
    heading: f32,
    speed: f32,
    wobble_freq: f32,
    phase: f32,
}

/// Shared cube mesh + color palette and the ground plane, created once.
#[derive(Resource)]
struct CubeAssets {
    mesh: Handle<Mesh>,
    materials: Vec<Handle<StandardMaterial>>,
    /// Emissive variants of `materials` (parallel), worn by the selected cube.
    /// Separate handles because the base materials are shared across cubes —
    /// mutating one in place would light up every cube of that color.
    emissive: Vec<Handle<StandardMaterial>>,
    /// The raw palette colors (parallel to `materials`), reused for the flat 2D
    /// minimap sprite markers so a marker matches its cube.
    colors: Vec<Color>,
    ground: Handle<Mesh>,
    ground_material: Handle<StandardMaterial>,
}

/// A flat square on the 2D minimap, tracking the world position of `0` (a cube).
#[derive(Component)]
struct MinimapMarker(Entity);

/// Create the shared cube mesh, color palette, and ground plane once at startup.
fn setup_cube_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(CubeAssets {
        mesh: meshes.add(Cuboid::new(CUBE_SIZE, CUBE_SIZE, CUBE_SIZE)),
        materials: PALETTE
            .iter()
            .map(|&c| {
                materials.add(StandardMaterial {
                    base_color: c,
                    ..default()
                })
            })
            .collect(),
        emissive: PALETTE
            .iter()
            .map(|&c| {
                materials.add(StandardMaterial {
                    base_color: c,
                    emissive: c.to_linear() * 4.0,
                    ..default()
                })
            })
            .collect(),
        colors: PALETTE.to_vec(),
        ground: meshes.add(
            Plane3d::default()
                .mesh()
                .size(2.0 * PLANE_HALF + 4.0, 2.0 * PLANE_HALF + 4.0),
        ),
        ground_material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.09, 0.095, 0.12),
            ..default()
        }),
    });
}

#[allow(clippy::too_many_arguments)]
fn spawn_cubes(
    mut commands: Commands,
    assets: Res<CubeAssets>,
    mut render_targets: ResMut<RenderTargets>,
    mut images: ResMut<Assets<Image>>,
    mut follow: ResMut<FollowTarget>,
    mut cube_pool: ResMut<Cubes>,
    live: Res<FollowLive>,
) {
    commands.spawn((
        Mesh3d(assets.ground.clone()),
        MeshMaterial3d(assets.ground_material.clone()),
        Transform::from_xyz(0.0, 0.0, 0.0),
        DespawnOnExit(Scene::CrowdedCubes),
    ));

    let mut entities = Vec::with_capacity(CUBE_COUNT);
    for i in 0..CUBE_COUNT {
        let seed = i as u32;
        let x = (hash01(seed.wrapping_mul(2).wrapping_add(1)) * 2.0 - 1.0) * PLANE_HALF;
        let z = (hash01(seed.wrapping_mul(2).wrapping_add(7)) * 2.0 - 1.0) * PLANE_HALF;
        // A uniform per-cube scale in `[0.85, 1.15]`; the cube's half-height scales
        // with it, so raise its center to keep it resting on the ground.
        let scale = 1.0 + (hash01(seed.wrapping_mul(13).wrapping_add(23)) - 0.5) * SIZE_VARIATION;
        let entity = commands
            .spawn((
                Mesh3d(assets.mesh.clone()),
                MeshMaterial3d(assets.materials[i % assets.materials.len()].clone()),
                Transform::from_xyz(x, CUBE_SIZE * scale / 2.0, z).with_scale(Vec3::splat(scale)),
                Wander {
                    heading: hash01(seed.wrapping_mul(3).wrapping_add(11)) * TAU,
                    speed: 1.0 + hash01(seed.wrapping_mul(5).wrapping_add(13)) * 1.5,
                    wobble_freq: 0.5 + hash01(seed.wrapping_mul(11).wrapping_add(19)),
                    phase: hash01(seed.wrapping_mul(7).wrapping_add(17)) * TAU,
                },
                DespawnOnExit(Scene::CrowdedCubes),
            ))
            .id();
        entities.push(entity);

        // A flat square on the 2D minimap, on its own render layer so only the
        // minimap's 2D camera sees it. `sync_minimap_markers` keeps it on top of
        // the cube each frame. Each marker gets its own depth: sprites draw
        // through the 2D mesh pipeline, which leaves the order of same-depth
        // sprites open, so overlapping markers would otherwise flicker.
        commands.spawn((
            Sprite {
                color: assets.colors[i % assets.colors.len()],
                custom_size: Some(Vec2::splat(CUBE_SIZE * 1.4 * scale)),
                ..default()
            },
            Transform::from_xyz(x, -z, i as f32 * 1e-3),
            RenderLayers::layer(MINIMAP_LAYER),
            MinimapMarker(entity),
            DespawnOnExit(Scene::CrowdedCubes),
        ));
    }
    follow.0 = entities.first().copied();
    cube_pool.0 = entities;

    spawn_portal_cameras(&mut commands, &mut render_targets, &mut images, live.mode());
}

/// Create the two render targets and the cameras that draw into them. Both
/// cameras see the same cube field (no render layers); only their target image,
/// projection, and viewpoint differ. The follow camera is a chase
/// cam (React picks its cube and mode); the minimap is a [`RenderMode::Live`]
/// orthographic top-down view.
fn spawn_portal_cameras(
    commands: &mut Commands,
    render_targets: &mut RenderTargets,
    images: &mut Assets<Image>,
    follow_mode: RenderMode,
) {
    let follow = render_targets.create(
        images,
        FOLLOW,
        RenderTargetSpec {
            mode: follow_mode,
            ..default()
        },
    );
    commands.spawn((
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(Color::srgb_u8(0x11, 0x12, 0x18)),
            ..default()
        },
        follow.camera_target(),
        PortalCamera(FOLLOW.into()),
        FollowCam,
        // Positioned by `follow_camera` each frame; a sensible initial pose.
        Transform::from_xyz(0.0, 3.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
        DespawnOnExit(Scene::CrowdedCubes),
    ));

    // The minimap is a flat 2D view: a `Camera2d` rendering only the sprite
    // markers (on `MINIMAP_LAYER`), so the cubes read as plain squares with no
    // lighting or shadows. The world XZ plane maps to the 2D XY plane in
    // `sync_minimap_markers`.
    let minimap = render_targets.create(
        images,
        MINIMAP,
        RenderTargetSpec {
            size: Resolution::Auto,
            mode: RenderMode::Live,
            ..default()
        },
    );
    let span = 2.0 * PLANE_HALF + 4.0;
    commands.spawn((
        Camera2d,
        Camera {
            clear_color: ClearColorConfig::Custom(Color::srgb_u8(0x0b, 0x0c, 0x10)),
            ..default()
        },
        minimap.camera_target(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: span,
            },
            ..OrthographicProjection::default_2d()
        }),
        RenderLayers::layer(MINIMAP_LAYER),
        PortalCamera(MINIMAP.into()),
        DespawnOnExit(Scene::CrowdedCubes),
    ));
}

/// Keep each minimap marker over its cube: project the cube's world XZ onto the
/// 2D minimap plane (`x → x`, `z → -y`, so +Z world reads as "up").
fn sync_minimap_markers(
    cubes: Query<&Transform, (With<Wander>, Without<MinimapMarker>)>,
    mut markers: Query<(&MinimapMarker, &mut Transform)>,
) {
    for (marker, mut t) in &mut markers {
        if let Ok(cube) = cubes.get(marker.0) {
            t.translation.x = cube.translation.x;
            t.translation.y = -cube.translation.z;
        }
    }
}

/// Keep the follow camera behind the cube it tracks, along the cube's own facing
/// direction (a chase cam), slightly raised and looking the way the cube looks.
/// Runs every frame; whether that view is *rendered* is gated by the target's mode
/// (live follows continuously; snapshot freezes the last render).
fn follow_camera(
    follow: Res<FollowTarget>,
    cubes: Query<&Transform, (With<Wander>, Without<FollowCam>)>,
    mut cam: Query<&mut Transform, With<FollowCam>>,
) {
    let Some(target) = follow.0 else { return };
    let Ok(cube) = cubes.get(target) else { return };
    // Sit behind the cube along its forward direction (and a bit above), so the
    // camera swings around to face wherever the cube is heading.
    let behind = cube.translation - cube.forward() * 4.0 + Vec3::Y * 2.0;
    for mut t in &mut cam {
        t.translation = behind;
        t.look_at(cube.translation, Vec3::Y);
    }
}

/// Advance each cube along its heading, wobbling the heading over time so the path
/// meanders, and reflecting off the plane edges to stay in bounds.
fn wander(time: Res<Time>, mut cubes: Query<(&mut Transform, &mut Wander)>) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (mut transform, mut w) in &mut cubes {
        w.heading += (t * w.wobble_freq + w.phase).sin() * dt * 1.5;
        let dir = Vec3::new(w.heading.cos(), 0.0, w.heading.sin());
        transform.translation += dir * w.speed * dt;

        if transform.translation.x.abs() > PLANE_HALF {
            transform.translation.x = transform.translation.x.clamp(-PLANE_HALF, PLANE_HALF);
            w.heading = PI - w.heading; // reflect the X component of the heading
        }
        if transform.translation.z.abs() > PLANE_HALF {
            transform.translation.z = transform.translation.z.clamp(-PLANE_HALF, PLANE_HALF);
            w.heading = -w.heading; // reflect the Z component of the heading
        }

        // Face the (now finalized) travel direction; `look_to` sets only the
        // rotation, so the per-cube spawn scale is preserved.
        transform.look_to(Vec3::new(w.heading.cos(), 0.0, w.heading.sin()), Vec3::Y);
    }
}

/// A cheap integer hash → `[0, 1)`, for seeding cube positions/motion by index.
fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(2_654_435_761);
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    x = x.wrapping_mul(3_266_489_917);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32 + 1.0)
}
