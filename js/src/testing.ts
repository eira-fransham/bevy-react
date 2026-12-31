// A stand-in for Bevy's `World`, to test components without Bevy.
//
//   const world = new TestWorld();
//   globalThis.__bevyHost = { ...world.host, op_flush: …, … };
//   const { mount } = await import("bevy-react");   // after the host is there
//
// This module must not load the runtime, which looks for the host as it loads.

import type { Outbound } from "./bridge";
import { KEY_EVENTS } from "./keys";
import type { KeyboardEventData } from "./generated/types";
import { decode, encode } from "./ecs/values";
import type {
  Component,
  Entity,
  EventType,
  MessageType,
  Resource,
} from "./ecs/values";

interface Watch {
  target: string;
  path: string;
  /** What the last read found, or `null` before the first. */
  seen: string | null;
  /** Messages for the next read, already encoded. */
  waiting: string[];
}

/** Holds components and resources, and gives React its passes. */
export class TestWorld {
  /** What was triggered and written, in order. Only `observe`rs act on it. */
  readonly sent: { path: string; value: unknown }[] = [];

  /** By path and entity (or `"resource"`). `tick` rises with each insert. */
  private readonly values = new Map<
    string,
    Map<string, { text: string; tick: number }>
  >();
  private readonly observers = new Map<string, ((value: never) => void)[]>();
  private readonly watches = new Map<number, Watch>();
  /** By node id, as JSON. */
  private readonly rects = new Map<number, string>();
  private messages: Outbound[] = [];
  private handle: ((message: Outbound) => void) | undefined;
  private held = false;
  private lent = false;
  private ticks = 0;
  private handles = 0;
  private entities = 0n;
  private readonly alive = new Set<Entity>();

  /** The `op_ecs_*` functions, to spread into a test's `__bevyHost`. */
  readonly host: Record<string, unknown> = {
    op_ecs_enabled: () => true,
    op_ecs_on_message: (handle: (message: Outbound) => void) => {
      this.handle = handle;
    },
    op_ecs_hold: () => {
      this.held = true;
    },
    op_ecs_watch: (target: string, path: string) => {
      this.requireLoan();
      this.watches.set(++this.handles, {
        target,
        path,
        seen: null,
        waiting: [],
      });
      return this.handles;
    },
    op_ecs_unwatch: (handle: number) => {
      this.watches.delete(handle);
    },
    op_ecs_read: (handle: number) => {
      this.requireLoan();
      const watch = this.watches.get(handle);
      if (!watch) throw new Error(`nothing is watched as ${handle}`);
      if (watch.target === "messages")
        return `[${watch.waiting.splice(0).join()}]`;
      watch.seen = this.stamp(watch);
      return this.find(watch)?.text ?? null;
    },
    op_ecs_rect: (id: number) => {
      this.requireLoan();
      return this.rects.get(id) ?? null;
    },
    op_ecs_apply: (json: string) => {
      this.requireLoan();
      for (const sent of decode(json) as { path: string; value: unknown }[]) {
        this.sent.push(sent);
        this.deliver(sent.path, sent.value);
        for (const observer of this.observers.get(sent.path) ?? [])
          observer(sent.value as never);
      }
      return JSON.stringify(this.changed());
    },
  };

  /** How many components, resources, queries and messages React watches. */
  get watching(): number {
    return this.watches.size;
  }

  spawn<T extends readonly unknown[]>(
    ...components: {
      [K in keyof T]: readonly [Component<T[K]>, NoInfer<T[K]>];
    }
  ): Entity {
    // Past what a number can hold exactly, as real ones may be.
    const entity = ((1n << 60n) + ++this.entities) as Entity;
    this.alive.add(entity);
    for (const [component, value] of components)
      this.insert(entity, component, value);
    return entity;
  }

  /** Adds or replaces a component. */
  insert<T>(entity: Entity, component: Component<T>, value: NoInfer<T>): void {
    this.set(component.path, `${entity}`, value);
  }

  remove(entity: Entity, component: Component<unknown>): void {
    this.values.get(component.path)?.delete(`${entity}`);
  }

  /** Removes all its components. Relationships of others stay as they are. */
  despawn(entity: Entity): void {
    this.alive.delete(entity);
    for (const holders of this.values.values()) holders.delete(`${entity}`);
  }

  insertResource<T>(resource: Resource<T>, value: NoInfer<T>): void {
    this.set(resource.path, "resource", value);
  }

  removeResource(resource: Resource<unknown>): void {
    this.values.get(resource.path)?.delete("resource");
  }

  /** Lays out the element whose ref has this `id`, for its
   *  `getBoundingClientRect()`. Until then it has no size. */
  setRect(
    id: number,
    { x, y, width, height }: Record<"x" | "y" | "width" | "height", number>,
  ): void {
    this.rects.set(id, JSON.stringify([x, y, width, height]));
  }

  /** Writes a message for React to hear of. A key is pressed with no element
   *  focused. */
  write<T>(message: MessageType<T>, value: NoInfer<T>): void {
    const event = KEY_EVENTS.get(message.path);
    if (event)
      this.send({
        t: "key",
        event,
        path: [],
        value: value as KeyboardEventData,
      });
    else this.deliver(message.path, value);
  }

  /** Runs `observer` whenever React sends `type`, in place of Bevy's own. */
  observe<T>(
    type: EventType<T> | MessageType<T>,
    observer: (value: T) => void,
  ): void {
    const all = this.observers.get(type.path) ?? [];
    this.observers.set(type.path, [...all, observer]);
  }

  /** Queues a message from Bevy. */
  send(message: Outbound): void {
    this.messages.push(message);
  }

  /** One frame's pause: what changed, then the waiting messages. */
  frame(): void {
    const handle = this.handle;
    if (!handle) throw new Error("nothing is mounted");
    this.lent = true;
    try {
      const changed = this.changed();
      if (this.held || changed.length > 0) {
        this.held = false;
        handle({ t: "pause", changed });
      }
      for (const message of this.messages.splice(0)) handle(message);
    } finally {
      this.lent = false;
    }
  }

  private requireLoan(): void {
    if (!this.lent)
      throw new Error("the World can only be read during a React pass");
  }

  private set(path: string, target: string, value: unknown): void {
    let holders = this.values.get(path);
    if (!holders) this.values.set(path, (holders = new Map()));
    holders.set(target, { text: encode(value), tick: ++this.ticks });
  }

  private find({ target, path }: Watch) {
    if (target !== "matching") return this.values.get(path)?.get(target);
    const [with_, without] = JSON.parse(path) as [string[], string[]];
    const has = (entity: Entity, path: string) =>
      this.values.get(path)?.has(`${entity}`) ?? false;
    const found = [...this.alive].filter(
      (entity) =>
        with_.every((path) => has(entity, path)) &&
        !without.some((path) => has(entity, path)),
    );
    return { text: encode(found), tick: 0 };
  }

  private deliver(path: string, value: unknown): void {
    for (const watch of this.watches.values())
      if (watch.target === "messages" && watch.path === path)
        watch.waiting.push(encode(value));
  }

  private stamp(watch: Watch): string {
    const found = this.find(watch);
    if (!found) return "absent";
    return watch.target === "matching" ? found.text : `${found.tick}`;
  }

  /** As Bevy does, reports each change once until it is read again. */
  private changed(): number[] {
    const changed: number[] = [];
    for (const [handle, watch] of this.watches) {
      if (watch.waiting.length > 0) changed.push(handle);
      if (watch.seen === null || watch.seen === this.stamp(watch)) continue;
      watch.seen = null;
      changed.push(handle);
    }
    return changed;
  }
}
