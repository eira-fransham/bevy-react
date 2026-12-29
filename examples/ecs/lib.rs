//! Bags of items that live in the ECS, drawn by React components that read
//! them there.

use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::system::RunSystemOnce;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::*;
use bevy_react::ecs::TypeScriptValue;
use bevy_react::prelude::*;

const BAGS: usize = 8;
const ITEMS: usize = 50;

/// A position or a length in slots. Never negative.
#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
#[reflect(opaque)]
pub struct Slot(pub f64);

impl TypeScriptValue for Slot {
    type As = f64;

    fn to_typescript(&self) -> f64 {
        self.0
    }

    fn from_typescript(slots: f64) -> Result<Self, String> {
        if slots >= 0.0 && slots.is_finite() {
            Ok(Self(slots))
        } else {
            Err(format!("{slots} is not a slot"))
        }
    }
}

/// What everything else belongs to.
#[derive(Component, Reflect, Default)]
pub struct Inventory;

/// An inventory's bags.
#[derive(Component, Reflect)]
#[relationship_target(relationship = BagOf, linked_spawn)]
pub struct Bags(Vec<Entity>);

#[derive(Component)]
#[relationship(relationship_target = Bags)]
pub struct BagOf(pub Entity);

#[derive(Component, Reflect, Clone)]
pub struct BagName(pub String);

/// The items in a bag, in no particular order.
#[derive(Component, Reflect)]
#[relationship_target(relationship = InBag, linked_spawn)]
pub struct Items(Vec<Entity>);

#[derive(Component)]
#[relationship(relationship_target = Items)]
pub struct InBag(pub Entity);

/// Where an item lies in its bag.
#[derive(Component, Reflect, Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub start: Slot,
    pub end: Slot,
}

#[derive(Resource, Reflect, Default)]
pub struct Paused(pub bool);

/// Moves an item to another place, and maybe to another bag.
#[derive(Event, Reflect, Clone, Debug)]
pub struct MoveItem {
    pub item: Entity,
    pub bag: Entity,
    pub start: Slot,
}

/// Renames a bag.
#[derive(EntityEvent, Reflect, Clone, Debug)]
pub struct Rename {
    pub entity: Entity,
    pub name: String,
}

/// Everything that `ui/src/bevy.ts` describes.
pub fn register_types(app: &mut App) {
    app.register_typescript_value::<Slot>()
        .register_typescript_component::<Inventory>()
        .register_typescript_component::<Bags>()
        .register_typescript_component::<BagName>()
        .register_typescript_component::<Items>()
        .register_typescript_component::<Span>()
        .register_typescript_resource::<Paused>()
        .register_typescript_event::<MoveItem>()
        .register_typescript_event::<Rename>();
}

/// The model: an inventory, and the observers that change it.
pub fn model(app: &mut App) {
    register_types(app);
    app.init_resource::<Paused>()
        .add_systems(Startup, spawn_inventory)
        .add_observer(
            |event: On<MoveItem>, mut spans: Query<&mut Span>, mut commands: Commands| {
                let Ok(mut span) = spans.get_mut(event.item) else {
                    return;
                };
                let length = span.end.0 - span.start.0;
                span.start = event.start;
                span.end = Slot(event.start.0 + length);
                commands.entity(event.item).insert(InBag(event.bag));
            },
        )
        .add_observer(|event: On<Rename>, mut names: Query<&mut BagName>| {
            if let Ok(mut name) = names.get_mut(event.entity) {
                name.0.clone_from(&event.name);
            }
        });
}

fn spawn_inventory(mut commands: Commands) {
    let inventory = commands.spawn(Inventory).id();
    let bags: Vec<_> = (0..BAGS)
        .map(|i| {
            let name = BagName(format!("Bag {}", i + 1));
            commands.spawn((BagOf(inventory), name)).id()
        })
        .collect();
    for i in 0..ITEMS {
        let start = (i / BAGS * 8) as f64;
        commands.spawn((
            InBag(bags[i % BAGS]),
            Span {
                start: Slot(start),
                end: Slot(start + 6.0),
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

/// The element with the `name` prop `name`.
pub fn node(app: &mut App, name: &str) -> Option<Entity> {
    let name = name.to_owned();
    let find = move |nodes: ReactNodes| nodes.get(&name);
    app.world_mut().run_system_once(find).unwrap()
}

/// Clicks the element with the `name` prop `name`, in the next update.
pub fn click(app: &mut App, name: &str) {
    let entity = node(app, name).expect("there is no such element");
    let location = Location {
        target: NormalizedRenderTarget::None {
            width: 100,
            height: 100,
        },
        position: Vec2::ZERO,
    };
    app.world_mut().write_message(PointerClick {
        entity,
        pointer: Pointer::new(PointerId::Mouse, location),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: Duration::ZERO,
        count: 1,
    });
}
