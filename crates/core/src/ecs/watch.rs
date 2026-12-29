//! What JS has read, and which of it has changed since.

use std::collections::BTreeMap;

use bevy::ecs::change_detection::Tick;
use bevy::ecs::component::ComponentId;
use bevy::ecs::entity_disabling::DefaultQueryFilters;
use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

use super::value::{ReactTypeRegistry, ReadFn, Use, to_json};

/// What JS watches, by the handles it knows them by.
#[derive(Default)]
pub(crate) struct Watches {
    last: u32,
    all: BTreeMap<u32, Watch>,
}

enum Watch {
    Value(Value),
    Matching(Matching),
    Messages(Inbox),
}

impl Watches {
    /// Starts watching what `target` says:
    ///
    /// - an entity's bits in decimal: its component with the type path `path`,
    /// - `resource`: the resource with that type path,
    /// - `matching`: the entities that a query finds. `path` is JSON, the type
    ///   paths of the components that they have and of those that they lack,
    /// - `messages`: the messages of that type, from now on.
    pub fn add(&mut self, world: &World, target: &str, path: &str) -> Result<u32, String> {
        let registry = world
            .get_resource::<ReactTypeRegistry>()
            .ok_or("no types are registered for TypeScript")?;
        let component = |path: &str| match registry.get(path).map(|entry| entry.used) {
            Some(Use::Component(id, read)) => Ok((id, read)),
            _ => Err(format!("{path} is not registered as a component")),
        };
        let watch = match target {
            "resource" => match registry.get(path).map(|entry| entry.used) {
                Some(Use::Resource(id, read)) => Watch::Value(Value::new(None, id, read)),
                _ => return Err(format!("{path} is not registered as a resource")),
            },
            "messages" => match registry.get(path).map(|entry| entry.used) {
                Some(Use::Message { inbox, .. }) => Watch::Messages(inbox(world)),
                _ => return Err(format!("{path} is not registered as a message")),
            },
            "matching" => {
                let (with, without): (Vec<String>, Vec<String>) =
                    serde_json::from_str(path).map_err(|error| error.to_string())?;
                let ids = |paths: Vec<String>| {
                    paths
                        .iter()
                        .map(|path| Ok(component(path)?.0))
                        .collect::<Result<Vec<_>, String>>()
                };
                Watch::Matching(Matching {
                    with: ids(with)?,
                    without: ids(without)?,
                    seen: None,
                })
            }
            bits => {
                let entity = bits.parse().ok().and_then(Entity::try_from_bits);
                let entity = entity.ok_or_else(|| format!("{bits} is not an entity"))?;
                let (id, read) = component(path)?;
                Watch::Value(Value::new(Some(entity), id, read))
            }
        };
        self.last += 1;
        self.all.insert(self.last, watch);
        Ok(self.last)
    }

    pub fn remove(&mut self, handle: u32) {
        self.all.remove(&handle);
    }

    /// The value as JSON, or `None` if there is none. For messages, those that
    /// came since the last read.
    pub fn read(&mut self, world: &World, handle: u32) -> Result<Option<String>, String> {
        match self.all.get_mut(&handle) {
            Some(Watch::Value(value)) => value.read(world),
            Some(Watch::Matching(matching)) => matching.read(world).map(Some),
            Some(Watch::Messages(inbox)) => Ok(Some(inbox.take(world))),
            None => Err(format!("nothing is watched as {handle}")),
        }
    }

    /// The handles whose value may differ from what was last read, and those
    /// that have messages. Each is reported once until it is read again.
    pub fn changed(&mut self, world: &World) -> Vec<u32> {
        let mut changed = Vec::new();
        for (handle, watch) in &mut self.all {
            if match watch {
                Watch::Value(value) => value.changed(world),
                Watch::Matching(matching) => matching.changed(world),
                Watch::Messages(inbox) => inbox.changed(world),
            } {
                changed.push(*handle);
            }
        }
        changed
    }
}

/// An entity's component, or a resource.
struct Value {
    /// `None` for a resource, which is on its own entity.
    entity: Option<Entity>,
    component: ComponentId,
    read: ReadFn,
    seen: Seen,
}

/// What the last read found.
#[derive(Clone, Copy, PartialEq)]
enum Seen {
    /// Not read since it was last reported, so there is nothing to compare.
    Nothing,
    Absent,
    At(Entity, Tick),
}

