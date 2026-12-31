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

| In Rust                         | In TypeScript                                       |
| ------------------------------- | --------------------------------------------------- |
| `register_react_component::<T>` | `useComponent`, `useRelated`, `useQuery` and more   |
| `register_react_resource::<T>`  | `useResource`                                       |
| `register_react_event::<T>`     | `trigger`, for an `Event` or an `EntityEvent`       |
| `register_react_message::<T>`   | `useMessage` and `write`, for a `Message`           |
| `register_react_type::<T>`      | `T` crosses as another type, and may refuse a value |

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
| `HashMap<K, V>` and the like    | `ReadonlyMap<K, V>`                                 |
| `HashSet<T>` and the like       | `ReadonlySet<T>`                                    |
| a generic type                  | its fields, where it is used: it has no name        |

JavaScript finds an object in a `Map` or a `Set` only if it is the very same
object, so a map whose keys would be objects or arrays is an array of `[key,
value]` instead, and such a set is an array. That goes for the buttons in Bevy's
`Gamepad`, since `GamepadButton` is an enum with data. The order of a hash map or
a hash set means nothing.

The vectors, `Quat`, `Color`, the `UiSize` resource (the size of the UI, in
logical pixels) and the keyboard's messages, `KeyDown` and `KeyUp`, come
with `bevy-react`: import them from there.

## Hooks

- `useComponent(C, entity)` is the component, or `undefined`.
- `useHas(C, entity)` is whether the entity has it.
- `useRelated(ChildOf, entity)` is the entity that a `Relationship` points to: the
  parent here, or `undefined`.
- `useRelationshipSources(Children, entity)` is the other way round: the entities
  that point to this one, from its `RelationshipTarget`, or an empty list. For
  both, the component must have no other fields; `useComponent` reads one that
  has.
- `useQuery(data, ...filters)` finds entities. `data` is a component or
  `Entity`, or an array of them, and the filters are `With(C)` and
  `Without(C)`. In the data, `Option(C)` is the component or `undefined`, and
  `Has(C)` is whether the entity has it: neither decides what matches. `.all()` is every match, in an order that means nothing but stays the same;
  `.get(entity)` is what one entity has, or `undefined`; `.single()` is the
  only match, or `undefined`.
- `useSingle(data, ...filters)` is `useQuery(data, ...filters).single()`.
- `useResource(R)` is the resource. It throws if there is none.
- `useMessage(M, (message) => …)` calls the handler with each message. For `KeyDown`
  and `KeyUp` that is each key from the keyboard that no element has stopped, and
  not those that JS writes.
- `useWorld((world) => …, deps)` runs any reads together, and renders only if
  their result has changed. Pass the values from JS that it uses in `deps`.

A missing entity has no components: all of these take `null` or `undefined` for
an entity, and find nothing. So hooks can follow one another without a check:

```tsx
const owner = useRelated(OwnedBy, item);
const name = useComponent(PlayerName, owner); // undefined if nobody owns it
```

In a handler, `world` reads the values as they are now: `world.get(C, entity)`,
`world.has`, `world.related`, `world.relationshipSources`, `world.query(…)`, `world.resource(R)`, and
`world.getResource(R)` for one that may be missing. So does a query from
`useQuery`. In `useWorld`, read through the `world` that the function is given:
the global one throws there, since nothing would follow what it reads.

For one component of an entity you have, use `useComponent`; for several, or to
find entities, `useQuery`; for something worked out from them, `useWorld`, which
renders only when the outcome changes.

An `Entity` is opaque: compare it, pass it on, and use it as a `key`.

## Where an element is

A `ref` on any element says where it was last laid out, as in the DOM:

```tsx
const track = useRef<BevyElement>(null);

<node
  ref={track}
  onPointerDown={(e) => {
    const { left, width } = track.current!.getBoundingClientRect();
    trigger(SetVolume, { volume: (e.clientX - left) / width });
  }}
/>;
```

- `getBoundingClientRect()` gives `x`, `y`, `width`, `height`, `top`, `right`,
  `bottom` and `left` in logical pixels of the window, as a pointer event's
  `clientX` and `clientY` are. Scrolling and 2D transforms are included: for an
  element that is turned, it is the box around it.
- It is all zeros before the element's first layout, which comes after the
  effects of its first render, and once the element is gone.
- It reads the `World`, so it throws outside a [pass](#when-react-runs).
- It is for handlers and effects. Nothing watches it, so a new layout doesn't
  render anything again: what should follow a layout is better laid out by it,
  as with [anchors](../layout/positioning.md).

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
left goes on in the next frame.

Outside a pass, as in a `setTimeout` or after an `await`, reading throws, and
`trigger` waits for the next pass. `runInPass` runs a function in that pass, where
it may read:

```tsx
import { runInPass, trigger, world } from "bevy-react";

setTimeout(() => {
  runInPass(() => {
    if (world.get(Health, entity) === 0) trigger(Respawn, { entity });
  });
}, 3000);
```

Called during a pass, it runs later in the same one, once the events triggered so
far have been applied.

Order a system that should be seen in the same frame `.before(ReactSyncSet)`.
`ReactSyncStats` has how long the last frame waited.

## Testing components

`bevy-react/testing` has a `TestWorld`, which stands in for Bevy, so that a
component can be tested in Node. Nothing is laid out there: `setRect(id, rect)`
says where the element with a ref's `id` is.
