// What the types must accept and refuse. Only `tsc` reads this: a
// `@ts-expect-error` that isn't one fails the type check.

import { TestWorld } from "../testing";
import {
  useComponent,
  useMessage,
  useQuery,
  useRelated,
  useRelationshipSources,
  useResource,
  useSingle,
  useWorld,
} from "./hooks";
import { trigger, write } from "./pass";
import { Has, Option, With, Without } from "./query";
import { component, Entity, event, message, resource } from "./values";

type Span = { readonly start: number; readonly end: number };
const Span = component<Span>("Span");
const BagName = component<string>("BagName");
const Bags = component<readonly Entity[]>("Bags");
const BagOf = component<Entity>("BagOf");
const Equipped = component<true>("Equipped");
const Paused = resource<boolean>("Paused");
const Move = event<{ readonly item: Entity }>("Move");
const Undo = event<true>("Undo");
const SetPaused = event<boolean>("SetPaused");
const Heal = message<number>("Heal");

export function Reads({ entity }: { entity: Entity }) {
  const name: string | undefined = useComponent(BagName, entity);
  const bags: readonly Entity[] = useRelationshipSources(Bags, entity);
  const row = useQuery([Span, BagName]).get(entity);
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

  const owner: Entity | undefined = useRelated(BagOf, entity);
  const ownerName: string | undefined = useComponent(BagName, owner);
  const missing: string | undefined = useQuery(BagName).get(null);
  const mixed: readonly (readonly [string, Span | undefined, boolean])[] =
    useQuery([BagName, Option(Span), Has(Equipped)]).all();
  void [ownerName, missing, mixed];

  // @ts-expect-error an optional component may be missing
  void useQuery(Option(Span)).all()[0].start;
  // @ts-expect-error a list of entities isn't one
  useRelated(Bags, entity);
  // @ts-expect-error a plain bigint isn't an entity
  useComponent(BagName, 5n);
  // @ts-expect-error the component may be missing
  void useComponent(Span, entity).start;
  // @ts-expect-error its values can't be changed
  useWorld((world) => (world.get(Span, entity)!.start = 1), []);
  // @ts-expect-error a resource isn't a component
  useComponent(Paused, entity);
  // @ts-expect-error this component has no list of entities
  useRelationshipSources(BagName, entity);
  const names: readonly string[] = useQuery(BagName).all();
  const locked: readonly Entity[] = useQuery(Entity, With(Equipped)).all();
  const both: readonly (readonly [Entity, string])[] = useQuery(
    [Entity, BagName],
    Without(Equipped),
  ).all();
  const only: readonly [string] | undefined = useSingle([BagName]);
  const paused: boolean = useResource(Paused);
  const maybe: boolean | undefined = useWorld(
    (world) => world.getResource(Paused),
    [],
  );
  useMessage(Heal, (amount: number) => void amount);

  // @ts-expect-error there may be none, or several
  void useSingle(Span).start;
  // @ts-expect-error a resource isn't in a query
  useQuery(Paused);
  // @ts-expect-error an event is triggered, not written
  useMessage(Undo, () => {});
  void [name, bags, length, names, locked, both, only, paused, maybe];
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