impl Value {
    fn new(entity: Option<Entity>, component: ComponentId, read: ReadFn) -> Self {
        Self {
            entity,
            component,
            read,
            seen: Seen::Nothing,
        }
    }

    fn read(&mut self, world: &World) -> Result<Option<String>, String> {
        self.seen = self.now(world);
        let Seen::At(entity, _) = self.seen else {
            return Ok(None);
        };
        (self.read)(world.entity(entity))
            .map(|value| to_json(value, world.resource::<ReactTypeRegistry>()))
            .transpose()
    }

    fn changed(&mut self, world: &World) -> bool {
        let changed = self.seen != Seen::Nothing && self.now(world) != self.seen;
        if changed {
            self.seen = Seen::Nothing;
        }
        changed
    }

    fn now(&self, world: &World) -> Seen {
        self.entity
            .or_else(|| world.resource_entities().get(self.component))
            .and_then(|entity| {
                let ticks = world
                    .get_entity(entity)
                    .ok()?
                    .get_change_ticks_by_id(self.component)?;
                Some(Seen::At(entity, ticks.changed))
            })
            .unwrap_or(Seen::Absent)
    }
}

/// The entities that a query finds.
struct Matching {
    with: Vec<ComponentId>,
    without: Vec<ComponentId>,
    /// What the last read found, or `None` if it was reported since.
    seen: Option<Vec<Entity>>,
}

impl Matching {
    fn read(&mut self, world: &World) -> Result<String, String> {
        let found = self.now(world);
        let json = to_json(&found, world.resource::<ReactTypeRegistry>());
        self.seen = Some(found);
        json
    }

    fn changed(&mut self, world: &World) -> bool {
        let changed = self
            .seen
            .as_ref()
            .is_some_and(|seen| *seen != self.now(world));
        if changed {
            self.seen = None;
        }
        changed
    }

    /// In the entities' own order, as the order within the `World` changes when
    /// an unrelated component comes or goes.
    fn now(&self, world: &World) -> Vec<Entity> {
        let named = |id: &ComponentId| self.with.contains(id) || self.without.contains(id);
        let hidden: Vec<_> = world
            .get_resource::<DefaultQueryFilters>()
            .into_iter()
            .flat_map(DefaultQueryFilters::disabling_ids)
            .filter(|id| !named(id))
            .collect();
        let mut found: Vec<_> = world
            .archetypes()
            .iter()
            .filter(|archetype| {
                self.with.iter().all(|id| archetype.contains(*id))
                    && !self
                        .without
                        .iter()
                        .chain(&hidden)
                        .any(|id| archetype.contains(*id))
            })
            .flat_map(|archetype| archetype.entities())
            .map(|entity| entity.id())
            .collect();
        // By index: the bits of a later entity can be lower.
        found.sort_unstable_by_key(|entity| entity.index_u32());
        found
    }
}

/// Adds the messages written since the last call, as JSON.
type Collect = Box<dyn FnMut(&World, &mut Vec<String>) + Send>;

/// The messages that JS hasn't read yet. They are kept here because Bevy drops
/// its own after two frames, and JS may be busy for longer.
pub(crate) struct Inbox {
    collect: Collect,
    waiting: Vec<String>,
    /// Whether JS knows that messages are waiting.
    reported: bool,
}

impl Inbox {
    /// For the messages that come after this.
    pub fn new<M: Message + Reflect>(world: &World) -> Self {
        let mut cursor: MessageCursor<M> = world
            .get_resource::<Messages<M>>()
            .map(Messages::get_cursor_current)
            .unwrap_or_default();
        Self {
            collect: Box::new(move |world, waiting| {
                let Some(messages) = world.get_resource::<Messages<M>>() else {
                    return;
                };
                let registry = world.resource::<ReactTypeRegistry>();
                for message in cursor.read(messages) {
                    match to_json(message, registry) {
                        Ok(json) => waiting.push(json),
                        Err(error) => {
                            tracing::error!(target: "bevy_react_core::js", "{error}");
                        }
                    }
                }
            }),
            waiting: Vec::new(),
            reported: false,
        }
    }

    fn take(&mut self, world: &World) -> String {
        (self.collect)(world, &mut self.waiting);
        self.reported = false;
        format!("[{}]", std::mem::take(&mut self.waiting).join(","))
    }

