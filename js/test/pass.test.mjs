// Passes: when handlers, events and renders run, and what they see of the
// World.
//
// Run: npm test -w bevy-react

import { after, test } from "node:test";
import assert from "node:assert/strict";
import { setTimeout } from "node:timers";
import { setTimeout as sleep } from "node:timers/promises";
import { cleanUp, errors, newApp } from "./ecs-app.mjs";

after(cleanUp);

const OUTSIDE = /the World can only be read during a React pass/;

/** An app with a counter in the World that `Add` raises. */
async function counting() {
  const app = await newApp();
  const { component, event, message } = app.lib;
  const Count = component("test::Count");
  const Add = event("test::Add");
  const Note = message("test::Note");
  const entity = app.world.spawn([Count, 0]);
  let count = 0;
  app.world.observe(Add, (n) => {
    count += n;
    app.world.insert(entity, Count, count);
  });
  return { ...app, Count, Add, Note, entity };
}

test("a handler's events are applied before the render", async () => {
  const { lib, log, start, click, world, Add, Note } = await counting();
  function App() {
    const [n, setN] = lib.useState(0);
    log.push("render");
    const onClick = () => {
      log.push("handler");
      lib.trigger(Add, 1);
      lib.write(Note, "hello");
      setN(n + 1);
    };
    return lib.createElement("button", { onClick }, `${n}`);
  }
  start(lib.createElement(App));
  assert.deepEqual(log.splice(0), ["render", "flush"]);
  click();
  assert.deepEqual(log, ["handler", "apply", "render", "flush"]);
  assert.deepEqual(world.sent, [
    { path: "test::Add", value: 1 },
    { path: "test::Note", value: "hello" },
  ]);
});

test("a handler reads one World, whatever it triggers", async () => {
  const { lib, start, click, Count, Add, entity } = await counting();
  const seen = [];
  const onClick = () => {
    seen.push(lib.world.get(Count, entity));
    lib.trigger(Add, 1);
    seen.push(lib.world.get(Count, entity));
  };
  start(lib.createElement("button", { onClick }));
  click();
  click();
  assert.deepEqual(seen, [0, 0, 1, 1]);
});

test("what a handler sends is fixed when it sends it", async () => {
  const { lib, start, click, world, Note } = await counting();
  const onClick = () => {
    const note = { text: "before" };
    lib.write(Note, note);
    note.text = "after";
  };
  start(lib.createElement("button", { onClick }));
  click();
  assert.deepEqual(world.sent[0].value, { text: "before" });
});

test("events from an effect are applied in the same pass", async () => {
  const { lib, start, click, world, Add } = await counting();
  function App() {
    const [n, setN] = lib.useState(0);
    lib.useEffect(() => {
      if (n > 0) lib.trigger(Add, n);
    }, [n]);
    return lib.createElement("button", { onClick: () => setN(n + 1) });
  }
  start(lib.createElement(App));
  click();
  assert.deepEqual(world.sent, [{ path: "test::Add", value: 1 }]);
});

test("an effect that always triggers is stopped", async () => {
  const { lib, start, click, world, log, Count, Add, entity } =
    await counting();
  let looping = false;
  function App() {
    const count = lib.useComponent(Count, entity);
    lib.useEffect(() => {
      if (looping) lib.trigger(Add, 1);
    });
    const onClick = () => {
      looping = !looping;
      lib.trigger(Add, 1);
    };
    return lib.createElement("button", { onClick }, `${count}`);
  }
  start(lib.createElement(App));
  const seen = await errors(() => click());
  assert.equal(seen.length, 1);
  assert.match(seen[0], /test::Add/);
  assert.ok(log.filter((entry) => entry === "apply").length <= 101);

  const before = world.sent.length;
  assert.deepEqual(await errors(() => click()), []);
  assert.equal(world.sent.length, before + 1);
});

