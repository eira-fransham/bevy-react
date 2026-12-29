// The hooks that read the World: which components render when it changes.
//
// Run: npm test -w bevy-react

import { after, test } from "node:test";
import assert from "node:assert/strict";
import { cleanUp, newApp } from "./ecs-app.mjs";

after(cleanUp);

/** An app, and `rendered()`: which components rendered since the last call. */
async function tracking() {
  const app = await newApp();
  const rendered = [];
  return {
    ...app,
    h: app.lib.createElement,
    render: (name) => rendered.push(name),
    rendered: () => rendered.splice(0).sort(),
  };
}

test("only what read a change renders", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Name = lib.component("test::Name");
  const Colour = lib.component("test::Colour");
  const Tracks = lib.component("test::Tracks");
  const tracks = ["Bass", "Drums"].map((name) => world.spawn([Name, name]));
  const composition = world.spawn([Tracks, tracks]);
  function Track({ track }) {
    const name = lib.useComponent(Name, track);
    render(name);
    return h("text", null, name);
  }
  function App() {
    render("App");
    return lib
      .useRelationship(Tracks, composition)
      .map((track) => h(Track, { track, key: track }));
  }
  start(h(App));
  assert.deepEqual(rendered(), ["App", "Bass", "Drums"]);

  world.insert(tracks[0], Name, "Keys");
  world.frame();
  assert.deepEqual(rendered(), ["Keys"]);
  assert.deepEqual(texts(), ["Keys", "Drums"]);

  world.insert(tracks[0], Colour, "red");
  world.frame();
  assert.deepEqual(rendered(), []);
});

test("an unchanged component keeps its identity", async () => {
  const { lib, h, world, start, render, rendered } = await tracking();
  const Span = lib.component("test::Span");
  const Other = lib.component("test::Other");
  const clip = world.spawn([Span, { start: 1, end: 2 }], [Other, 0]);
  const seen = [];
  function App() {
    render("App");
    seen.push(lib.useComponent(Span, clip));
    lib.useComponent(Other, clip);
    return null;
  }
  start(h(App));
  rendered();
  // The tick changes, but the value doesn't.
  world.insert(clip, Span, { start: 1, end: 2 });
  world.frame();
  assert.deepEqual(rendered(), []);
  world.insert(clip, Other, 1);
  world.insert(clip, Span, { start: 1, end: 2 });
  world.frame();
  assert.deepEqual(rendered(), ["App"]);
  assert.equal(seen[0], seen.at(-1));
});

test("a list follows its members", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Start = lib.component("test::Start");
  const Clips = lib.component("test::Clips");
  const clips = [1, 2, 20].map((start) => world.spawn([Start, start]));
  const track = world.spawn([Clips, clips]);
  function Clip({ clip }) {
    render("Clip");
    return h("text", null, `${lib.useComponent(Start, clip)}`);
  }
  const MemoClip = lib.memo(Clip);
  function List() {
    render("List");
    const visible = lib.useWorld(
      (world) =>
        world
          .related(Clips, track)
          .filter((clip) => world.get(Start, clip) < 10),
      [track],
    );
    return visible.map((clip) => h(MemoClip, { clip, key: clip }));
  }
  start(h(List));
  assert.deepEqual(rendered(), ["Clip", "Clip", "List"]);

  world.insert(clips[0], Start, 3);
  world.frame();
  assert.deepEqual(rendered(), ["Clip"], "it moved within view");
  world.insert(clips[2], Start, 5);
  world.frame();
  assert.deepEqual(rendered(), ["Clip", "List"], "one came into view");
  assert.deepEqual(texts(), ["3", "2", "5"]);

  const added = world.spawn([Start, 6]);
  world.insert(track, Clips, [...clips, added]);
  world.frame();
  assert.deepEqual(rendered(), ["Clip", "List"], "one was added");
  world.despawn(clips[1]);
  world.insert(track, Clips, [clips[0], clips[2], added]);
  world.frame();
  assert.deepEqual(rendered(), ["List"], "one was deleted");
  assert.deepEqual(texts(), ["3", "5", "6"]);
});

