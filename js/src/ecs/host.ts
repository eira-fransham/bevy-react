// The host's functions for the ECS, and whether they may be used now.

interface EcsHost {
  /** Whether the app lends its `World`. */
  op_ecs_enabled(): boolean;
  /** Starts watching, and returns a handle. `target` is an entity's digits,
   *  `"resource"` or `"single"`. */
  op_ecs_watch(target: string, path: string): number;
  /** The value as JSON, or `null` if absent. */
  op_ecs_read(handle: number): string | null;
  op_ecs_unwatch(handle: number): void;
  /** Applies events and messages. Returns the handles that changed, as JSON. */
  op_ecs_apply(json: string): string;
  /** Asks for a pass. */
  op_ecs_hold(): void;
}

/** Only to be called if `lending`: other hosts may not have these. */
export const host = (globalThis as unknown as { __bevyHost: EcsHost })
  .__bevyHost;

/** Whether the app lends its `World`: then React only runs in passes. */
export const lending = host?.op_ecs_enabled?.() ?? false;

/** Whether a pass is running. */
export const pass = { running: false };
