// Hooks that read the World. A component renders again when something it read
// has changed.

import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
} from "react";
import { QueryShape } from "./query";
import type { Query, QueryData, QueryFilter, QueryRow } from "./query";
import {
  cellsReplaced,
  listen,
  subscribe,
  trackingReader,
  whileSelecting,
} from "./store";
import type { Cell, Reading, Reads, WorldReader } from "./store";
import type {
  Component,
  Entity,
  MaybeEntity,
  MessageType,
  Resource,
} from "./values";

/** What `select` makes of the `World`. It runs again when something it read
 *  has changed, or one of `deps` has: list what it uses that isn't in the
 *  `World`. The component only renders if the result is another one, which for
 *  an array means other items, also in the arrays inside it. */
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

/** The component's value, or `undefined` if `entity` doesn't have it, or is
 *  missing itself. */
export function useComponent<T>(
  component: Component<T>,
  entity: MaybeEntity,
): T | undefined {
  return useWorld((world) => world.get(component, entity), [component, entity]);
}

/** The entity that `entity` points to with a `Relationship`: the parent, for
 *  `useRelated(ChildOf, child)`. */
export function useRelated(
  relationship: Component<Entity>,
  entity: MaybeEntity,
): Entity | undefined {
  return useWorld(
    (world) => world.related(relationship, entity),
    [relationship, entity],
  );
}

/** The entities that point to `entity`, from its `RelationshipTarget`: the
 *  children, for `useRelationshipSources(Children, parent)`. */
export function useRelationshipSources(
  target: Component<readonly Entity[]>,
  entity: MaybeEntity,
): readonly Entity[] {
  return useWorld(
    (world) => world.relationshipSources(target, entity),
    [target, entity],
  );
}

export function useHas(
  component: Component<unknown>,
  entity: MaybeEntity,
): boolean {
  return useWorld((world) => world.has(component, entity), [component, entity]);
}

/** The resource's value. Throws if there is none: for a resource that comes and
 *  goes, use `useWorld((world) => world.getResource(resource), [])`. */
export function useResource<T>(resource: Resource<T>): T {
  return useWorld((world) => world.resource(resource), [resource]);
}

/** Finds entities by their components. The component renders again when
 *  something it read through the query has changed:
 *
 *  - `useQuery(Health).get(entity)`: the entity's `Health`,
 *  - `useQuery([Entity, Health]).all()`: every entity that has it, with its
 *    value,
 *  - `useQuery(Entity, With(Health)).all()`: only which entities have it,
 *  - `useQuery([Health, Option(Shield), Has(Poisoned)]).all()`: every entity
 *    with `Health`, whether or not it has the others.
 *
 *  The query is the same object until then, so it can be a dependency. */
export function useQuery<const D extends QueryData>(
  data: D,
  ...filters: readonly QueryFilter[]
): Query<D> {
  const shape = new QueryShape(data, filters);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const live = useMemo(() => new LiveQuery(shape), [shape.key]);
  return useSyncExternalStore(live.subscribe, live.snapshot) as Query<D>;
}

/** What the one matching entity has, or `undefined` for none or several. */
export function useSingle<const D extends QueryData>(
  data: D,
  ...filters: readonly QueryFilter[]
): QueryRow<D> | undefined {
  return useQuery(data, ...filters).single();
}

/** Calls `handler` once with each `message` that is written while the component
 *  is mounted. It is a handler like any other: it may read the `World`, and
 *  `trigger`. */
export function useMessage<T>(
  message: MessageType<T>,
  handler: (message: T) => void,
): void {
  const latest = useRef(handler);
  useLayoutEffect(() => {
    latest.current = handler;
  });
  useEffect(() => listen(message, (value) => latest.current(value)), [message]);
}

/** One `useQuery`, for as long as it asks the same. */
class LiveQuery implements Reading {
  notify = () => {};
  private current = new Answers(this, new Map());

  constructor(readonly shape: QueryShape) {}

  get cells(): ReadonlyMap<Cell, unknown> {
    return this.current.cells;
  }

  readonly subscribe = (notify: () => void): (() => void) => {
    this.notify = notify;
    return subscribe(this);
  };

  readonly snapshot = (): Answers => {
    if (!this.current.stillHold()) {
      this.current = this.current.next();
      cellsReplaced();
    }
    return this.current;
  };
}

/** What a component sees of its query: the same answer to the same question,
 *  until one of them changes. */
class Answers implements Query<QueryData> {
  readonly cells = new Map<Cell, unknown>();
  private readonly given = new Map<string, Answer>();

  constructor(
    private readonly live: LiveQuery,
    /** What was given before, to give again if it is the same. */
    private readonly before: ReadonlyMap<string, Answer>,
  ) {}

  all() {
    return this.answer("all", (reads) => this.live.shape.all(reads)) as never;
  }

  get(entity: MaybeEntity) {
    return this.answer(`${entity}`, (reads) =>
      this.live.shape.get(reads, entity),
    ) as never;
  }

  single() {
    return this.answer("single", (reads) =>
      this.live.shape.single(reads),
    ) as never;
  }

  /** Whether every answer is still right. */
  stillHold(): boolean {
    if (areCurrent(this.cells)) return true;
    // Something was written, but maybe nothing that shows.
    const cells = new Map<Cell, unknown>();
    const reads = trackingReader(cells);
    for (const { ask, value } of this.given.values())
      if (!isSame(value, ask(reads))) return false;
    this.cells.clear();
    for (const [cell, value] of cells) this.cells.set(cell, value);
    cellsReplaced();
    return true;
  }

  next(): Answers {
    return new Answers(this.live, this.given);
  }

  private answer(question: string, ask: (reads: Reads) => unknown): unknown {
    // Changed since it was drawn: tell a handler what is true now, but leave
    // what was drawn to `stillHold`.
    if (!areCurrent(this.cells)) return ask(trackingReader(new Map()));
    const given = this.given.get(question);
    if (given) return given.value;
    const value = ask(trackingReader(this.cells));
    const last = this.before.get(question);
    const answer = {
      ask,
      value: last && isSame(last.value, value) ? last.value : value,
    };
    this.given.set(question, answer);
    return answer.value;
  }
}

interface Answer {
  readonly ask: (reads: Reads) => unknown;
  readonly value: unknown;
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
    if (this.result && areCurrent(this.cells)) return this.result.value;
    const cells = new Map<Cell, unknown>();
    const value = whileSelecting(() => this.select(trackingReader(cells)));
    const last = this.result ?? this.last.current;
    this.result = last && isSame(last.value, value) ? last : { value };
    this.cells = cells;
    cellsReplaced();
    return this.result.value;
  };
}

function areCurrent(cells: ReadonlyMap<Cell, unknown>): boolean {
  for (const [cell, value] of cells)
    if (!Object.is(cell.read(), value)) return false;
  return true;
}

/** Whether they are one value, or arrays of the same ones. */
function isSame(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  return (
    Array.isArray(a) &&
    Array.isArray(b) &&
    a.length === b.length &&
    a.every((item, i) => isSame(item, b[i]))
  );
}
