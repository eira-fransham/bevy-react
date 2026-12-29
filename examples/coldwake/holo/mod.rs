//! The holograms. Every readout in the game is a React `<surface>` (see
//! `ui/src/holos/`) on a quad in the world, drawn by one material
//! (`hologram.wesl`): premultiplied UI, scanlines, flicker, an edge glow,
//! pushed past 1.0 so it blooms. React owns what is on them; this module
//! owns where they hang, how they unfold, and which are open and live
//! ([`Holograms`], which React reads).
//!
//! The fixtures' panels (those with a `reach`) stay projected but dead —
//! grey and dim — until he comes within reach; then they take their color. Nearer still, facing one, F locks the
//! camera on it (`player/lock.rs`) and the material draws the cursor's
//! reticle where it points.
//!
//! Most hang at a fixed spot in the room. The ones worn by the engineer or
//! his gun (`spine`, `stasis`, `air`, `ammo`, `prompt`, and the `menu` he
//! projects ahead of him) hang on a [`HoloAnchor`] the body code places,
//! so they go where he goes.

mod material;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_react::ReactEcsAppExt;
use bevy_react::surface::{SurfacePointer, SurfaceSpec, Surfaces};

pub use material::HologramMaterial;

use crate::doors::Door;
use crate::game::Suit;
use crate::layout::{self, facing};
use crate::player::{MenuUp, Player, PlayerSet, Prompt};

/// The holograms' surfaces.
#[derive(Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Spine,
    Stasis,
    Air,
    Ammo,
    Prompt,
    Menu,
    Store,
    Bench,
    Lock,
    Save,
    Elevator,
    Floor,
    Hack,
    Controls,
}

impl Surface {
    /// The `<surface target>`.
    fn target(self) -> String {
        format!("{self:?}").to_lowercase()
    }
}

/// One hologram: its surface and logical size (React lays it out in
/// these px), its size in the world, and where it hangs.
pub struct Holo {
    pub surface: Surface,
    /// Logical px.
    pub px: Vec2,
    /// Width in meters (the height follows the aspect).
    pub width_m: f32,
    /// Texture px per logical px at 1080p: raised for the ones the camera
    /// films close.
    pub density: f32,
    pub place: Place,
    /// A fixture's panel: live only while he stands within this many meters
    /// of it (0 = always live).
    pub reach: f32,
}

impl Holo {
    const fn new(surface: Surface, px: Vec2, width_m: f32, density: f32, place: Place) -> Self {
        Self {
            surface,
            px,
            width_m,
            density,
            place,
            reach: 0.0,
        }
    }

    /// A fixture's panel (see [`Holo::reach`]).
    const fn panel(mut self, reach: f32) -> Self {
        self.reach = reach;
        self
    }
}

/// A panel that woke stays live this much farther out (no flutter at the
/// edge of its reach).
const LINGER: f32 = 0.4;

pub enum Place {
    /// A fixed spot: center and facing direction.
    World(Vec3, Vec3),
    /// On the [`HoloAnchor`] of the same name.
    Anchor,
}

pub const HOLOS: [Holo; 14] = [
    Holo::new(
        Surface::Spine,
        Vec2::new(48.0, 360.0),
        0.075,
        1.5,
        Place::Anchor,
    ),
    Holo::new(
        Surface::Stasis,
        Vec2::new(160.0, 160.0),
        0.2,
        1.5,
        Place::Anchor,
    ),
    Holo::new(
        Surface::Air,
        Vec2::new(220.0, 110.0),
        0.36,
        1.5,
        Place::Anchor,
    ),
    Holo::new(
        Surface::Ammo,
        Vec2::new(220.0, 130.0),
        0.2,
        1.5,
        Place::Anchor,
    ),
    Holo::new(
        Surface::Prompt,
        Vec2::new(460.0, 48.0),
        0.72,
        1.5,
        Place::Anchor,
    ),
    // Projected ahead of him and to his right; the camera locks on it.
    Holo::new(
        Surface::Menu,
        Vec2::new(1280.0, 720.0),
        2.4,
        1.0,
        Place::Anchor,
    ),
    Holo::new(
        Surface::Store,
        Vec2::new(1280.0, 760.0),
        2.4,
        1.0,
        Place::World(Vec3::new(-8.95, 1.65, -0.5), Vec3::X),
    )
    .panel(3.6),
    Holo::new(
        Surface::Bench,
        Vec2::new(1280.0, 760.0),
        2.4,
        1.0,
        Place::World(Vec3::new(8.95, 1.65, -0.5), Vec3::NEG_X),
    )
    .panel(3.6),
    Holo::new(
        Surface::Lock,
        Vec2::new(200.0, 200.0),
        0.7,
        1.0,
        Place::World(Vec3::new(0.0, 1.65, -4.8), Vec3::Z),
    ),
    Holo::new(
        Surface::Save,
        Vec2::new(480.0, 320.0),
        1.1,
        1.0,
        Place::World(Vec3::new(layout::SAVE_STATION.x, 1.55, -4.55), Vec3::Z),
    )
    .panel(2.8),
    Holo::new(
        Surface::Elevator,
        Vec2::new(240.0, 360.0),
        0.5,
        1.0,
        Place::World(Vec3::new(2.1, 1.45, -4.78), Vec3::Z),
    )
    .panel(2.8),
    Holo::new(
        Surface::Floor,
        Vec2::new(240.0, 80.0),
        0.9,
        1.0,
        Place::World(Vec3::new(3.7, 3.15, -4.86), Vec3::Z),
    ),
    Holo::new(
        Surface::Hack,
        Vec2::new(420.0, 420.0),
        0.8,
        1.5,
        Place::World(Vec3::new(layout::HACK_PANEL.x, 1.45, -4.45), Vec3::Z),
    )
    .panel(2.8),
    // The terminal in the alcove: the controls, where he starts.
    Holo::new(
        Surface::Controls,
        Vec2::new(960.0, 540.0),
        1.6,
        1.0,
        Place::World(Vec3::new(-9.72, 1.6, 3.6), Vec3::X),
    )
    .panel(3.6),
];