test("a handler that throws still ends its pass", async () => {
  const { lib, start, click, world, texts, Count, Add, entity } =
    await counting();
  let fail = true;
  function App() {
    const count = lib.useComponent(Count, entity);
    const onClick = () => {
      lib.trigger(Add, 1);
      if (fail) throw new Error("the handler's own error");
    };
    return lib.createElement(
      "node",
      { onClick },
      lib.createElement("text", null, `${count}`),
    );
  }
  start(lib.createElement(App));
  const seen = await errors(() => click());
  assert.equal(seen.length, 1);
  assert.match(seen[0], /the handler's own error/);
  assert.deepEqual(texts(), ["1"]);
  fail = false;
  click();
  assert.deepEqual(texts(), ["2"]);
  assert.equal(world.sent.length, 2);
});

test("state set outside a pass renders in the next pause", async () => {
  const { lib, start, world, texts } = await counting();
  let setText;
  function App() {
    const [text, set] = lib.useState("start");
    setText = set;
    return lib.createElement("text", null, text);
  }
  start(lib.createElement(App));
  const ways = {
    timer: () => setTimeout(() => setText("timer"), 1),
    await: async () => {
      await sleep(1);
      setText("await");
    },
    transition: () => lib.startTransition(() => setText("transition")),
    flushSync: () => lib.flushSync(() => setText("flushSync")),
  };
  let before = "start";
  for (const [name, set] of Object.entries(ways)) {
    set();
    await sleep(20);
    assert.deepEqual(texts(), [before], `${name} rendered outside a pass`);
    world.frame();
    assert.deepEqual(texts(), [name]);
    before = name;
  }
});

test("events sent outside a pass are applied in the next pause", async () => {
  const { lib, start, world, texts, Count, Add, entity } = await counting();
  const App = () =>
    lib.createElement("text", null, `${lib.useComponent(Count, entity)}`);
  start(lib.createElement(App));
  lib.trigger(Add, 5);
  assert.deepEqual(world.sent, []);
  world.frame();
  assert.deepEqual(world.sent, [{ path: "test::Add", value: 5 }]);
  assert.deepEqual(texts(), ["5"]);
});

test("reading outside a pass throws", async () => {
  const { lib, start, Count, entity } = await counting();
  start(lib.createElement("node"));
  assert.throws(() => lib.world.get(Count, entity), OUTSIDE);
  assert.throws(() => lib.world.has(Count), OUTSIDE);
});

test("cells that nothing uses are dropped", async () => {
  const { lib, start, click, world, Count, entity } = await counting();
  const other = world.spawn([Count, 7]);
  function App() {
    lib.useComponent(Count, entity);
    return lib.createElement("button", {
      onClick: () => lib.world.get(Count, other),
    });
  }
  start(lib.createElement(App));
  assert.equal(world.watching, 1);
  click();
  assert.equal(world.watching, 1);
});

test("entities survive nested in props and events", async () => {
  const { lib, start, click, world, batches } = await counting();
  const Move = lib.event("test::Move");
  const big = 2n ** 60n + 1n;
  function App() {
    return lib.createElement("node", {
      small: 5n,
      big,
      nested: { ids: [5n, big] },
      onClick: () => lib.trigger(Move, { items: [big], count: 5n }),
    });
  }
  start(lib.createElement(App));
  const { props } = batches.flat().find((op) => op.op === "create");
  assert.equal(props.small, 5);
  assert.equal(props.big, `\u0001${big}`);
  assert.deepEqual(props.nested, { ids: [5, `\u0001${big}`] });
  click();
  assert.deepEqual(world.sent[0].value, { items: [big], count: 5n });
});

test("maps and sets survive encoding", async () => {
  const { lib, world } = await newApp();
  const entity = world.spawn();
  const value = {
    prices: new Map([
      ["\u0001map", 1n],
      ["b", new Map([[entity, new Set(["\u0001set", NaN])]])],
    ]),
    empty: [new Map(), new Set()],
    list: ["\u0001map", "\u0001set"],
  };
  const text = lib.encode(value);
  assert.ok(text.includes('{"\\u0001map":['), text);
  assert.deepEqual(lib.decode(text), value);
  assert.deepEqual(lib.decode('{"\\u0001set":["end"]}'), new Set(["end"]));
});

test("values survive encoding", async () => {
  const { lib } = await newApp();
  const values = [
    0,
    -1.5,
    2n ** 63n,
    -(2n ** 63n),
    0n,
    NaN,
    Infinity,
    -Infinity,
    "",
    "text",
    "\u0001",
    "\u00015",
    "\u0001\u0001NaN",
    "in the \u0001 middle",
    null,
    true,
    [1n, ["\u0001"], { a: NaN, b: { c: 3n } }],
  ];
  for (const value of values)
    assert.deepEqual(lib.decode(lib.encode(value)), value);
  assert.equal(lib.encode(5n), '"\\u00015"');
  assert.equal(lib.encode(-Infinity), '"\\u0001-Infinity"');
});
