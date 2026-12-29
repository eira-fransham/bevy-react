//! The whole way from the ECS to the screen and back: the example's own
//! bundle, in a real app without a window, on each engine.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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

    fn node(&mut self, name: &str) -> Option<Entity> {
        node(&mut self.0, name)
    }

    fn text(&mut self, name: &str) -> Option<String> {
        let node = self.node(name)?;
        self.0.world().get::<Text>(node).map(|text| text.0.clone())
    }

    /// Where an item is drawn, in pixels.
    fn left(&mut self, item: Entity) -> Option<Val> {
        let node = self.node(&format!("item {}", item.to_bits()))?;
        self.0.world().get::<Node>(node).map(|node| node.left)
    }

    fn bag_name(&mut self, bag: Entity) -> Option<String> {
        self.text(&format!("bag {}", bag.to_bits()))
    }

    fn click(&mut self, name: &str) {
        click(&mut self.0, name);
    }

    fn bags(&mut self) -> Vec<Entity> {
        let world = self.0.world_mut();
        let mut bags = world.query::<&Bags>();
        bags.single(world).unwrap().iter().collect()
    }

    fn items(&mut self, bag: Entity) -> Vec<Entity> {
        self.0.world().get::<Items>(bag).unwrap().iter().collect()
    }
}

fn each_engine(test: fn(JsEngine)) {
    for &engine in JsEngine::COMPILED {
        println!("on {engine:?}");
        test(engine);
    }
}

#[test]
fn a_click_moves_the_item_in_the_same_frame() {
    each_engine(|engine| {
        let mut f = Fixture::new(engine, bundle(), false);
        let bag = f.bags()[0];
        let item = f.items(bag)[1];
        assert_eq!(f.left(item), Some(px(96)));

        f.click(&format!("item {}", item.to_bits()));
        f.0.update();
        let span = *f.0.world().get::<Span>(item).unwrap();
        assert_eq!((span.start, span.end), (Slot(9.0), Slot(15.0)));
        assert_eq!(f.left(item), Some(px(108)));
        assert_eq!(f.text("status").as_deref(), Some("Running, moved: 1"));
    });
}

#[test]
fn changes_made_in_bevy_are_drawn() {
    each_engine(|engine| {
        let mut f = Fixture::new(engine, bundle(), false);
        let bags = f.bags();
        let items = f.items(bags[0]);

        f.0.world_mut().get_mut::<BagName>(bags[0]).unwrap().0 = "Backpack".into();
        f.0.world_mut().resource_mut::<Paused>().0 = true;
        f.0.update();
        assert_eq!(f.bag_name(bags[0]).as_deref(), Some("Backpack"));
        assert_eq!(f.text("status").as_deref(), Some("Paused, moved: 0"));

        let span = Span {
            start: Slot(100.0),
            end: Slot(101.0),
        };
        let added = f.0.world_mut().spawn((InBag(bags[0]), span)).id();
        f.0.update();
        assert_eq!(f.left(added), Some(px(1200)));

        f.0.world_mut().entity_mut(items[0]).despawn();
        f.0.world_mut().entity_mut(items[1]).remove::<InBag>();
        f.0.update();
        assert_eq!(f.left(items[0]), None);
        assert_eq!(f.left(items[1]), None);
        assert!(f.left(items[2]).is_some());

        // Its items go with it.
        let others = f.items(bags[1]);
        f.0.world_mut().entity_mut(bags[1]).despawn();
        f.0.update();
        assert_eq!(f.bag_name(bags[1]), None);
        assert_eq!(f.left(others[0]), None);
    });
}

#[test]
fn an_entity_event_reaches_its_observers() {
    #[derive(Resource, Default)]
    struct Renamed(Vec<(Entity, String)>);

    each_engine(|engine| {
        let mut f = Fixture::new(engine, bundle(), false);
        let bag = f.bags()[2];
        f.0.init_resource::<Renamed>();
        f.0.world_mut().entity_mut(bag).observe(
            |rename: On<Rename>, mut renamed: ResMut<Renamed>| {
                renamed.0.push((rename.entity, rename.name.clone()));
            },
        );
        f.click(&format!("rename {}", bag.to_bits()));
        f.0.update();
        assert_eq!(
            f.0.world().resource::<Renamed>().0,
            [(bag, "Bag 3!".to_string())]
        );
        assert_eq!(f.bag_name(bag).as_deref(), Some("Bag 3!"));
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
        let bag = f.bags()[0];
        f.0.insert_resource(Late).add_systems(
            PostUpdate,
            (move |mut names: Query<&mut BagName>, mut commands: Commands| {
                names.get_mut(bag).unwrap().0 = "Late".into();
                commands.remove_resource::<Late>();
            })
            .run_if(resource_exists::<Late>),
        );
        assert!(asked(&mut f));
        assert_eq!(f.bag_name(bag).as_deref(), Some("Bag 1"));
        f.0.update();
        assert_eq!(f.bag_name(bag).as_deref(), Some("Late"));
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
        let bag = f.bags()[0];
        let item = f.items(bag)[0];
        f.click(&format!("item {}", item.to_bits()));
        f.0.update();
        assert_eq!(f.text("status").as_deref(), Some("Running, moved: 1"));

        let source = std::fs::read_to_string(&app_js).unwrap();
        let edited = source.replace(", moved: ", ", moves: ");
        assert_ne!(edited, source);
        std::fs::write(&app_js, edited).unwrap();
        f.update_until("the reload", |f| {
            f.text("status").as_deref() == Some("Running, moves: 1")
        });

        f.0.world_mut().get_mut::<BagName>(bag).unwrap().0 = "Backpack".into();
        f.click(&format!("item {}", item.to_bits()));
        f.0.update();
        assert_eq!(f.bag_name(bag).as_deref(), Some("Backpack"));
        assert_eq!(f.left(item), Some(px(24)));
        assert_eq!(f.text("status").as_deref(), Some("Running, moves: 2"));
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
