// What the types must accept and refuse. Only `tsc` reads this: a
// `@ts-expect-error` that isn't one fails the type check.

import { TestWorld } from "../testing";
import { useComponent, useQuery, useRelationship, useWorld } from "./hooks";
import { trigger, write } from "./pass";
import { component, event, message, resource } from "./values";
import type { Entity } from "./values";

type Span = { readonly start: number; readonly end: number };
const Span = component<Span>("Span");
const TrackName = component<string>("TrackName");
const Tracks = component<readonly Entity[]>("Tracks");
const Warped = component<true>("Warped");
const Playing = resource<boolean>("Playing");
const Move = event<{ readonly clip: Entity }>("Move");
const Undo = event<true>("Undo");
const SetPlaying = event<boolean>("SetPlaying");
const Seek = message<number>("Seek");

export function Reads({ entity }: { entity: Entity }) {
  const name: string | undefined = useComponent(TrackName, entity);
  const tracks: readonly Entity[] = useRelationship(Tracks, entity);
  const row = useQuery([Span, TrackName], entity);
  if (row) {
    const [span, title] = row;
    const all: [number, string] = [span.start, title];
    void all;
  }
  const length: number = useWorld(
    (world) => {
      const span = world.get(Span, entity);
      return span ? span.end - span.start : 0;
    },
    [entity],
  );

  // @ts-expect-error a plain bigint isn't an entity
  useComponent(TrackName, 5n);
  // @ts-expect-error the component may be missing
  void useComponent(Span, entity).start;
  // @ts-expect-error its values can't be changed
  useWorld((world) => (world.get(Span, entity)!.start = 1), []);
  // @ts-expect-error a resource isn't a component
  useComponent(Playing, entity);
  // @ts-expect-error this component isn't a relationship
  useRelationship(TrackName, entity);
  void [name, tracks, length];
}

export function sends(clip: Entity) {
  trigger(Move, { clip });
  trigger(Undo);
  trigger(SetPlaying, true);
  write(Seek, 1);

  // @ts-expect-error a component can't be triggered
  trigger(TrackName, "Bass");
  // @ts-expect-error it needs a value
  trigger(Move);
  // @ts-expect-error a boolean isn't a marker
  trigger(SetPlaying);
  // @ts-expect-error a message is written
  trigger(Seek, 1);
  // @ts-expect-error an event is triggered
  write(Undo);
}

export function spawns(world: TestWorld) {
  world.spawn([TrackName, "Bass"], [Warped, true]);
  world.spawn([Span, { start: 0, end: 1 }]);
  // @ts-expect-error the value has the wrong type
  world.spawn([TrackName, 5]);
  // @ts-expect-error the value lacks a field
  world.spawn([TrackName, "Bass"], [Span, { start: 0 }]);
  // @ts-expect-error the value has the wrong type
  world.insertResource(Playing, "yes");
}
