import { lending } from "./host";
import { hold } from "./pass";

/** Runs `load`, which loads React's scheduler. In an app that lends its
 *  `World`, the scheduler then waits for passes: it takes whatever
 *  `setImmediate` is there when it loads. */
export function withHeldScheduler<T>(load: () => T): T {
  if (!lending) return load();
  const g = globalThis as { setImmediate?: unknown };
  const original = g.setImmediate;
  g.setImmediate = hold;
  try {
    return load();
  } finally {
    if (original === undefined) delete g.setImmediate;
    else g.setImmediate = original;
  }
}