test("a deleted entity's component never renders", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Name = lib.component("test::Name");
  const Tracks = lib.component("test::Tracks");
  const track = world.spawn([Name, "Bass"]);
  const composition = world.spawn([Tracks, [track]]);
  function Track() {
    // Throws once the entity is gone.
    const length = lib.useWorld((world) => world.get(Name, track).length, []);
    render("Track");
    return h("text", null, `${length}`);
  }
  function App() {
    render("App");
    return lib
      .useRelationship(Tracks, composition)
      .map((track) => h(Track, { key: track }));
  }
  start(h(App));
  rendered();
  world.despawn(track);
  world.insert(composition, Tracks, []);
  world.frame();
  assert.deepEqual(rendered(), ["App"]);
  assert.deepEqual(texts(), []);
});

test("a missing component is undefined, and is seen when it arrives", async () => {
  const { lib, h, world, start, texts } = await tracking();
  const Name = lib.component("test::Name");
  const Muted = lib.component("test::Muted");
  const Playing = lib.resource("test::Playing");
  const track = world.spawn();
  const App = () =>
    h(
      "text",
      null,
      [
        lib.useComponent(Name, track),
        lib.useHas(Muted, track),
        lib.useResource(Playing),
      ].join(),
    );
  start(h(App));
  assert.deepEqual(texts(), [",false,"]);
  world.insert(track, Name, "Bass");
  world.insert(track, Muted, true);
  world.insertResource(Playing, true);
  world.frame();
  assert.deepEqual(texts(), ["Bass,true,true"]);
  world.remove(track, Name);
  world.remove(track, Muted);
  world.removeResource(Playing);
  world.frame();
  assert.deepEqual(texts(), [",false,"]);
});

test("dependencies that JS changes run it again", async () => {
  const { lib, h, world, start, click, texts } = await tracking();
  const Name = lib.component("test::Name");
  const tracks = ["Bass", "Drums"].map((name) => world.spawn([Name, name]));
  function App() {
    const [i, setI] = lib.useState(0);
    const name = lib.useWorld((world) => world.get(Name, tracks[i]), [i]);
    return h("node", { onClick: () => setI(1) }, h("text", null, name));
  }
  start(h(App));
  assert.deepEqual(texts(), ["Bass"]);
  click();
  assert.deepEqual(texts(), ["Drums"]);
  world.insert(tracks[1], Name, "Keys");
  world.frame();
  assert.deepEqual(texts(), ["Keys"], "it follows what it reads now");
  assert.equal(world.watching, 1);
});

test("a change between render and subscription is seen", async () => {
  const { lib, h, world, start, texts } = await tracking();
  const Name = lib.component("test::Name");
  const Rename = lib.event("test::Rename");
  const track = world.spawn([Name, "Bass"]);
  world.observe(Rename, (name) => world.insert(track, Name, name));
  function Child() {
    lib.useEffect(() => lib.trigger(Rename, "Keys"), []);
    return null;
  }
  const App = () =>
    h("node", null, h("text", null, lib.useComponent(Name, track)), h(Child));
  start(h(App));
  assert.deepEqual(texts(), ["Keys"]);
});

test("useSingle is undefined for none and for several", async () => {
  const { lib, h, world, start, texts } = await tracking();
  const Composition = lib.component("test::Composition");
  const App = () => h("text", null, `${lib.useSingle(Composition)}`);
  start(h(App));
  assert.deepEqual(texts(), ["undefined"]);
  const one = world.spawn([Composition, true]);
  world.frame();
  assert.deepEqual(texts(), [`${one}`]);
  const other = world.spawn([Composition, true]);
  world.frame();
  assert.deepEqual(texts(), ["undefined"]);
  world.despawn(one);
  world.frame();
  assert.deepEqual(texts(), [`${other}`]);
});

test("useQuery needs all of its components", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Name = lib.component("test::Name");
  const Gain = lib.component("test::Gain");
  const track = world.spawn([Name, "Bass"]);
  function App() {
    render("App");
    const row = lib.useQuery([Name, Gain], track);
    return h("text", null, row ? row.join() : "none");
  }
  start(h(App));
  assert.deepEqual(texts(), ["none"]);
  world.insert(track, Gain, 0.5);
  world.frame();
  assert.deepEqual(texts(), ["Bass,0.5"]);
  rendered();
  world.insert(track, Gain, 0.5);
  world.frame();
  assert.deepEqual(rendered(), [], "its items are the same");
});
