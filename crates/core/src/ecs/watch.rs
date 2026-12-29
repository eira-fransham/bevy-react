//! What JS has read, and which of it has changed since.

use std::collections::BTreeMap;

use bevy::ecs::change_detection::Tick;
use bevy::ecs::component::ComponentId;
use bevy::ecs::entity_disabling::DefaultQueryFilters;
use bevy::prelude::*;

use super::value::{ReadFn, TypeScriptRegistry, Use, to_json};

/// What JS watches, by the handles it knows them by.
#[derive(Default)]
pub(crate) struct Watches {
    last: u32,
    all: BTreeMap<u32, Watch>,
}

struct Watch {
    target: Target,
    component: ComponentId,
    read: ReadFn,
    seen: Seen,
}

/// Which entity's component it is.
#[derive(Clone, Copy)]
enum Target {
    Entity(Entity),
    /// The resource's own entity.
    Resource,
    /// The only entity that has it.
    Single,
}

/// What the last read found.
#[derive(Clone, Copy, PartialEq)]
enum Seen {
    /// Not read since it was last reported, so there is nothing to compare.
    Nothing,
    Absent,
    At(Entity, Tick),
}

impl Watches {
    /// Starts watching the component or resource with the type path `path`.
    /// `target` is an entity's bits in decimal, `resource` or `single`.
    pub fn add(
        &mut self,
        registry: &TypeScriptRegistry,
        target: &str,
        path: &str,
    ) -> Result<u32, String> {
        let used = registry.get(path).map(|entry| entry.used);
        let (target, component, read) = match (target, used) {
            ("resource", Some(Use::Resource(id, read))) => (Target::Resource, id, read),
            ("single", Some(Use::Component(id, read))) => (Target::Single, id, read),
            (bits, Some(Use::Component(id, read))) => {
                let entity = bits.parse().ok().and_then(Entity::try_from_bits);
                let entity = entity.ok_or_else(|| format!("{bits} is not an entity"))?;
                (Target::Entity(entity), id, read)
            }
            ("resource", _) => return Err(format!("{path} is not registered as a resource")),
            _ => return Err(format!("{path} is not registered as a component")),
        };
        self.last += 1;
        self.all.insert(
            self.last,
            Watch {
                target,
                component,
                read,
                seen: Seen::Nothing,
            },
        );
        Ok(self.last)
    }

    pub fn remove(&mut self, handle: u32) {
        self.all.remove(&handle);
    }

    /// The value as JSON, or `None` if there is none.
    pub fn read(&mut self, world: &World, handle: u32) -> Result<Option<String>, String> {
        let watch = self
            .all
            .get_mut(&handle)
            .ok_or_else(|| format!("nothing is watched as {handle}"))?;
        watch.seen = watch.now(world);
        let Seen::At(entity, _) = watch.seen else {
            return Ok(None);
        };
        if let Target::Single = watch.target {
            return to_json(&entity, world.resource::<TypeScriptRegistry>()).map(Some);
        }
        (watch.read)(world.entity(entity))
            .map(|value| to_json(value, world.resource::<TypeScriptRegistry>()))
            .transpose()
    }

    /// The handles whose value may differ from what was last read. Each is
    /// reported once until it is read again.
    pub fn changed(&mut self, world: &World) -> Vec<u32> {
        let mut changed = Vec::new();
        for (handle, watch) in &mut self.all {
            if watch.seen != Seen::Nothing && watch.now(world) != watch.seen {
                watch.seen = Seen::Nothing;
                changed.push(*handle);
            }
        }
        changed
    }
}

