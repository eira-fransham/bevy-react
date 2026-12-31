// The host's functions for the ECS, and whether they may be used now.

interface EcsHost {
  /** Whether the host lends the `World`. An app always does. */
  op_ecs_enabled(): boolean;
  /** Starts watching, and returns a handle. `target` is an entity's digits,
   *  `"resource"`, `"messages"`, or `"matching"`, where `path` is JSON: the
   *  paths of the components to have, and of those to lack. */
  op_ecs_watch(target: string, path: string): number;
  /** The value as JSON, or `null` if absent. For messages, those that came
   *  since the last read. */
  op_ecs_read(handle: number): string | null;
  /** Where the element with this node id was last laid out, as the JSON of
   *  `[x, y, width, height]`, or `null` if it wasn't. */
  op_ecs_rect(id: number): string | null;
  op_ecs_unwatch(handle: number): void;
  /** Applies events and messages. Returns the handles that changed, as JSON. */
  op_ecs_apply(json: string): string;
  /** Asks for a pass. */
  op_ecs_hold(): void;
}

/** Only to be called if `lending`: a test's host may not have these. */
export const host = (globalThis as unknown as { __bevyHost: EcsHost })
  .__bevyHost;

/** Whether the host lends the `World`, so that React only runs in passes. An
 *  app always does; tests that drive the JS thread by itself don't. */
export const lending = host?.op_ecs_enabled?.() ?? false;

/** Whether a pass is running. */
export const pass = { running: false };