/// Where a body-worn hologram hangs: the engineer and weapon code spawn one
/// per worn hologram, as a child of the part it rides on, facing the way
/// the hologram should face (+Z of the anchor = the hologram's front).
#[derive(Component)]
pub struct HoloAnchor(pub Surface);

/// Which holograms are unfolded, which of those are live (a panel only while
/// he stands within reach of it), and the one the camera is locked on.
#[derive(Resource, Reflect, Clone, Default, PartialEq, Debug)]
pub struct Holograms {
    pub open: Vec<Surface>,
    pub live: Vec<Surface>,
    pub held: Option<Surface>,
}

/// Glitches a hologram for a moment: a hit, a refused action.
#[derive(Message, Reflect, Clone, Debug)]
pub struct GlitchHolo(pub Surface);

/// A hologram's quad. `presence` eases toward whether it is open; at 0 the quad hides (and its surface stops rendering).
/// `power` eases toward whether it is live: 0 is the dead grey.
#[derive(Component)]
pub struct HoloQuad {
    holo: &'static Holo,
    presence: f32,
    power: f32,
}

/// Unfolding and folding take this long; so does waking.
const OPEN_SECS: f32 = 0.55;
const CLOSE_SECS: f32 = 0.3;
const WAKE_SECS: f32 = 0.45;

pub struct HoloPlugin;

impl Plugin for HoloPlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.add_plugins(MaterialPlugin::<HologramMaterial>::default())
            .init_resource::<Holograms>()
            .add_systems(Startup, create_surfaces)
            .add_systems(
                Update,
                (hang_worn_holos, wake, stutter, unfold, point)
                    .chain()
                    .after(PlayerSet),
            );
    }
}

pub fn register_bindings(app: &mut App) {
    app.register_react_resource::<Holograms>()
        .register_react_message::<GlitchHolo>();
}

/// The quad mesh and material of each hologram, made at startup.
#[derive(Resource)]
struct HoloAssets(Vec<(Handle<Mesh>, Handle<HologramMaterial>)>);

fn create_surfaces(
    mut commands: Commands,
    mut surfaces: ResMut<Surfaces>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<HologramMaterial>>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    // Texture density follows the screen at startup: one texel per logical
    // px at 1080p.
    let screen = (window.physical_height() as f32 / 1080.0).max(1.0);
    let mut assets = Vec::new();
    for (i, holo) in HOLOS.iter().enumerate() {
        let scale = screen * holo.density;
        let texture = surfaces.create(
            &mut images,
            holo.surface.target(),
            SurfaceSpec {
                size: (holo.px * scale).round().as_uvec2(),
                clear_color: Color::NONE,
                scale_factor: scale,
                ..default()
            },
        );
        let size = Vec2::new(holo.width_m, holo.width_m * holo.px.y / holo.px.x);
        let mesh = meshes.add(Rectangle::from_size(size));
        let material = materials.add(HologramMaterial::new(texture, holo.px, i as f32 * 7.31));
        if let Place::World(at, dir) = holo.place {
            commands.spawn((
                quad(holo, mesh.clone(), material.clone()),
                Transform::from_translation(at).with_rotation(facing(dir)),
            ));
        }
        assets.push((mesh, material));
    }
    commands.insert_resource(HoloAssets(assets));
}

fn quad(
    holo: &'static Holo,
    mesh: Handle<Mesh>,
    material: Handle<HologramMaterial>,
) -> impl Bundle {
    (
        HoloQuad {
            holo,
            presence: 0.0,
            power: 0.0,
        },
        Mesh3d(mesh),
        MeshMaterial3d(material),
        SurfacePointer::new(holo.surface.target()),
        Visibility::Hidden,
        bevy::light::NotShadowCaster,
    )
}

