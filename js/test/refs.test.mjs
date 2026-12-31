// What a ref gives, through React and the real renderer: the ops that reach
// Rust, and what it reads from a lent `World`.
//
// Run: npm test -w bevy-react

import { after, test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { build } from "esbuild";
import { fileURLToPath, pathToFileURL } from "node:url";
import { setTimeout } from "node:timers";
import { dirname, join } from "node:path";
import { cleanUp, newApp } from "./ecs-app.mjs";

after(cleanUp);

const batches = [];
globalThis.__bevyHost = {
  op_flush: (json) => batches.push(JSON.parse(json)),
  op_emit() {},
  op_request() {},
  op_animate() {},
  op_next_event: () => new Promise(() => {}),
};

const here = dirname(fileURLToPath(import.meta.url));
const out = await mkdtemp(join(here, ".refs-"));
let lib;
try {
  await build({
    stdin: {
      contents: `
        export { render } from "../src/renderer";
        export { createElement, useEffect, useRef } from "react";
      `,
      resolveDir: here,
    },
    bundle: true,
    format: "esm",
    define: { "process.env.NODE_ENV": '"production"' },
    outfile: join(out, "lib.mjs"),
    logLevel: "silent",
  });
  lib = await import(pathToFileURL(join(out, "lib.mjs")));
} finally {
  await rm(out, { recursive: true });
}
const { createElement: h, render, useEffect, useRef } = lib;

test("an element can take the focus in the effect after its first render", async () => {
  let refs;
  function App() {
    const field = useRef(null);
    const canvas = useRef(null);
    useEffect(() => {
      refs = { field: field.current, canvas: canvas.current };
      field.current.focus();
      canvas.current.focus();
    }, []);
    return h(
      "node",
      null,
      h("editableText", { ref: field }),
      h("canvas", { ref: canvas, tabIndex: 0 }),
    );
  }
  render(h(App));
  await new Promise((done) => setTimeout(done));
  assert.equal(refs.field.type, "editableText");
  assert.equal(refs.canvas.type, "canvas");
  assert.deepEqual(batches.slice(-2), [
    [{ op: "focus", id: refs.field.id, focused: true }],
    [{ op: "focus", id: refs.canvas.id, focused: true }],
  ]);
  const created = batches[0].filter((op) => op.op === "create");
  assert.ok(created.some((op) => op.id === refs.field.id));
  assert.ok(created.every((op) => !("ref" in op.props)));
});

/** An app with a `<node>` and a `<canvas>`, and their refs. */
async function elements() {
  const { lib, world, start } = await newApp();
  const refs = {};
  start(
    lib.createElement(
      lib.Fragment,
      null,
      ...["node", "canvas"].map((type) =>
        lib.createElement(type, {
          key: type,
          ref: (element) => {
            if (element) refs[type] = element;
          },
        }),
      ),
    ),
  );
  /** Runs `read` in a pass. */
  const inPass = (read) => {
    let result;
    lib.runInPass(() => {
      result = read();
    });
    world.frame();
    return result;
  };
  return { world, refs, inPass };
}

test("a ref says where its element is", async () => {
  const { world, refs, inPass } = await elements();
  for (const element of [refs.node, refs.canvas]) {
    world.setRect(element.id, { x: 10, y: 20, width: 30, height: 40 });
    assert.deepEqual(
      inPass(() => element.getBoundingClientRect()),
      {
        x: 10,
        y: 20,
        width: 30,
        height: 40,
        top: 20,
        right: 40,
        bottom: 60,
        left: 10,
      },
    );
  }
});

test("an element without a layout is nowhere, with no size", async () => {
  const { refs, inPass } = await elements();
  const rect = inPass(() => refs.node.getBoundingClientRect());
  assert.deepEqual(Object.values(rect), Array(8).fill(0));
});

test("where an element is can only be read in a pass", async () => {
  const { refs } = await elements();
  assert.throws(
    () => refs.node.getBoundingClientRect(),
    /^Error: the World can only be read during a React pass$/,
  );
});

test("a host that lends no World doesn't know where an element is", async () => {
  let ref;
  render(h("node", { ref: (element) => (ref = element ?? ref) }));
  await new Promise((done) => setTimeout(done));
  assert.throws(
    () => ref.getBoundingClientRect(),
    /^Error: this host lends no World$/,
  );
});
