//! The settings that really change Bevy: graphics (the datascape camera),
//! video (the window) and gamma (the camera's color grading, and the `gamma`
//! filter over the gamma screen's test image), and the volumes, which `sound`
//! follows. [`Settings`] holds them all, and React shows and changes it.

use bevy::core_pipeline::prepass::MotionVectorPrepass;
use bevy::post_process::bloom::Bloom;
use bevy::post_process::dof::DepthOfField;
use bevy::post_process::effect_stack::ChromaticAberration;
use bevy::post_process::motion_blur::MotionBlur;
use bevy::prelude::*;
use bevy::render::view::ColorGrading;
use bevy::window::{MonitorSelection, PresentMode, PrimaryWindow, VideoModeSelection, WindowMode};
use bevy_react::{ReactAppExt, ReactEcsAppExt, react_filter};

use crate::datascape::MainCamera;

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.init_resource::<Stash>().add_systems(
            Update,
            (graphics, video, gamma).run_if(resource_changed::<Settings>),
        );
    }
}

/// The settings that Bevy applies. A selector holds the chosen option's index
/// (`ui/src/screens/settings/data.ts` has the options, and the defaults again).
#[derive(Resource, Reflect, Clone, PartialEq)]
pub struct Settings {
    /// The volumes, in percent.
    pub master: f32,
    pub sfx: f32,
    pub music: f32,
    /// Vertical field of view, degrees.
    pub fov: f32,
    /// Chromatic aberration.
    pub aberration: bool,
    /// Depth of field.
    pub focus: bool,
    /// Lens flare: the bloom.
    pub flare: bool,
    /// Motion blur: 0 = off, 1 = low, 2 = high.
    pub blur: u32,
    /// 1 = unchanged; above 1 lifts the darks, below sinks them.
    pub gamma: f32,
    /// 0 = windowed, 1 = borderless, 2 = fullscreen.
    pub mode: u32,
    /// The windowed size, in [`RESOLUTIONS`].
    pub resolution: u32,
    pub vsync: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master: 100.0,
            sfx: 100.0,
            music: 100.0,
            fov: 60.0,
            aberration: true,
            focus: true,
            flare: true,
            blur: 0,
            gamma: 1.0,
            mode: 0,
            resolution: 2,
            vsync: true,
        }
    }
}

/// The windowed sizes, physical px.
const RESOLUTIONS: [(u32, u32); 7] = [
    (1280, 720),
    (1366, 768),
    (1600, 900),
    (1920, 1080),
    (2560, 1440),
    (3200, 1800),
    (3840, 2160),
];

#[derive(Event, Reflect)]
struct ChangeSettings(Settings);

fn change(change: On<ChangeSettings>, mut settings: ResMut<Settings>) {
    settings.set_if_neq(change.0.clone());
}

/// Packing: `params[0].x` = value.
///
/// The gamma screen's test image, through the same curve the setting puts
/// on the world (`rgb^(1/value)`, the curve `ColorGrading` applies).
#[react_filter(shader = "shaders/gamma.wesl")]
struct Gamma {
    /// 1 = unchanged; above 1 brighter.
    #[serde(default = "one")]
    value: f32,
}

fn one() -> f32 {
    1.0
}

/// The settings' bindings (shared with the `--export-bindings` path).
pub fn register_bindings(app: &mut App) {
    app.add_react_filter::<Gamma>()
        .init_resource::<Settings>()
        .register_react_resource::<Settings>()
        .register_react_event::<ChangeSettings>()
        .add_observer(change);
}

/// The camera effects a setting switched off, as datascape.rs tuned them,
/// so switching them back on restores the exact look.
#[derive(Resource, Default)]
struct Stash {
    bloom: Option<Bloom>,
    focus: Option<DepthOfField>,
    chroma: Option<ChromaticAberration>,
}

type Effects<'a> = (
    Entity,
    &'a mut Projection,
    Option<&'a Bloom>,
    Option<&'a DepthOfField>,
    Option<&'a ChromaticAberration>,
);

fn graphics(
    settings: Res<Settings>,
    mut camera: Query<Effects, With<MainCamera>>,
    mut stash: ResMut<Stash>,
    mut commands: Commands,
) {
    let Ok((entity, mut projection, bloom, focus, chroma)) = camera.single_mut() else {
        return;
    };
    if let Projection::Perspective(p) = projection.as_mut() {
        p.fov = settings.fov.clamp(30.0, 120.0).to_radians();
    }
    let mut camera = commands.entity(entity);
    toggle(&mut camera, settings.flare, bloom, &mut stash.bloom);
    toggle(&mut camera, settings.focus, focus, &mut stash.focus);
    toggle(&mut camera, settings.aberration, chroma, &mut stash.chroma);
    match settings.blur {
        0 => {
            camera.remove::<(MotionBlur, MotionVectorPrepass)>();
        }
        level => {
            camera.insert(MotionBlur {
                shutter_angle: if level == 1 { 0.5 } else { 1.0 },
                samples: 3,
            });
        }
    }
}

/// Take an effect off the camera into the stash, or put it back.
fn toggle<C: Component + Clone>(
    camera: &mut EntityCommands,
    on: bool,
    current: Option<&C>,
    stash: &mut Option<C>,
) {
    match (on, current) {
        (false, Some(effect)) => {
            *stash = Some(effect.clone());
            camera.remove::<C>();
        }
        (true, None) => {
            if let Some(effect) = stash.take() {
                camera.insert(effect);
            }
        }
        _ => {}
    }
}

/// Mode, size and vsync, once one of them has changed, and each written only
/// when it differs: the window main.rs made (and `fit_ui_to_1080p`'s scale
/// factor) is left alone.
fn video(
    settings: Res<Settings>,
    mut applied: Local<Option<(u32, u32, bool)>>,
    mut window: Query<&mut Window, With<PrimaryWindow>>,
) {
    let wanted = (settings.mode, settings.resolution, settings.vsync);
    if applied.replace(wanted).is_none_or(|was| was == wanted) {
        return;
    }
    let Ok(mut window) = window.single_mut() else {
        return;
    };
    let mode = match settings.mode {
        1 => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
        2 => WindowMode::Fullscreen(MonitorSelection::Current, VideoModeSelection::Current),
        _ => WindowMode::Windowed,
    };
    let size = RESOLUTIONS[(settings.resolution as usize).min(RESOLUTIONS.len() - 1)];
    info!("video: {mode:?}, {size:?}, vsync {}", settings.vsync);
    if window.mode != mode {
        window.mode = mode;
    }
    let current = (window.physical_width(), window.physical_height());
    // The web build's canvas follows the page instead (`ui/index.html`).
    if !cfg!(target_arch = "wasm32") && mode == WindowMode::Windowed && size != current {
        window.resolution.set_physical_resolution(size.0, size.1);
    }
    let present = if settings.vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    if window.present_mode != present {
        window.present_mode = present;
    }
}

fn gamma(settings: Res<Settings>, mut camera: Query<&mut ColorGrading, With<MainCamera>>) {
    let value = settings.gamma.clamp(0.25, 4.0);
    for mut grading in &mut camera {
        for section in grading.all_sections_mut() {
            section.gamma = value;
        }
    }
}
