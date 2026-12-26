// Unit test for the devtools' event log (`js/src/devtools/recorder.ts`).
//
// Same esbuild-on-the-fly rig as mirror.test.mjs (extensionless TS imports).
//
// Run: npm test -w bevy-react

import { test } from "node:test";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const entry = join(
  dirname(fileURLToPath(import.meta.url)),
  "../src/devtools/recorder.ts",
);
const bundled = await build({
  entryPoints: [entry],
  bundle: true,
  format: "esm",
  write: false,
  logLevel: "silent",
});
const code = Buffer.from(bundled.outputFiles[0].contents).toString("base64");
const { recorder } = await import(`data:text/javascript;base64,${code}`);

test("a key is logged like the app event it ends as", () => {
  const value = { key: "F5", handled: false };
  recorder.onOutbound({ t: "key", event: "keyDown", path: [7, 3], value });
  const { dir, kind, name, detail, devtools } = recorder.entries().at(-1);
  assert.deepEqual(
    { dir, kind, name, detail, devtools },
    {
      dir: "in",
      kind: "event",
      name: "keyDown",
      detail: value,
      devtools: false,
    },
  );
});
