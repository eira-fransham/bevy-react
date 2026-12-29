//! The whole way from the ECS to the screen and back: the example's own
//! bundle, in a real app without a window, on each engine.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::system::RunSystemOnce;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use bevy_react::prelude::*;
use bevy_react::{JsEngine, ReactAppExt};
use ecs::*;

const LONG: Duration = Duration::from_secs(20);

struct Fixture(App);

impl Fixture {
    /// Runs until the UI is on screen.
    fn new(engine: JsEngine, bundle: PathBuf, hot_reload: bool) -> Self {
        assert!(
            bundle.exists(),
            "{} is missing: run `npm run build -w ecs`",
            bundle.display()
        );
        let react = ReactUiPlugin::new(bundle)
            .engine(engine)
            .hot_reload(hot_reload);
        let mut f = Self(headless(react));
        f.0.update();
        f.update_until("the UI to show", |f| f.text("status").is_some());
        f
    }

    fn update_until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < LONG, "waited too long for {what}");
            self.0.update();
        }
    }

    /// The element with the `name` prop `name`.
    fn node(&mut self, name: &str) -> Option<Entity> {
        let name = name.to_owned();
        let find = move |nodes: ReactNodes| nodes.get(&name);
        self.0.world_mut().run_system_once(find).unwrap()
    }

    fn text(&mut self, name: &str) -> Option<String> {
        let node = self.node(name)?;
        self.0.world().get::<Text>(node).map(|text| text.0.clone())
    }

    /// Where a clip is drawn, in pixels.
    fn left(&mut self, clip: Entity) -> Option<Val> {
        let node = self.node(&format!("clip {}", clip.to_bits()))?;
        self.0.world().get::<Node>(node).map(|node| node.left)
    }

    fn track_name(&mut self, track: Entity) -> Option<String> {
        self.text(&format!("track {}", track.to_bits()))
    }

    fn click(&mut self, name: &str) {
        let entity = self.node(name).expect("there is no such element");
        let location = Location {
            target: NormalizedRenderTarget::None {
                width: 100,
                height: 100,
            },
            position: Vec2::ZERO,
        };
        self.0.world_mut().write_message(PointerClick {
            entity,
            pointer: Pointer::new(PointerId::Mouse, location),
            button: PointerButton::Primary,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            duration: Duration::ZERO,
            count: 1,
        });
    }

    fn tracks(&mut self) -> Vec<Entity> {
        let world = self.0.world_mut();
        let mut tracks = world.query::<&Tracks>();
        tracks.single(world).unwrap().iter().collect()
    }

    fn clips(&mut self, track: Entity) -> Vec<Entity> {
        self.0.world().get::<Clips>(track).unwrap().iter().collect()
    }
}

fn each_engine(test: fn(JsEngine)) {
    for &engine in JsEngine::COMPILED {
        println!("on {engine:?}");
        test(engine);
    }
}

#[test]
fn a_click_moves_the_clip_in_the_same_frame() {
    each_engine(|engine| {
        let mut f = Fixture::new(engine, bundle(), false);
        let track = f.tracks()[0];
        let clip = f.clips(track)[1];
        assert_eq!(f.left(clip), Some(px(96)));

        f.click(&format!("clip {}", clip.to_bits()));
        f.0.update();
        let span = *f.0.world().get::<Span>(clip).unwrap();
        assert_eq!((span.start, span.end), (Beat(9.0), Beat(15.0)));
        assert_eq!(f.left(clip), Some(px(108)));
        assert_eq!(f.text("status").as_deref(), Some("Stopped, moved: 1"));
    });
}

#[test]
fn changes_made_in_bevy_are_drawn() {
    each_engine(|engine| {
        let mut f = Fixture::new(engine, bundle(), false);
        let tracks = f.tracks();
        let clips = f.clips(tracks[0]);

        f.0.world_mut().get_mut::<TrackName>(tracks[0]).unwrap().0 = "Bass".into();
        f.0.world_mut().resource_mut::<Playing>().0 = true;
        f.0.update();
        assert_eq!(f.track_name(tracks[0]).as_deref(), Some("Bass"));
        assert_eq!(f.text("status").as_deref(), Some("Playing, moved: 0"));

        let span = Span {
            start: Beat(100.0),
            end: Beat(101.0),
        };
        let added = f.0.world_mut().spawn((OnTrack(tracks[0]), span)).id();
        f.0.update();
        assert_eq!(f.left(added), Some(px(1200)));

        f.0.world_mut().entity_mut(clips[0]).despawn();
        f.0.world_mut().entity_mut(clips[1]).remove::<OnTrack>();
        f.0.update();
        assert_eq!(f.left(clips[0]), None);
        assert_eq!(f.left(clips[1]), None);
        assert!(f.left(clips[2]).is_some());

        // Its clips go with it.
        let others = f.clips(tracks[1]);
        f.0.world_mut().entity_mut(tracks[1]).despawn();
        f.0.update();
        assert_eq!(f.track_name(tracks[1]), None);
        assert_eq!(f.left(others[0]), None);
    });
}

