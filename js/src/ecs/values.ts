// How values cross to and from the ECS: JSON, with what JSON can't carry
// written as strings behind a mark. Mirrors `crates/core/src/ecs/value.rs`.

declare const entityBrand: unique symbol;

/** A Bevy entity. The same entity is always `===`, and works as a React key. */
export type Entity = bigint & { readonly [entityBrand]: true };

/** An entity, if there is one: what reads an entity takes this, and finds
 *  nothing on a missing one. */
export type MaybeEntity = Entity | null | undefined;

/** Stands for the entity itself in a query. */
export interface EntityType {
  readonly kind: "entity";
}

export const Entity: EntityType = { kind: "entity" };

/** A component that Bevy registered for TypeScript. */
export interface Component<T> {
  readonly kind: "component";
  readonly path: string;
  /** Only there for type inference. */
  readonly _type?: T;
}

/** A resource that Bevy registered for TypeScript. */
export interface Resource<T> {
  readonly kind: "resource";
  readonly path: string;
  readonly _type?: T;
}

/** An `Event` or `EntityEvent` that Bevy registered for TypeScript. */
export interface EventType<T> {
  readonly kind: "event";
  readonly path: string;
  readonly _type?: T;
}

/** A `Message` that Bevy registered for TypeScript. */
export interface MessageType<T> {
  readonly kind: "message";
  readonly path: string;
  readonly _type?: T;
}

// The generated `bevy.ts` calls these with each type's path in Rust.

export function component<T>(path: string): Component<T> {
  return { kind: "component", path };
}

export function resource<T>(path: string): Resource<T> {
  return { kind: "resource", path };
}

export function event<T>(path: string): EventType<T> {
  return { kind: "event", path };
}

export function message<T>(path: string): MessageType<T> {
  return { kind: "message", path };
}

const MARK = "\u0001";
/** The only key of an object that stands for a `Map` or a `Set`. */
const MAP = `${MARK}map`;
const SET = `${MARK}set`;

/** `value` as JSON text. */
export function encode(value: unknown): string {
  const text = JSON.stringify(value, (_key, v: unknown) => {
    if (typeof v === "bigint") return MARK + v;
    if (typeof v === "number" && !Number.isFinite(v)) return MARK + v;
    if (typeof v === "string" && v.startsWith(MARK)) return MARK + v;
    if (v instanceof Map) return { [MAP]: [...v] };
    if (v instanceof Set) return { [SET]: [...v] };
    return v;
  }) as string | undefined;
  if (text === undefined)
    throw new TypeError(`${typeof value} can't be sent to Bevy`);
  return text;
}

/** The value of `encode`d or Rust-made JSON text. */
export function decode(text: string): unknown {
  // Most values have no mark, which JSON always writes as an escape.
  if (!text.includes("\\u0001")) return JSON.parse(text);
  return JSON.parse(text, (_key, v: unknown) => {
    if (typeof v === "object" && v !== null) {
      if (MAP in v) return new Map(v[MAP] as [unknown, unknown][]);
      if (SET in v) return new Set(v[SET] as unknown[]);
    }
    if (typeof v !== "string" || !v.startsWith(MARK)) return v;
    const rest = v.slice(1);
    if (rest.startsWith(MARK)) return rest;
    return /^-?\d+$/.test(rest) ? BigInt(rest) : Number(rest);
  });
}

/** A `bigint` in a prop: a number while that is exact, as props are read by
 *  Rust types that take numbers, and marked past it. */
export function bigintProp(n: bigint): number | string {
  const number = Number(n);
  return Number.isSafeInteger(number) ? number : MARK + n;
}