    fn changed(&mut self, world: &World) -> bool {
        (self.collect)(world, &mut self.waiting);
        let news = !self.waiting.is_empty() && !self.reported;
        self.reported |= news;
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::ReactEcsAppExt;

    #[derive(Component, Reflect)]
    struct Label(String);

    #[derive(Component, Reflect)]
    #[relationship_target(relationship = InBag)]
    struct Items(Vec<Entity>);

    #[derive(Component)]
    #[relationship(relationship_target = Items)]
    struct InBag(Entity);

    #[derive(Component, Reflect)]
    struct Locked;

    #[derive(Resource, Reflect)]
    struct Paused(bool);

    #[derive(Message, Reflect)]
    struct Opened(u8);

    const NONE: [u32; 0] = [];

    struct Fixture {
        world: World,
        watches: Watches,
    }

    impl Fixture {
        fn new() -> Self {
            let mut app = App::new();
            app.register_react_component::<Label>()
                .register_react_component::<Items>()
                .register_react_component::<Locked>()
                .register_react_message::<Opened>()
                .register_react_resource::<Paused>();
            Self {
                world: std::mem::take(app.world_mut()),
                watches: Watches::default(),
            }
        }

        fn watch<T: TypePath>(&mut self, target: &str) -> u32 {
            self.watches
                .add(&self.world, target, T::type_path())
                .unwrap()
        }

        fn watch_matching(&mut self, with: &[&str], without: &[&str]) -> u32 {
            let query = serde_json::json!([with, without]).to_string();
            self.watches.add(&self.world, "matching", &query).unwrap()
        }

        fn watch_on<T: TypePath>(&mut self, entity: Entity) -> u32 {
            self.watch::<T>(&entity.to_bits().to_string())
        }

        fn read(&mut self, handle: u32) -> Option<String> {
            self.watches.read(&self.world, handle).unwrap()
        }

        fn changed(&mut self) -> Vec<u32> {
            let changed = self.watches.changed(&self.world);
            self.world.increment_change_tick();
            changed
        }
    }

    fn label(text: &str) -> Label {
        Label(text.into())
    }

    fn json(entity: Entity) -> String {
        format!("\"\\u0001{}\"", entity.to_bits())
    }

    #[test]
    fn reports_a_change_once_until_it_is_read_again() {
        let mut f = Fixture::new();
        let entity = f.world.spawn(label("Backpack")).id();
        let other = f.world.spawn(label("Satchel")).id();
        let (watch, quiet) = (f.watch_on::<Label>(entity), f.watch_on::<Label>(other));
        assert_eq!(f.changed(), NONE, "nothing was read yet");
        assert_eq!(f.read(watch).as_deref(), Some("\"Backpack\""));
        f.read(quiet);
        assert_eq!(f.changed(), NONE);

        f.world.get_mut::<Label>(entity).unwrap().0 = "Pouch".into();
        assert_eq!(f.changed(), [watch]);
        f.world.get_mut::<Label>(entity).unwrap().0 = "Purse".into();
        assert_eq!(f.changed(), NONE, "it wasn't read since");
        assert_eq!(f.read(watch).as_deref(), Some("\"Purse\""));
        assert_eq!(f.changed(), NONE);

        f.watches.remove(watch);
        f.world.get_mut::<Label>(entity).unwrap().0 = "Chest".into();
        assert_eq!(f.changed(), NONE);
        assert!(f.watches.read(&f.world, watch).is_err());
    }

    #[test]
    fn reports_removal_despawning_and_return() {
        let mut f = Fixture::new();
        let entity = f.world.spawn(label("Backpack")).id();
        let watch = f.watch_on::<Label>(entity);
        f.read(watch);
        f.world.entity_mut(entity).remove::<Label>();
        assert_eq!(f.changed(), [watch]);
        assert_eq!(f.read(watch), None);
        assert_eq!(f.changed(), NONE);

        f.world.entity_mut(entity).insert(label("Backpack"));
        assert_eq!(f.changed(), [watch]);
        f.read(watch);

        // Gone and back between two checks.
        f.world.entity_mut(entity).remove::<Label>();
        f.world.entity_mut(entity).insert(label("Backpack"));
        assert_eq!(f.changed(), [watch]);
        f.read(watch);

        f.world.despawn(entity);
        assert_eq!(f.changed(), [watch]);
        assert_eq!(f.read(watch), None);
    }

    #[test]
    fn reports_a_relationship_when_an_entity_joins_or_leaves() {
        let mut f = Fixture::new();
        let bag = f.world.spawn_empty().id();
        let watch = f.watch_on::<Items>(bag);
        assert_eq!(f.read(watch), None);
        let item = f.world.spawn(InBag(bag)).id();
        assert_eq!(f.changed(), [watch]);
        assert_eq!(f.read(watch), Some(format!("[{}]", json(item))));
        let second = f.world.spawn(InBag(bag)).id();
        assert_eq!(f.changed(), [watch]);
        f.read(watch);
        f.world.despawn(item);
        assert_eq!(f.changed(), [watch]);
        assert_eq!(f.read(watch), Some(format!("[{}]", json(second))));
    }

    #[test]
    fn follows_a_resource() {
        let mut f = Fixture::new();
        let paused = f.watch::<Paused>("resource");
        assert_eq!(f.read(paused), None);
        f.world.insert_resource(Paused(false));
        assert_eq!(f.changed(), [paused]);
        assert_eq!(f.read(paused).as_deref(), Some("false"));
        f.world.resource_mut::<Paused>().0 = true;
        assert_eq!(f.changed(), [paused]);
        assert_eq!(f.read(paused).as_deref(), Some("true"));
        f.world.remove_resource::<Paused>();
        assert_eq!(f.changed(), [paused]);
        assert_eq!(f.read(paused), None);
    }

    #[test]
    fn follows_which_entities_match() {
        let list = |entities: &[Entity]| {
            let items: Vec<_> = entities.iter().map(|entity| json(*entity)).collect();
            Some(format!("[{}]", items.join(",")))
        };
        let mut f = Fixture::new();
        let (label_path, locked) = (Label::type_path(), Locked::type_path());
        let all = f.watch_matching(&[label_path], &[]);
        let open = f.watch_matching(&[label_path], &[locked]);
        assert_eq!(f.read(all), list(&[]));
        let first = f.world.spawn(label("a")).id();
        assert_eq!(f.changed(), [all], "`open` wasn't read yet");
        assert_eq!(f.read(all), list(&[first]));
        assert_eq!(f.read(open), list(&[first]));

        f.world.get_mut::<Label>(first).unwrap().0 = "b".into();
        assert_eq!(f.changed(), NONE, "it is the same entity");
        let second = f.world.spawn((label("c"), Items(vec![]))).id();
        assert_eq!(f.changed(), [all, open]);
        assert_eq!(f.read(all), list(&[first, second]));
        f.read(open);

        // It moves to another archetype, but not in the list.
        f.world.entity_mut(first).insert(Locked);
        assert_eq!(f.changed(), [open]);
        assert_eq!(f.read(open), list(&[second]));
        assert_eq!(f.read(all), list(&[first, second]));

        f.world
            .entity_mut(second)
            .insert(bevy::ecs::entity_disabling::Disabled);
        assert_eq!(f.changed(), [all, open], "Bevy's queries skip it too");
        assert_eq!(f.read(all), list(&[first]));
    }

    #[test]
    fn gives_each_message_once_however_late() {
        let mut f = Fixture::new();
        f.world.write_message(Opened(1));
        let inbox = f.watch::<Opened>("messages");
        assert_eq!(f.changed(), NONE, "it was written before");
        f.world.write_message(Opened(2));
        assert_eq!(f.changed(), [inbox]);
        f.world.write_message(Opened(3));
        assert_eq!(f.changed(), NONE, "JS knows already");
        // Longer than Bevy keeps them.
        for _ in 0..3 {
            f.world.resource_mut::<Messages<Opened>>().update();
        }
        f.world.write_message(Opened(4));
        assert_eq!(f.read(inbox).as_deref(), Some("[2,3,4]"));
        assert_eq!(f.read(inbox).as_deref(), Some("[]"));
        assert_eq!(f.changed(), NONE);
        f.world.write_message(Opened(5));
        assert_eq!(f.changed(), [inbox]);
    }

    #[test]
    fn only_what_is_registered_can_be_watched() {
        let f = Fixture::new();
        let mut watches = Watches::default();
        for (target, path) in [
            ("1", "nowhere::Nothing"),
            ("1", Paused::type_path()),
            ("resource", Label::type_path()),
            ("bogus", Label::type_path()),
            ("messages", Label::type_path()),
            ("matching", "[[\"nowhere::Nothing\"],[]]"),
            ("matching", Label::type_path()),
        ] {
            assert!(
                watches.add(&f.world, target, path).is_err(),
                "{target} {path}"
            );
        }
    }
}
