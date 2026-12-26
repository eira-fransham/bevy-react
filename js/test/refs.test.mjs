// What a ref gives, through React and the real renderer: the ops that reach
// Rust are the check.
//
// Run: npm test -w bevy-react

import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { build } from "esbuild";
import { fileURLToPath, pathToFileURL } from "node:url";
import { setTimeout } from "node:timers";
import { dirname, join } from "node:path";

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
