// A React app over a `TestWorld`, through the real renderer: what the tests of
// the ECS layer share.

import { mkdtemp, rm } from "node:fs/promises";
import { build } from "esbuild";
import { fileURLToPath, pathToFileURL } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const NAMES = ["testing", "lib"];
let apps = 0;

/** Bundled once. Each app imports its own copy, so nothing is shared. */
const bundles = (async () => {
  const out = await mkdtemp(join(here, ".ecs-"));
  const contents = {
    testing: `export * from "../src/testing";`,
    lib: `
      export * from "../src/index";
      export {
        createElement, Fragment, memo, startTransition, useEffect, useMemo, useState,
      } from "react";
      export { decode, encode } from "../src/ecs/values";
      export { flushRaw } from "../src/bridge";
    `,
  };
  await Promise.all(
    NAMES.map((name) =>
      build({
        stdin: { contents: contents[name], resolveDir: here },
        bundle: true,
        format: "esm",
        define: { "process.env.NODE_ENV": '"production"' },
        outfile: join(out, `${name}.mjs`),
        logLevel: "silent",
      }),
    ),
  );
  return out;
})();

/** Removes the bundles. For `after`. */
export async function cleanUp() {
  await rm(await bundles, { recursive: true });
}

/** A new `TestWorld` and a runtime on it. `log` gets every host call that
 *  matters for the order of things. */
export async function newApp() {
  const out = await bundles;
  const load = (name) =>
    import(`${pathToFileURL(join(out, `${name}.mjs`))}?${apps}`);
  apps++;
  const { TestWorld } = await load("testing");
  const world = new TestWorld();
  const log = [];
  const batches = [];
  const apply = world.host.op_ecs_apply;
  globalThis.__bevyHost = {
    ...world.host,
    op_flush: (json) => {
      log.push("flush");
      batches.push(JSON.parse(json));
    },
    op_emit() {},
    op_request() {},
    op_animate() {},
    op_next_event: () => new Promise(() => {}),
    op_ecs_apply: (json) => {
      log.push("apply");
      return apply(json);
    },
  };
  const lib = await load("lib");
  return {
    lib,
    world,
    log,
    batches,
    /** Mounts `element` and draws it. */
    start(element) {
      void lib.mount(element);
      world.frame();
    },
    /** Clicks the first element that was created with a click handler. */
    click() {
      const node = batches
        .flat()
        .find((op) => op.op === "create" && op.props.onClick);
      world.send({ t: "uiEvent", event: { id: node.id, kind: "click" } });
      world.frame();
    },
    /** The text on screen, from every op so far. */
    texts() {
      const texts = new Map();
      for (const op of batches.flat()) {
        if (op.op === "create" && op.text !== undefined)
          texts.set(op.id, op.text);
        if (op.op === "updateText") texts.set(op.id, op.text);
        if (op.op === "remove") texts.delete(op.child);
      }
      return [...texts.values()];
    },
  };
}

/** Collects `console.error` while `run` runs. */
export async function errors(run) {
  const seen = [];
  const { console } = globalThis;
  const original = console.error;
  console.error = (...args) => seen.push(args.map(String).join(" "));
  try {
    await run();
  } finally {
    console.error = original;
  }
  return seen;
}