impl Watch {
    fn now(&self, world: &World) -> Seen {
        let entity = match self.target {
            Target::Entity(entity) => Some(entity),
            Target::Resource => world.resource_entities().get(self.component),
            Target::Single => return single(world, self.component),
        };
        entity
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

/// The one entity with `component` that a query would find. Its tick is always
/// the same: what is read is the entity, not the component's value.
fn single(world: &World, component: ComponentId) -> Seen {
    let archetypes = world.archetypes();
    let hidden: Vec<_> = world
        .get_resource::<DefaultQueryFilters>()
        .into_iter()
        .flat_map(DefaultQueryFilters::disabling_ids)
        .filter(|id| *id != component)
        .collect();
    let mut entities = archetypes
        .component_index()
        .get(&component)
        .into_iter()
        .flat_map(|holders| holders.keys())
        .filter_map(|id| archetypes.get(*id))
        .filter(|archetype| !hidden.iter().any(|id| archetype.contains(*id)))
        .flat_map(|archetype| archetype.entities());
    match (entities.next(), entities.next()) {
        (Some(only), None) => Seen::At(only.id(), Tick::new(0)),
        _ => Seen::Absent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::ReactEcsAppExt;

    #[derive(Component, Reflect)]
    struct Label(String);

    #[derive(Component, Reflect)]
    #[relationship_target(relationship = OnTrack)]
    struct Clips(Vec<Entity>);

    #[derive(Component)]
    #[relationship(relationship_target = Clips)]
    struct OnTrack(Entity);

    #[derive(Resource, Reflect)]
    struct Playing(bool);

    const NONE: [u32; 0] = [];

    struct Fixture {
        world: World,
        watches: Watches,
    }

    impl Fixture {
        fn new() -> Self {
            let mut app = App::new();
            app.register_typescript_component::<Label>()
                .register_typescript_component::<Clips>()
                .register_typescript_resource::<Playing>();
            Self {
                world: std::mem::take(app.world_mut()),
                watches: Watches::default(),
            }
        }

        fn watch<T: TypePath>(&mut self, target: &str) -> u32 {
            let registry = self.world.resource::<TypeScriptRegistry>();
            self.watches.add(registry, target, T::type_path()).unwrap()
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
        let entity = f.world.spawn(label("Bass")).id();
        let other = f.world.spawn(label("Drums")).id();
        let (watch, quiet) = (f.watch_on::<Label>(entity), f.watch_on::<Label>(other));
        assert_eq!(f.changed(), NONE, "nothing was read yet");
        assert_eq!(f.read(watch).as_deref(), Some("\"Bass\""));
        f.read(quiet);
        assert_eq!(f.changed(), NONE);

        f.world.get_mut::<Label>(entity).unwrap().0 = "Keys".into();
        assert_eq!(f.changed(), [watch]);
        f.world.get_mut::<Label>(entity).unwrap().0 = "Strings".into();
        assert_eq!(f.changed(), NONE, "it wasn't read since");
        assert_eq!(f.read(watch).as_deref(), Some("\"Strings\""));
        assert_eq!(f.changed(), NONE);

        f.watches.remove(watch);
        f.world.get_mut::<Label>(entity).unwrap().0 = "Voice".into();
        assert_eq!(f.changed(), NONE);
        assert!(f.watches.read(&f.world, watch).is_err());
    }

    #[test]
    fn reports_removal_despawning_and_return() {
        let mut f = Fixture::new();
        let entity = f.world.spawn(label("Bass")).id();
        let watch = f.watch_on::<Label>(entity);
        f.read(watch);
        f.world.entity_mut(entity).remove::<Label>();
        assert_eq!(f.changed(), [watch]);
        assert_eq!(f.read(watch), None);
        assert_eq!(f.changed(), NONE);

        f.world.entity_mut(entity).insert(label("Bass"));
        assert_eq!(f.changed(), [watch]);
        f.read(watch);

        // Gone and back between two checks.
        f.world.entity_mut(entity).remove::<Label>();
        f.world.entity_mut(entity).insert(label("Bass"));
        assert_eq!(f.changed(), [watch]);
        f.read(watch);

        f.world.despawn(entity);
        assert_eq!(f.changed(), [watch]);
        assert_eq!(f.read(watch), None);
    }

    #[test]
    fn reports_a_relationship_when_an_entity_joins_or_leaves() {
        let mut f = Fixture::new();
        let track = f.world.spawn_empty().id();
        let watch = f.watch_on::<Clips>(track);
        assert_eq!(f.read(watch), None);
        let clip = f.world.spawn(OnTrack(track)).id();
        assert_eq!(f.changed(), [watch]);
        assert_eq!(f.read(watch), Some(format!("[{}]", json(clip))));
        let second = f.world.spawn(OnTrack(track)).id();
        assert_eq!(f.changed(), [watch]);
        f.read(watch);
        f.world.despawn(clip);
        assert_eq!(f.changed(), [watch]);
        assert_eq!(f.read(watch), Some(format!("[{}]", json(second))));
    }

    #[test]
    fn follows_a_resource_and_the_single_entity() {
        let mut f = Fixture::new();
        let playing = f.watch::<Playing>("resource");
        assert_eq!(f.read(playing), None);
        f.world.insert_resource(Playing(false));
        assert_eq!(f.changed(), [playing]);
        assert_eq!(f.read(playing).as_deref(), Some("false"));
        f.world.resource_mut::<Playing>().0 = true;
        assert_eq!(f.changed(), [playing]);
        assert_eq!(f.read(playing).as_deref(), Some("true"));
        f.world.remove_resource::<Playing>();
        assert_eq!(f.changed(), [playing]);
        assert_eq!(f.read(playing), None);

        let only = f.watch::<Label>("single");
        assert_eq!(f.read(only), None);
        let first = f.world.spawn(label("a")).id();
        assert_eq!(f.changed(), [only]);
        assert_eq!(f.read(only), Some(json(first)));
        f.world.get_mut::<Label>(first).unwrap().0 = "b".into();
        assert_eq!(f.changed(), NONE, "it is the same entity");
        // In another archetype.
        let second = f.world.spawn((label("c"), Clips(vec![]))).id();
        assert_eq!(f.changed(), [only]);
        assert_eq!(f.read(only), None, "there are two");
        f.world.despawn(first);
        assert_eq!(f.changed(), [only]);
        assert_eq!(f.read(only), Some(json(second)));
    }

    #[test]
    fn only_what_is_registered_can_be_watched() {
        let f = Fixture::new();
        let registry = f.world.resource::<TypeScriptRegistry>();
        let mut watches = Watches::default();
        for (target, path) in [
            ("1", "nowhere::Nothing"),
            ("1", Playing::type_path()),
            ("resource", Label::type_path()),
            ("bogus", Label::type_path()),
        ] {
            assert!(
                watches.add(registry, target, path).is_err(),
                "{target} {path}"
            );
        }
    }
}
