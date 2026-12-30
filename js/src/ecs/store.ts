// What JS has read of the World, kept until Bevy reports it changed.

import { addEventListener } from "../bridge";
import { KEY_EVENTS } from "../keys";
import { host, pass } from "./host";
import { QueryShape } from "./query";
import type { Query, QueryData, QueryFilter } from "./query";
import { decode } from "./values";
import type {
  Component,
  Entity,
  MaybeEntity,
  MessageType,
  Resource,
} from "./values";

/** Reads the `World`. What it gives can't change it, and may be kept. A missing
 *  entity has no components. */
export interface WorldReader {
  /** The component's value, or `undefined` if `entity` doesn't have it. */
  get<T>(component: Component<T>, entity: MaybeEntity): T | undefined;
  has(component: Component<unknown>, entity: MaybeEntity): boolean;
  /** The entity that `entity` points to with a `Relationship`, such as the
   *  parent with `ChildOf`. */
  related(
    relationship: Component<Entity>,
    entity: MaybeEntity,
  ): Entity | undefined;
  /** The entities that point to `entity`, from its `RelationshipTarget`, such
   *  as its `Children`. None if it doesn't have it. */
  relationshipSources(
    target: Component<readonly Entity[]>,
    entity: MaybeEntity,
  ): readonly Entity[];
  /** Finds entities by their components: `world.query([Entity, Health],
   *  With(Player)).all()`. */
  query<const D extends QueryData>(
    data: D,
    ...filters: readonly QueryFilter[]
  ): Query<D>;
  /** Throws if there is no such resource. */
  resource<T>(resource: Resource<T>): T;
  getResource<T>(resource: Resource<T>): T | undefined;
}

/** What queries are made of. */
export interface Reads {
  get<T>(component: Component<T>, entity: Entity): T | undefined;
  has(component: Component<unknown>, entity: Entity): boolean;
  /** See `EcsHost.op_ecs_watch`. */
  matching(components: string): readonly Entity[];
}

/** One thing that was read: an entity's component, a resource, or which
 *  entities match. */
export class Cell {
  /** What Bevy knows it by, while it is watched. */
  handle: number | undefined;
  /** Whether `value` is what the `World` has now. */
  fresh = false;
  private text: string | null = null;
  private value: unknown;

  constructor(
    readonly key: string,
    private readonly target: string,
    private readonly path: string,
  ) {}

  /** The same object as last time, if the value is the same. */
  read(): unknown {
    if (this.fresh) return this.value;
    if (this.handle === undefined) {
      this.handle = host.op_ecs_watch(this.target, this.path);
      cells.set(this.key, this);
      watched.set(this.handle, this);
      unswept = true;
    }
    const text = host.op_ecs_read(this.handle);
    if (text !== this.text) {
      this.value = text === null ? undefined : decode(text);
      this.text = text;
    }
    this.fresh = true;
    return this.value;
  }
}

/** Something on screen that was made from cells. */
export interface Reading {
  readonly cells: ReadonlyMap<Cell, unknown>;
  /** One of the cells may have changed. */
  notify(): void;
}

const cells = new Map<string, Cell>();
const watched = new Map<number, Cell>();
const readings = new Set<Reading>();
/** Whether there may be cells that nothing uses. */
let unswept = false;

export function subscribe(reading: Reading): () => void {
  readings.add(reading);
  return () => {
    readings.delete(reading);
    unswept = true;
  };
}

/** A reading uses other cells than before. */
export function cellsReplaced(): void {
  unswept = true;
}

const inboxes = new Map<string, Inbox>();
const inboxesByHandle = new Map<number, Inbox>();

/** Those who want a type of message. */
class Inbox {
  readonly handlers = new Set<(message: unknown) => void>();
  readonly handle: number;

  constructor(readonly path: string) {
    this.handle = host.op_ecs_watch("messages", path);
    inboxes.set(path, this);
    inboxesByHandle.set(this.handle, this);
  }

  deliver(): void {
    // Another handler may have ended the last one.
    if (this.handlers.size === 0) return;
    const messages = decode(host.op_ecs_read(this.handle)!) as unknown[];
    for (const message of messages)
      for (const handler of [...this.handlers])
        try {
          handler(message);
        } catch (e) {
          console.error(`[js] error in a handler of ${this.path}:`, e);
        }
  }

  close(): void {
    host.op_ecs_unwatch(this.handle);
    inboxes.delete(this.path);
    inboxesByHandle.delete(this.handle);
  }
}

/** Calls `handler` with each message that is written from now on. Returns what
 *  stops it. */
