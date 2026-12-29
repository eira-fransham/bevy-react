// Passes. React only runs in one: a message's handler, then the events it sent,
// then the render, until nothing is left to do. The `World` changes only where
// a pass applies events, so it never changes under a handler or a render.

import { host, lending, pass } from "./host";
import { invalidate, sweep } from "./store";
import { encode } from "./values";
import type { EventType, MessageType } from "./values";

/** A marker event needs no value. */
type Payload<T> = [T] extends [true] ? [] : [value: T];

/** After this many renders that each led to another, a pass is cut short. */
const MAX_ROUNDS = 100;

/** Events and messages to apply, already encoded. */
let queue: { path: string; value: string }[] = [];
/** React's own work that waits for a pass. */
let held: (() => void)[] = [];

/** Triggers an `Event` or `EntityEvent` once the running handler has returned,
 *  and before the render that follows, or in the next pass if none is running.
 *  Those sent together are applied in order. */
export function trigger<T>(event: EventType<T>, ...value: Payload<T>): void {
  send(event.path, value);
}

/** Writes a `Message`, in order with what is `trigger`ed. */
export function write<T>(message: MessageType<T>, ...value: Payload<T>): void {
  send(message.path, value);
}

function send(path: string, value: readonly unknown[]): void {
  if (!lending) throw new Error("this host lends no World");
  queue.push({ path, value: encode(value.length === 0 ? true : value[0]) });
  if (!pass.running) host.op_ecs_hold();
}

/** Runs `work` in a pass, where it may read the `World`: for after an `await`
 *  or in a timer. It runs in the next pass, or, if one is running, later in
 *  that one, once the events sent so far are applied. */
export function runInPass(work: () => void): void {
  if (!lending) throw new Error("this host lends no World");
  hold(work);
}

/** Keeps `work` for a later round of the running pass, or for the next pass. */
export function hold(work: () => void): void {
  held.push(work);
  if (!pass.running) host.op_ecs_hold();
}

/** Runs `handler` and all that follows from it. `flushSync` is React's. */
export function runPass(
  handler: () => void,
  flushSync: (work: () => void) => void,
): void {
  pass.running = true;
  try {
    attempt(() =>
      flushSync(() => {
        attempt(handler);
        applyQueue();
      }),
    );
    for (let round = 0; held.length > 0 || queue.length > 0; round++) {
      if (round === MAX_ROUNDS) {
        cutShort();
        break;
      }
      const work = held;
      held = [];
      work.forEach(attempt);
      if (queue.length > 0) attempt(() => flushSync(applyQueue));
    }
    sweep();
  } finally {
    pass.running = false;
  }
}

function applyQueue(): void {
  if (queue.length === 0) return;
  const items = queue.map(
    ({ path, value }) => `{"path":${JSON.stringify(path)},"value":${value}}`,
  );
  queue = [];
  invalidate(JSON.parse(host.op_ecs_apply(`[${items.join()}]`)) as number[]);
}

function cutShort(): void {
  const last = queue.at(-1);
  if (last) {
    console.error(
      `[js] ${last.path} is sent again by each render that it causes: stopped after ${MAX_ROUNDS}`,
    );
    queue = [];
  }
  // A long transition, for one, goes on in the next frame.
  if (held.length > 0) host.op_ecs_hold();
}

/** An error in one step mustn't keep the rest of the pass from running. */
function attempt(step: () => void): void {
  try {
    step();
  } catch (e) {
    console.error("[js] error in a React pass:", e);
  }
}
