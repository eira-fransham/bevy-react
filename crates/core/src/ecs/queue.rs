//! Applies the events and messages that JS sent.

use bevy::prelude::*;
use serde::Deserialize;

use super::ReactEventsApplied;
use super::value::{TypeScriptRegistry, Use, from_json, short_name};

#[derive(Deserialize)]
struct Sent {
    path: String,
    value: serde_json::Value,
}

/// Triggers and writes `json`'s events and messages, in order: each one's
/// observers have run, and their commands are applied, before the next. One
/// that can't be converted is logged and left out.
pub(crate) fn apply(world: &mut World, json: &str) -> Result<(), String> {
    let queue: Vec<Sent> = serde_json::from_str(json).map_err(|error| error.to_string())?;
    if queue.is_empty() {
        return Ok(());
    }
    for sent in &queue {
        // So that each one's changes have their own tick: JS may read between
        // two of them.
        world.increment_change_tick();
        if let Err(error) = send(world, sent) {
            tracing::error!(target: "bevy_react_core::js", "{error}");
        }
        world.flush();
    }
    world.trigger(ReactEventsApplied);
    world.flush();
    Ok(())
}

fn send(world: &mut World, sent: &Sent) -> Result<(), String> {
    let registry = world.resource::<TypeScriptRegistry>();
    let (info, send) = match registry
        .get(&sent.path)
        .map(|entry| (entry.info, entry.used))
    {
        Some((info, Use::Event(send) | Use::Message(send))) => (info, send),
        _ => {
            return Err(format!(
                "{} is not registered as an event or a message",
                sent.path
            ));
        }
    };
    let value = from_json(info, &sent.value, registry, short_name(info))?;
    send(world, value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::ReactEcsAppExt;

    #[derive(Event, Reflect)]
    struct Add(u8);

    #[derive(EntityEvent, Reflect)]
    struct Mark {
        entity: Entity,
    }

    #[derive(Message, Reflect, Debug, PartialEq)]
    struct Note(String);

    #[derive(Component)]
    struct Marked;

    #[derive(Resource, Default)]
    struct Log(Vec<String>);

    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<Log>()
            .register_typescript_event::<Add>()
            .register_typescript_event::<Mark>()
            .register_typescript_message::<Note>()
            .add_observer(
                |add: On<Add>, notes: Res<Messages<Note>>, mut log: ResMut<Log>| {
                    log.0.push(format!("add {} after {}", add.0, notes.len()));
                },
            )
            .add_observer(|mark: On<Mark>, mut commands: Commands| {
                commands.entity(mark.entity).insert(Marked);
            })
            .add_observer(
                |_: On<ReactEventsApplied>, marked: Query<&Marked>, mut log: ResMut<Log>| {
                    log.0.push(format!("applied, {} marked", marked.count()));
                },
            );
        app
    }

    #[test]
    fn applies_in_order_and_skips_what_it_cannot_convert() {
        let mut app = app();
        let entity = app.world_mut().spawn_empty().id();
        let (add, mark, note) = (Add::type_path(), Mark::type_path(), Note::type_path());
        let json = serde_json::json!([
            { "path": add, "value": 1 },
            { "path": note, "value": "hello" },
            { "path": add, "value": 1000 },
            { "path": "nowhere::Nothing", "value": true },
            { "path": mark, "value": { "entity": format!("\u{1}{}", entity.to_bits()) } },
            { "path": add, "value": 2 },
        ]);
        apply(app.world_mut(), &json.to_string()).unwrap();
        assert_eq!(
            app.world().resource::<Log>().0,
            ["add 1 after 0", "add 2 after 1", "applied, 1 marked"]
        );
        let notes: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<Note>>()
            .drain()
            .collect();
        assert_eq!(notes, [Note("hello".into())]);
    }

    #[test]
    fn an_empty_queue_triggers_nothing() {
        let mut app = app();
        apply(app.world_mut(), "[]").unwrap();
        assert!(app.world().resource::<Log>().0.is_empty());
    }
}
