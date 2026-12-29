// Queries, as Bevy has them: which entities have some components, and what is
// in those.

import type { Reads } from "./store";
import type { Component, Entity, EntityType, MaybeEntity } from "./values";

/** A component that an entity in a query may lack. */
export interface OptionItem<T> {
  readonly kind: "option";
  readonly component: Component<T>;
}

/** Whether an entity in a query has a component. */
export interface HasItem {
  readonly kind: "has";
  readonly component: Component<unknown>;
}

/** What a query gives of an entity. */
export type Item =
  | Component<unknown>
  | EntityType
  | OptionItem<unknown>
  | HasItem;

/** One item, or several in an array. */
export type QueryData = Item | readonly Item[];

type ItemValue<I> = I extends EntityType
  ? Entity
  : I extends HasItem
    ? boolean
    : I extends OptionItem<infer T>
      ? T | undefined
      : I extends Component<infer T>
        ? T
        : never;

/** What a query of `D` gives for each entity. */
export type QueryRow<D> = D extends readonly unknown[]
  ? { readonly [K in keyof D]: ItemValue<D[K]> }
  : ItemValue<D>;

/** Which entities a query is about, besides those that have its data. */
export interface QueryFilter {
  readonly with?: Component<unknown>;
  readonly without?: Component<unknown>;
}

/** In a query's data: the component's value, or `undefined` for an entity
 *  without it, which the query finds all the same. */
export function Option<T>(component: Component<T>): OptionItem<T> {
  return { kind: "option", component };
}

/** In a query's data: whether the entity has `component`. */
export function Has(component: Component<unknown>): HasItem {
  return { kind: "has", component };
}

/** Only the entities that have `component`, whatever its value. */
export function With(component: Component<unknown>): QueryFilter {
  return { with: component };
}

/** Only the entities that lack `component`. */
export function Without(component: Component<unknown>): QueryFilter {
  return { without: component };
}

export interface Query<D> {
  /** Every entity that matches, in no particular order, though it stays the
   *  same. */
  all(): readonly QueryRow<D>[];
  /** What `entity` has, or `undefined` if it doesn't match, or is missing. */
  get(entity: MaybeEntity): QueryRow<D> | undefined;
  /** The one entity that matches, or `undefined` for none or several. */
  single(): QueryRow<D> | undefined;
}

/** What `useQuery` and `world.query` were given. */
export class QueryShape {
  /** The same for the same query. */
  readonly key: string;
  private readonly items: readonly Item[];
  private readonly matching: string;
  /** Whether an entity needs no component to match. */
  private readonly takesAny: boolean;

  constructor(
    private readonly data: QueryData,
    private readonly filters: readonly QueryFilter[],
  ) {
    this.items = isList(data) ? data : [data];
    const required = [
      ...this.items.filter((item) => item.kind === "component"),
      ...filters.flatMap((filter) => filter.with ?? []),
    ];
    const lacking = filters.flatMap((filter) => filter.without ?? []);
    this.takesAny = required.length === 0;
    this.matching = JSON.stringify([paths(required), paths(lacking)]);
    const shown = this.items.map((item) => {
      if (item.kind === "entity") return null;
      if (item.kind === "component") return item.path;
      return [item.kind, item.component.path];
    });
    this.key = JSON.stringify([isList(data), shown, this.matching]);
  }

  all(reads: Reads): readonly unknown[] {
    return this.entities(reads).map((entity) => this.row(reads, entity));
  }

  get(reads: Reads, entity: MaybeEntity): unknown {
    if (entity == null) return undefined;
    // No component that is read would tell whether it exists.
    if (this.takesAny && !this.entities(reads).includes(entity))
      return undefined;
    for (const filter of this.filters) {
      if (filter.with && !reads.has(filter.with, entity)) return undefined;
      if (filter.without && reads.has(filter.without, entity)) return undefined;
    }
    return this.row(reads, entity);
  }

  single(reads: Reads): unknown {
    const entities = this.entities(reads);
    return entities.length === 1 ? this.row(reads, entities[0]) : undefined;
  }

  private entities(reads: Reads): readonly Entity[] {
    return reads.matching(this.matching);
  }

  private row(reads: Reads, entity: Entity): unknown {
    const values: unknown[] = [];
    for (const item of this.items) {
      if (item.kind === "component") {
        const value = reads.get(item, entity);
        if (value === undefined) return undefined;
        values.push(value);
      } else if (item.kind === "option")
        values.push(reads.get(item.component, entity));
      else if (item.kind === "has")
        values.push(reads.has(item.component, entity));
      else values.push(entity);
    }
    return isList(this.data) ? values : values[0];
  }
}

function isList(data: QueryData): data is readonly Item[] {
  return Array.isArray(data);
}

function paths(components: readonly Component<unknown>[]): string[] {
  return components.map((component) => component.path);
}
