// What JS has read of the World, kept until Bevy reports it changed.

import { host, pass } from "./host";
import { decode } from "./values";
import type { Component, Entity, Resource } from "./values";

/** Reads the `World`. What it gives can't change it, and may be kept. */
export interface WorldReader {
  /** The component's value, or `undefined` if `entity` doesn't have it. */
  get<T>(component: Component<T>, entity: Entity): T | undefined;
  has(component: Component<unknown>, entity: Entity): boolean;
  /** The entities in a relationship, or none if `entity` doesn't have it. */
  related(
    relationship: Component<readonly Entity[]>,
    entity: Entity,
  ): readonly Entity[];
  /** The one entity with `component`, or `undefined` for none or several. */
  single(component: Component<unknown>): Entity | undefined;
  resource<T>(resource: Resource<T>): T | undefined;
}

/** One thing that was read: an entity's component, a resource, or which
 *  entity is the only one with a component. */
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

/** Bevy reports that these have changed. */
export function invalidate(handles: readonly number[]): void {
  if (handles.length === 0) return;
  const changed = new Set<Cell>();
  for (const handle of handles) {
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

class Reader implements WorldReader {
  /** `note` gets each cell that is read, with its value. */
  constructor(private readonly note?: (cell: Cell, value: unknown) => void) {}

  private read(target: string, path: string): unknown {
    if (!pass.running)
      throw new Error("the World can only be read during a React pass");
    const key = `${target} ${path}`;
    const cell = cells.get(key) ?? new Cell(key, target, path);
    const value = cell.read();
    this.note?.(cell, value);
    return value;
  }

  get<T>(component: Component<T>, entity: Entity): T | undefined {
    return this.read(`${entity}`, component.path) as T | undefined;
  }

  has(component: Component<unknown>, entity: Entity): boolean {
    return this.get(component, entity) !== undefined;
  }

  related(
    relationship: Component<readonly Entity[]>,
    entity: Entity,
  ): readonly Entity[] {
    return this.get(relationship, entity) ?? NONE;
  }

  single(component: Component<unknown>): Entity | undefined {
    return this.read("single", component.path) as Entity | undefined;
  }

  resource<T>(resource: Resource<T>): T | undefined {
    return this.read("resource", resource.path) as T | undefined;
  }
}

/** Reads the `World` in a handler or an effect. It follows nothing: to draw
 *  something from the `World`, use the hooks. Throws outside a React pass, such
 *  as after an `await`. */
export const world: WorldReader = new Reader();

/** A reader that puts what it reads into `cells`. */
export function trackingReader(cells: Map<Cell, unknown>): WorldReader {
  return new Reader((cell, value) => cells.set(cell, value));
}