/// Hang each worn hologram on its anchor once the body code places it.
fn hang_worn_holos(
    mut commands: Commands,
    anchors: Query<(Entity, &HoloAnchor), Added<HoloAnchor>>,
    assets: Option<Res<HoloAssets>>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (entity, anchor) in &anchors {
        let Some(i) = HOLOS.iter().position(|h| h.surface == anchor.0) else {
            warn!("no hologram named {:?}", anchor.0);
            continue;
        };
        let (mesh, material) = assets.0[i].clone();
        commands
            .entity(entity)
            .with_child((quad(&HOLOS[i], mesh, material), Transform::IDENTITY));
    }
}

/// Which holograms are unfolded: the suit's vitals, the fixtures' panels and
/// the floor indicator always; the rest while there is a reason. And which
/// are live.
fn wake(
    player: Res<Player>,
    suit: Res<Suit>,
    door: Res<Door>,
    menu: Res<MenuUp>,
    prompt: Res<Prompt>,
    mut holograms: ResMut<Holograms>,
) {
    let open = |surface| match surface {
        Surface::Lock => *door != Door::Open,
        Surface::Air => suit.vacuum,
        Surface::Ammo => player.aiming,
        Surface::Menu => menu.0,
        Surface::Prompt => prompt.0.is_some(),
        _ => true,
    };
    let live = |holo: &Holo| {
        let Place::World(at, _) = holo.place else {
            return true;
        };
        let linger = if holograms.live.contains(&holo.surface) {
            LINGER
        } else {
            0.0
        };
        holo.reach == 0.0 || at.xz().distance(player.at.xz()) < holo.reach + linger
    };
    let unfolded = HOLOS.iter().filter(|holo| open(holo.surface));
    let now = Holograms {
        open: unfolded.clone().map(|holo| holo.surface).collect(),
        live: unfolded
            .filter(|holo| live(holo))
            .map(|holo| holo.surface)
            .collect(),
        held: player.held,
    };
    holograms.set_if_neq(now);
}

/// The terminal's wordmark breaks up every few seconds while someone is
/// there to read it.
fn stutter(
    time: Res<Time>,
    holograms: Res<Holograms>,
    mut wait: Local<f32>,
    mut glitches: MessageWriter<GlitchHolo>,
) {
    if !holograms.live.contains(&Surface::Controls) {
        return;
    }
    *wait -= time.delta_secs();
    if *wait <= 0.0 {
        // Three to seven seconds, never the same twice running.
        *wait = 5.0 + 2.0 * (time.elapsed_secs() * 12.9898).sin();
        glitches.write(GlitchHolo(Surface::Controls));
    }
}

/// Ease each hologram's presence toward its open state and its power
/// toward whether it is live; show it while any of it is there and hand
/// the material both.
fn unfold(
    time: Res<Time>,
    holograms: Res<Holograms>,
    mut quads: Query<(
        &mut HoloQuad,
        &mut Visibility,
        &MeshMaterial3d<HologramMaterial>,
    )>,
    mut materials: ResMut<Assets<HologramMaterial>>,
) {
    let dt = time.delta_secs();
    let step = |now: f32, target: f32, secs: f32| {
        (now + (target - now).signum() * dt / secs).clamp(0.0, 1.0)
    };
    for (mut quad, mut visibility, material) in &mut quads {
        let holo = quad.holo;
        let open = holograms.open.contains(&holo.surface);
        let presence = if open { 1.0 } else { 0.0 };
        let power = if holo.reach == 0.0 || holograms.live.contains(&holo.surface) {
            1.0
        } else {
            0.0
        };
        if quad.presence == presence && quad.power == power {
            continue;
        }
        let rate = if open { OPEN_SECS } else { CLOSE_SECS };
        quad.presence = step(quad.presence, presence, rate);
        quad.power = step(quad.power, power, WAKE_SECS);
        visibility.set_if_neq(if quad.presence > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.look.x = quad.presence;
            material.shape.w = quad.power;
        }
    }
}

/// The screen that holds the camera draws the reticle where its cursor
/// is. Straight from the cursor, not from where the picking pointer got
/// to: that is this frame's mouse.
fn point(
    player: Res<Player>,
    quads: Query<(&HoloQuad, &MeshMaterial3d<HologramMaterial>)>,
    mut materials: ResMut<Assets<HologramMaterial>>,
) {
    for (quad, material) in &quads {
        let Some(look) = materials.get(&material.0) else {
            continue;
        };
        let holo = quad.holo;
        let cursor = if player.mouse && player.held == Some(holo.surface) {
            // Meters from the center → 0..1 from the top left.
            let size = Vec2::new(holo.width_m, holo.width_m * holo.px.y / holo.px.x);
            let uv = Vec2::new(0.5, 0.5) + player.cursor * Vec2::new(1.0, -1.0) / size;
            uv.extend(1.0).extend(0.0)
        } else {
            Vec4::ZERO
        };
        if look.cursor != cursor
            && let Some(mut look) = materials.get_mut(&material.0)
        {
            look.cursor = cursor;
        }
    }
}
