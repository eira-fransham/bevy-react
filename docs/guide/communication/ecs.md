---
description: Read components and resources straight from Bevy's World with hooks, and trigger Bevy events from React.
demo: Live components
---

# Reading the ECS

React components read the state of your app where it lives: in the `World`.
Register the types that TypeScript may use, and hooks return their current
values and re-render when those change. This is the way to get state into
React; the [events](bevy-to-react.md) and [messages](react-to-bevy.md) that
have their own names and payloads are for the rest.

## Usage

```rust
use bevy::prelude::*;
use bevy_react::prelude::*;

#[derive(Component, Reflect)]
struct Health(u32);

#[derive(EntityEvent, Reflect)]
struct Heal {
    entity: Entity,
    amount: u32,
}

app.register_react_component::<Health>()
    .register_react_event::<Heal>()
    .add_observer(|heal: On<Heal>, mut health: Query<&mut Health>| {
        if let Ok(mut health) = health.get_mut(heal.entity) {
            health.0 += heal.amount;
        }
    });
```

```tsx
import { trigger, useComponent, type Entity } from "bevy-react";
import { Heal, Health } from "./bevy"; // generated

function HealthBar({ entity }: { entity: Entity }) {
  const health = useComponent(Health, entity);
  return (
    <button onClick={() => trigger(Heal, { entity, amount: 10 })}>
      <text>{`Health: ${health ?? "none"}`}</text>
    </button>
  );
}
```

To find the entities, use a query, as a system would:

```tsx
import { Entity, useQuery } from "bevy-react";

function HealthBars() {
  const query = useQuery([Entity, Health]);
  return query
    .all()
    .map(([entity, health]) => <text key={entity}>{`Health: ${health}`}</text>);
}
```

## Registering types

| In Rust                         | In TypeScript                                          |
| ------------------------------- | ------------------------------------------------------ |
| `register_react_component::<T>` | `useComponent`, `useRelationship`, `useQuery` and more |
| `register_react_resource::<T>`  | `useResource`                                          |
| `register_react_event::<T>`     | `trigger`, for an `Event` or an `EntityEvent`          |
| `register_react_message::<T>`   | `useMessage` and `write`, for a `Message`              |
| `register_react_type::<T>`      | `T` crosses as another type, and may refuse a value    |

The types need `#[derive(Reflect)]` and nothing else. Exporting the bindings
writes each one's TypeScript type, with its doc comments, into `bevy.ts`.
That includes Bevy's own types: a component with a `Transform` in it exports
`Transform` too.

| In Rust                         | In TypeScript                                       |
| ------------------------------- | --------------------------------------------------- |
| `Vec3`, `Quat` and the like     | an array: `const [x, y, z] = transform.translation` |
| `Color`                         | a CSS color, which a style takes as it is           |
| `Entity`                        | `Entity`, which is opaque                           |
| `u64` and `i64`                 | `bigint`                                            |
| `Option<T>`                     | `T \| null`                                         |
| a struct with one unnamed field | that field: `Health(u32)` is a `number`             |
| an enum without data            | its variants' names: `"idle" \| "running"`          |
| an enum with data               | `{ kind, … }`, with the variant's fields            |

The vectors, `Quat`, `Color`, the `UiSize` resource (the size of the UI, in
logical pixels) and the keyboard's messages, `KeyDown` and `KeyUp`, come
with `bevy-react`: import them from there.

## Hooks

- `useComponent(C, entity)` is the component, or `undefined`.
- `useHas(C, entity)` is whether the entity has it.
- `useRelationship(Children, entity)` is a relationship's entities, or an empty
  list.
- `useQuery(data, ...filters)` finds entities. `data` is a component or
  `Entity`, or an array of them, and the filters are `With(C)` and
  `Without(C)`. `.all()` is every match, in an order that means nothing but stays the same;
  `.get(entity)` is what one entity has, or `undefined`; `.single()` is the
  only match, or `undefined`.
- `useSingle(data, ...filters)` is `useQuery(data, ...filters).single()`.
- `useResource(R)` is the resource. It throws if there is none.
- `useMessage(M, (message) => …)` calls the handler with each message.
- `useWorld((world) => …, deps)` runs any reads together, and renders only if
  their result has changed. Pass the values from JS that it uses in `deps`.

In a handler, `world` reads the values as they are now: `world.get(C, entity)`,
`world.has`, `world.related`, `world.query(…)`, `world.resource(R)`, and
`world.getResource(R)` for one that may be missing. So does a query from
`useQuery`.

For one component of an entity you have, use `useComponent`; for several, or to
find entities, `useQuery`; for something worked out from them, `useWorld`, which
renders only when the outcome changes.

An `Entity` is opaque: compare it, pass it on, and use it as a `key`.

## When React runs

Once a frame, Bevy waits while React works in _passes_. A pass is one
message's handler, then the events that it triggered, applied together and in
order, and then the render. So:

- nothing changes while a handler or a render runs;
- a handler that triggers an event sees the change in the render that follows,
  not in its own next line;
- the answer to a click shows in the same frame;
- a slow render delays the frame.

A frame starts no new pass after `ReactUiPlugin::frame_wait` (8 ms unless you
set it), except that each frame has room for one change and one message. What is
left goes on in the next frame. Outside a pass, as in a `setTimeout`, reading
throws, and `trigger` waits for the next pass.

Order a system that should be seen in the same frame `.before(ReactSyncSet)`.
`ReactSyncStats` has how long the last frame waited.

## Testing components

`bevy-react/testing` has a `TestWorld`, which stands in for Bevy, so that a
component can be tested in Node.
