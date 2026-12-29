// Hooks that read the World. A component renders again when something it read
// has changed.

import { useEffect, useMemo, useRef, useSyncExternalStore } from "react";
import { cellsReplaced, subscribe, trackingReader } from "./store";
import type { Cell, Reading, WorldReader } from "./store";
import type { Component, Entity, Resource } from "./values";

/** What `select` makes of the `World`. It runs again when something it read
 *  has changed, or one of `deps` has: list what it uses that isn't in the
 *  `World`. The component only renders if the result is another one, which for
 *  an array means other items. */
export function useWorld<T>(
  select: (world: WorldReader) => T,
  deps: readonly unknown[],
): T {
  const last = useRef<{ value: T } | null>(null);
  // The caller lists what `select` uses.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const selection = useMemo(() => new Selection(select, last), deps);
  const value = useSyncExternalStore(selection.subscribe, selection.snapshot);
  useEffect(() => {
    last.current = { value };
  }, [value]);
  return value;
}

/** The component's value, or `undefined` if `entity` doesn't have it. */
export function useComponent<T>(
  component: Component<T>,
  entity: Entity,
): T | undefined {
  return useWorld((world) => world.get(component, entity), [component, entity]);
}

/** The entities in a relationship, or none if `entity` doesn't have it. */
export function useRelationship(
  relationship: Component<readonly Entity[]>,
  entity: Entity,
): readonly Entity[] {
  return useWorld(
    (world) => world.related(relationship, entity),
    [relationship, entity],
  );
}

export function useHas(component: Component<unknown>, entity: Entity): boolean {
  return useWorld((world) => world.has(component, entity), [component, entity]);
}

/** The one entity with `component`, or `undefined` for none or several. */
export function useSingle(component: Component<unknown>): Entity | undefined {
  return useWorld((world) => world.single(component), [component]);
}

export function useResource<T>(resource: Resource<T>): T | undefined {
  return useWorld((world) => world.resource(resource), [resource]);
}

/** All of the components, or `undefined` if any is missing. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function useQuery<const C extends readonly Component<any>[]>(
  components: C,
  entity: Entity,
): { [K in keyof C]: C[K] extends Component<infer T> ? T : never } | undefined {
  const row = useWorld(
    (world) => {
      const values = components.map((component) =>
        world.get(component, entity),
      );
      return values.includes(undefined) ? undefined : values;
    },
    [entity, ...components],
  );
  return row as ReturnType<typeof useQuery<C>>;
}

/** One `useWorld`, for as long as its dependencies stay the same. */
class Selection<T> implements Reading {
  cells = new Map<Cell, unknown>();
  notify = () => {};
  private result: { value: T } | null = null;

  constructor(
    private readonly select: (world: WorldReader) => T,
    /** What the component shows now. */
    private readonly last: { readonly current: { value: T } | null },
  ) {}

  readonly subscribe = (notify: () => void): (() => void) => {
    this.notify = notify;
    return subscribe(this);
  };

  readonly snapshot = (): T => {
    if (this.result && this.isCurrent()) return this.result.value;
    const cells = new Map<Cell, unknown>();
    const value = this.select(trackingReader(cells));
    const last = this.result ?? this.last.current;
    this.result = last && isSame(last.value, value) ? last : { value };
    this.cells = cells;
    cellsReplaced();
    return this.result.value;
  };

  private isCurrent(): boolean {
    for (const [cell, value] of this.cells)
      if (!Object.is(cell.read(), value)) return false;
    return true;
  }
}

function isSame(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  return (
    Array.isArray(a) &&
    Array.isArray(b) &&
    a.length === b.length &&
    a.every((item, i) => Object.is(item, b[i]))
  );
}
