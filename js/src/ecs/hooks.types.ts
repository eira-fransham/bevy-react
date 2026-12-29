// What the types must accept and refuse. Only `tsc` reads this: a
// `@ts-expect-error` that isn't one fails the type check.

import { TestWorld } from "../testing";
import { useComponent, useQuery, useRelationship, useWorld } from "./hooks";
import { trigger, write } from "./pass";
import { component, event, message, resource } from "./values";
import type { Entity } from "./values";

type Span = { readonly start: number; readonly end: number };
const Span = component<Span>("Span");
const BagName = component<string>("BagName");
const Bags = component<readonly Entity[]>("Bags");
const Equipped = component<true>("Equipped");
const Paused = resource<boolean>("Paused");
const Move = event<{ readonly item: Entity }>("Move");
const Undo = event<true>("Undo");
const SetPaused = event<boolean>("SetPaused");
const Heal = message<number>("Heal");

export function Reads({ entity }: { entity: Entity }) {
  const name: string | undefined = useComponent(BagName, entity);
  const bags: readonly Entity[] = useRelationship(Bags, entity);
  const row = useQuery([Span, BagName], entity);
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
  useComponent(BagName, 5n);
  // @ts-expect-error the component may be missing
  void useComponent(Span, entity).start;
  // @ts-expect-error its values can't be changed
  useWorld((world) => (world.get(Span, entity)!.start = 1), []);
  // @ts-expect-error a resource isn't a component
  useComponent(Paused, entity);
  // @ts-expect-error this component isn't a relationship
  useRelationship(BagName, entity);
  void [name, bags, length];
}

export function sends(item: Entity) {
  trigger(Move, { item });
  trigger(Undo);
  trigger(SetPaused, true);
  write(Heal, 1);

  // @ts-expect-error a component can't be triggered
  trigger(BagName, "Backpack");
  // @ts-expect-error it needs a value
  trigger(Move);
  // @ts-expect-error a boolean isn't a marker
  trigger(SetPaused);
  // @ts-expect-error a message is written
  trigger(Heal, 1);
  // @ts-expect-error an event is triggered
  write(Undo);
}

export function spawns(world: TestWorld) {
  world.spawn([BagName, "Backpack"], [Equipped, true]);
  world.spawn([Span, { start: 0, end: 1 }]);
  // @ts-expect-error the value has the wrong type
  world.spawn([BagName, 5]);
  // @ts-expect-error the value lacks a field
  world.spawn([BagName, "Backpack"], [Span, { start: 0 }]);
  // @ts-expect-error the value has the wrong type
  world.insertResource(Paused, "yes");
}