#[test]
fn an_entity_event_reaches_its_observers() {
    #[derive(Resource, Default)]
    struct Renamed(Vec<(Entity, String)>);

    each_engine(|engine| {
        let mut f = Fixture::new(engine, bundle(), false);
        let track = f.tracks()[2];
        f.0.init_resource::<Renamed>();
        f.0.world_mut().entity_mut(track).observe(
            |rename: On<Rename>, mut renamed: ResMut<Renamed>| {
                renamed.0.push((rename.entity, rename.name.clone()));
            },
        );
        f.click(&format!("rename {}", track.to_bits()));
        f.0.update();
        assert_eq!(
            f.0.world().resource::<Renamed>().0,
            [(track, "Track 3!".to_string())]
        );
        assert_eq!(f.track_name(track).as_deref(), Some("Track 3!"));
    });
}

/// An app that draws on demand sleeps between frames, unless one is asked for.
#[test]
fn a_frame_is_asked_for_only_if_something_changed_after_the_pause() {
    fn asked(f: &mut Fixture) -> bool {
        let world = f.0.world_mut();
        world.resource_mut::<Messages<RequestRedraw>>().clear();
        f.0.update();
        !f.0.world().resource::<Messages<RequestRedraw>>().is_empty()
    }

    each_engine(|engine| {
        let mut f = Fixture::new(engine, bundle(), false);
        for _ in 0..10 {
            f.0.update();
        }
        for i in 0..10 {
            assert!(!asked(&mut f), "idle frame {i}");
        }

        #[derive(Resource)]
        struct Late;
        let track = f.tracks()[0];
        f.0.insert_resource(Late).add_systems(
            PostUpdate,
            (move |mut names: Query<&mut TrackName>, mut commands: Commands| {
                names.get_mut(track).unwrap().0 = "Late".into();
                commands.remove_resource::<Late>();
            })
            .run_if(resource_exists::<Late>),
        );
        assert!(asked(&mut f));
        assert_eq!(f.track_name(track).as_deref(), Some("Track 1"));
        f.0.update();
        assert_eq!(f.track_name(track).as_deref(), Some("Late"));
        assert!(!asked(&mut f));
    });
}

#[test]
fn a_hot_reload_keeps_state_and_goes_on_reading() {
    each_engine(|engine| {
        let dir =
            std::env::temp_dir().join(format!("bevy-react-ecs-{engine:?}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for file in ["vendor.js", "app.js"] {
            std::fs::copy(bundle().with_file_name(file), dir.join(file))
                .expect("run `npm run build -w ecs`");
        }
        let app_js = dir.join("app.js");
        let mut f = Fixture::new(engine, app_js.clone(), true);
        let track = f.tracks()[0];
        let clip = f.clips(track)[0];
        f.click(&format!("clip {}", clip.to_bits()));
        f.0.update();
        assert_eq!(f.text("status").as_deref(), Some("Stopped, moved: 1"));

        let source = std::fs::read_to_string(&app_js).unwrap();
        let edited = source.replace(", moved: ", ", moves: ");
        assert_ne!(edited, source);
        std::fs::write(&app_js, edited).unwrap();
        f.update_until("the reload", |f| {
            f.text("status").as_deref() == Some("Stopped, moves: 1")
        });

        f.0.world_mut().get_mut::<TrackName>(track).unwrap().0 = "Bass".into();
        f.click(&format!("clip {}", clip.to_bits()));
        f.0.update();
        assert_eq!(f.track_name(track).as_deref(), Some("Bass"));
        assert_eq!(f.left(clip), Some(px(24)));
        assert_eq!(f.text("status").as_deref(), Some("Stopped, moves: 2"));
        drop(f);
        std::fs::remove_dir_all(&dir).unwrap();
    });
}

#[test]
fn bindings_are_current() {
    let path = std::env::temp_dir().join(format!("bevy-react-ecs-{}.ts", std::process::id()));
    let mut app = App::new();
    register_types(&mut app);
    app.export_react_typescript(&path).unwrap();
    let exported = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/src/bevy.ts");
    assert!(
        std::fs::read_to_string(committed).unwrap_or_default() == exported,
        "run `npm run bevy:generate -w ecs`"
    );
}
