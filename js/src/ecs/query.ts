// Queries, as Bevy has them: which entities have some components, and what is
// in those.

import type { Reads } from "./store";
import type { Component, Entity, EntityType } from "./values";

/** What a query gives of an entity: a component's value, or the entity. */
export type Item = Component<unknown> | EntityType;

/** One item, or several in an array. */
export type QueryData = Item | readonly Item[];

type ItemValue<I> = I extends EntityType
  ? Entity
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
  /** What `entity` has, or `undefined` if it doesn't match. */
  get(entity: Entity): QueryRow<D> | undefined;
  /** The one entity that matches, or `undefined` for none or several. */
  single(): QueryRow<D> | undefined;
}

/** What `useQuery` and `world.query` were given. */
export class QueryShape {
  /** The same for the same query. */
  readonly key: string;
  private readonly items: readonly Item[];
  private readonly matching: string;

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
    this.matching = JSON.stringify([paths(required), paths(lacking)]);
    const shown = this.items.map((item) =>
      item.kind === "component" ? item.path : null,
    );
    this.key = JSON.stringify([isList(data), shown, this.matching]);
  }

  all(reads: Reads): readonly unknown[] {
    return this.entities(reads).map((entity) => this.row(reads, entity));
  }

  get(reads: Reads, entity: Entity): unknown {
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
    const values = this.items.map((item) =>
      item.kind === "component" ? reads.get(item, entity) : entity,
    );
    if (values.includes(undefined)) return undefined;
    return isList(this.data) ? values : values[0];
  }
}

function isList(data: QueryData): data is readonly Item[] {
  return Array.isArray(data);
}

function paths(components: readonly Component<unknown>[]): string[] {
  return components.map((component) => component.path);
}