export function listen<T>(
  message: MessageType<T>,
  handler: (message: T) => void,
): () => void {
  if (!pass.running)
    throw new Error("messages can only be followed from a React pass");
  const key = KEY_EVENTS.get(message.path);
  if (key) return addEventListener(key, (value) => handler(value as T));
  const inbox = inboxes.get(message.path) ?? new Inbox(message.path);
  // A function of its own, so that a handler may be used twice.
  const own = (value: unknown) => handler(value as T);
  inbox.handlers.add(own);
  return () => {
    if (inbox.handlers.delete(own) && inbox.handlers.size === 0) inbox.close();
  };
}

/** Bevy reports that these have changed, or have messages. */
export function invalidate(handles: readonly number[]): void {
  if (handles.length === 0) return;
  const changed = new Set<Cell>();
  const delivered: Inbox[] = [];
  for (const handle of handles) {
    const inbox = inboxesByHandle.get(handle);
    if (inbox) delivered.push(inbox);
    const cell = watched.get(handle);
    if (!cell) continue;
    cell.fresh = false;
    changed.add(cell);
  }
  for (const reading of [...readings]) {
    for (const cell of reading.cells.keys()) {
      if (!changed.has(cell)) continue;
      reading.notify();
      break;
    }
  }
  // Last, as a handler may read the world.
  delivered.forEach((inbox) => inbox.deliver());
}

/** Stops watching what nothing on screen was made from. */
export function sweep(): void {
  if (!unswept) return;
  unswept = false;
  const used = new Set<Cell>();
  for (const reading of readings)
    for (const cell of reading.cells.keys()) used.add(cell);
  for (const cell of cells.values()) {
    if (used.has(cell)) continue;
    host.op_ecs_unwatch(cell.handle!);
    watched.delete(cell.handle!);
    cells.delete(cell.key);
    cell.handle = undefined;
    cell.fresh = false;
  }
}

const NONE: readonly Entity[] = Object.freeze([]);

/** Whether a `useWorld` is choosing what to read. */
let selecting = false;

/** Runs `select`, which may only read through the reader that it was given. */
export function whileSelecting<T>(select: () => T): T {
  const outer = selecting;
  selecting = true;
  try {
    return select();
  } finally {
    selecting = outer;
  }
}

class Reader implements WorldReader, Reads {
  /** `note` gets each cell that is read, with its value. */
  constructor(private readonly note?: (cell: Cell, value: unknown) => void) {}

  /** Throws where reading would go wrong. */
  private check(): void {
    if (!pass.running)
      throw new Error(
        "the World can only be read during a React pass: after a wait, use runInPass",
      );
    if (selecting && !this.note)
      throw new Error(
        "a useWorld function must read the World that it is given: nothing follows what is read through the global `world`",
      );
  }

  private read(target: string, path: string): unknown {
    this.check();
    const key = `${target} ${path}`;
    const cell = cells.get(key) ?? new Cell(key, target, path);
    const value = cell.read();
    this.note?.(cell, value);
    return value;
  }

  get<T>(component: Component<T>, entity: MaybeEntity): T | undefined {
    this.check();
    if (entity == null) return undefined;
    return this.read(`${entity}`, component.path) as T | undefined;
  }

  has(component: Component<unknown>, entity: MaybeEntity): boolean {
    return this.get(component, entity) !== undefined;
  }

  related(
    relationship: Component<Entity>,
    entity: MaybeEntity,
  ): Entity | undefined {
    return this.get(relationship, entity);
  }

  relationshipSources(
    target: Component<readonly Entity[]>,
    entity: MaybeEntity,
  ): readonly Entity[] {
    return this.get(target, entity) ?? NONE;
  }

  matching(components: string): readonly Entity[] {
    return this.read("matching", components) as readonly Entity[];
  }

  query<const D extends QueryData>(
    data: D,
    ...filters: readonly QueryFilter[]
  ): Query<D> {
    const shape = new QueryShape(data, filters);
    return {
      all: () => shape.all(this),
      get: (entity) => shape.get(this, entity),
      single: () => shape.single(this),
    } as Query<D>;
  }

  resource<T>(resource: Resource<T>): T {
    const value = this.getResource(resource);
    if (value === undefined)
      throw new Error(
        `the World has no resource ${resource.path}: use getResource if it comes and goes`,
      );
    return value;
  }

  getResource<T>(resource: Resource<T>): T | undefined {
    return this.read("resource", resource.path) as T | undefined;
  }
}

/** Reads the `World` in a handler or an effect. It follows nothing: to draw
 *  something from the `World`, use the hooks. Throws outside a React pass, such
 *  as after an `await`: go through `runInPass` there. */
export const world: WorldReader = new Reader();

/** A reader that puts what it reads into `cells`. */
export function trackingReader(cells: Map<Cell, unknown>): WorldReader & Reads {
  return new Reader((cell, value) => cells.set(cell, value));
}
