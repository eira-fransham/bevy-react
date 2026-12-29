//! Tracks of clips that live in the ECS, drawn by React components that read
//! them there (`ReactUiPlugin::lend_world`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::prelude::*;
use bevy_react::JsEngine;
use bevy_react::ecs::TypeScriptValue;
use bevy_react::prelude::*;

const LIMIT: Duration = Duration::from_millis(8);
const TRACKS: usize = 8;
const CLIPS: usize = 50;

/// A position or a length in beats. Never negative.
#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
#[reflect(opaque)]
pub struct Beat(pub f64);

impl TypeScriptValue for Beat {
    type As = f64;

    fn to_typescript(&self) -> f64 {
        self.0
    }

    fn from_typescript(beats: f64) -> Result<Self, String> {
        if beats >= 0.0 && beats.is_finite() {
            Ok(Self(beats))
        } else {
            Err(format!("{beats} is not a beat"))
        }
    }
}

/// What everything else belongs to.
#[derive(Component, Reflect, Default)]
pub struct Composition;

/// A composition's tracks.
#[derive(Component, Reflect)]
#[relationship_target(relationship = TrackOf, linked_spawn)]
pub struct Tracks(Vec<Entity>);

#[derive(Component)]
#[relationship(relationship_target = Tracks)]
pub struct TrackOf(pub Entity);

#[derive(Component, Reflect, Clone)]
pub struct TrackName(pub String);

/// The clips on a track, in no particular order.
#[derive(Component, Reflect)]
#[relationship_target(relationship = OnTrack, linked_spawn)]
pub struct Clips(Vec<Entity>);

#[derive(Component)]
#[relationship(relationship_target = Clips)]
pub struct OnTrack(pub Entity);

/// Where a clip lies on its track.
#[derive(Component, Reflect, Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub start: Beat,
    pub end: Beat,
}

#[derive(Resource, Reflect, Default)]
pub struct Playing(pub bool);

/// Moves a clip to another place, and maybe to another track.
#[derive(Event, Reflect, Clone, Debug)]
pub struct MoveClip {
    pub clip: Entity,
    pub track: Entity,
    pub start: Beat,
}

/// Renames a track.
#[derive(EntityEvent, Reflect, Clone, Debug)]
pub struct Rename {
    pub entity: Entity,
    pub name: String,
}

/// Everything that `ui/src/bevy.ts` describes.
pub fn register_types(app: &mut App) {
    app.register_typescript_value::<Beat>()
        .register_typescript_component::<Composition>()
        .register_typescript_component::<Tracks>()
        .register_typescript_component::<TrackName>()
        .register_typescript_component::<Clips>()
        .register_typescript_component::<Span>()
        .register_typescript_resource::<Playing>()
        .register_typescript_event::<MoveClip>()
        .register_typescript_event::<Rename>();
}

/// The model: a composition, and the observers that change it.
pub fn model(app: &mut App) {
    register_types(app);
    app.init_resource::<Playing>()
        .add_systems(Startup, spawn_composition)
        .add_observer(
            |event: On<MoveClip>, mut spans: Query<&mut Span>, mut commands: Commands| {
                let Ok(mut span) = spans.get_mut(event.clip) else {
                    return;
                };
                let length = span.end.0 - span.start.0;
                span.start = event.start;
                span.end = Beat(event.start.0 + length);
                commands.entity(event.clip).insert(OnTrack(event.track));
            },
        )
        .add_observer(|event: On<Rename>, mut names: Query<&mut TrackName>| {
            if let Ok(mut name) = names.get_mut(event.entity) {
                name.0.clone_from(&event.name);
            }
        });
}

fn spawn_composition(mut commands: Commands) {
    let composition = commands.spawn(Composition).id();
    let tracks: Vec<_> = (0..TRACKS)
        .map(|i| {
            let name = TrackName(format!("Track {}", i + 1));
            commands.spawn((TrackOf(composition), name)).id()
        })
        .collect();
    for i in 0..CLIPS {
        let start = (i / TRACKS * 8) as f64;
        commands.spawn((
            OnTrack(tracks[i % TRACKS]),
            Span {
                start: Beat(start),
                end: Beat(start + 6.0),
            },
        ));
    }
}

/// Where `npm run build -w ecs` puts the UI.
pub fn bundle() -> PathBuf {
    if cfg!(target_arch = "wasm32") {
        return "app.js".into();
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/dist/app.js")
}

/// React's plugin, on `engine` or the default one.
pub fn react(bundle: PathBuf, engine: Option<JsEngine>) -> ReactUiPlugin {
    let plugin = ReactUiPlugin::new(bundle).lend_world(LIMIT);
    match engine {
        Some(engine) => plugin.engine(engine),
        None => plugin,
    }
}

/// The app without a window.
pub fn headless(react: ReactUiPlugin) -> App {
    let mut app = App::new();
    app.add_plugins((
        bevy::app::TaskPoolPlugin::default(),
        bevy::time::TimePlugin,
        bevy::transform::TransformPlugin,
        bevy::input::InputPlugin,
        bevy::input_focus::InputFocusPlugin,
        bevy::window::WindowPlugin::default(),
        bevy::asset::AssetPlugin::default(),
    ));
    app.add_plugins((
        (
            bevy::image::ImagePlugin::default(),
            bevy::image::TextureAtlasPlugin,
        ),
        bevy::mesh::MeshPlugin,
        bevy::camera::CameraPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy::picking::input::PointerInputPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::ui_widgets::UiWidgetsPlugins,
    ));
    app.init_asset::<bevy::shader::Shader>();
    app.add_plugins(react);
    model(&mut app);
    while app.plugins_state() == bevy::app::PluginsState::Adding {
        std::thread::yield_now();
    }
    app.finish();
    app.cleanup();
    app
}
