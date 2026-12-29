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
  const Bags = lib.component("test::Bags");
  const bags = ["Backpack", "Satchel"].map((name) => world.spawn([Name, name]));
  const inventory = world.spawn([Bags, bags]);
  function Bag({ bag }) {
    const name = lib.useComponent(Name, bag);
    render(name);
    return h("text", null, name);
  }
  function App() {
    render("App");
    return lib
      .useRelationship(Bags, inventory)
      .map((bag) => h(Bag, { bag, key: bag }));
  }
  start(h(App));
  assert.deepEqual(rendered(), ["App", "Backpack", "Satchel"]);

  world.insert(bags[0], Name, "Pouch");
  world.frame();
  assert.deepEqual(rendered(), ["Pouch"]);
  assert.deepEqual(texts(), ["Pouch", "Satchel"]);

  world.insert(bags[0], Colour, "red");
  world.frame();
  assert.deepEqual(rendered(), []);
});

test("an unchanged component keeps its identity", async () => {
  const { lib, h, world, start, render, rendered } = await tracking();
  const Span = lib.component("test::Span");
  const Other = lib.component("test::Other");
  const item = world.spawn([Span, { start: 1, end: 2 }], [Other, 0]);
  const seen = [];
  function App() {
    render("App");
    seen.push(lib.useComponent(Span, item));
    lib.useComponent(Other, item);
    return null;
  }
  start(h(App));
  rendered();
  // The tick changes, but the value doesn't.
  world.insert(item, Span, { start: 1, end: 2 });
  world.frame();
  assert.deepEqual(rendered(), []);
  world.insert(item, Other, 1);
  world.insert(item, Span, { start: 1, end: 2 });
  world.frame();
  assert.deepEqual(rendered(), ["App"]);
  assert.equal(seen[0], seen.at(-1));
});

test("a list follows its members", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Start = lib.component("test::Start");
  const Items = lib.component("test::Items");
  const items = [1, 2, 20].map((start) => world.spawn([Start, start]));
  const bag = world.spawn([Items, items]);
  function Item({ item }) {
    render("Item");
    return h("text", null, `${lib.useComponent(Start, item)}`);
  }
  const MemoItem = lib.memo(Item);
  function List() {
    render("List");
    const visible = lib.useWorld(
      (world) =>
        world.related(Items, bag).filter((item) => world.get(Start, item) < 10),
      [bag],
    );
    return visible.map((item) => h(MemoItem, { item, key: item }));
  }
  start(h(List));
  assert.deepEqual(rendered(), ["Item", "Item", "List"]);

  world.insert(items[0], Start, 3);
  world.frame();
  assert.deepEqual(rendered(), ["Item"], "it moved within view");
  world.insert(items[2], Start, 5);
  world.frame();
  assert.deepEqual(rendered(), ["Item", "List"], "one came into view");
  assert.deepEqual(texts(), ["3", "2", "5"]);

  const added = world.spawn([Start, 6]);
  world.insert(bag, Items, [...items, added]);
  world.frame();
  assert.deepEqual(rendered(), ["Item", "List"], "one was added");
  world.despawn(items[1]);
  world.insert(bag, Items, [items[0], items[2], added]);
  world.frame();
  assert.deepEqual(rendered(), ["List"], "one was deleted");
  assert.deepEqual(texts(), ["3", "5", "6"]);
});

test("a deleted entity's component never renders", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Name = lib.component("test::Name");
  const Bags = lib.component("test::Bags");
  const bag = world.spawn([Name, "Backpack"]);
  const inventory = world.spawn([Bags, [bag]]);
  function Bag() {
    // Throws once the entity is gone.
    const length = lib.useWorld((world) => world.get(Name, bag).length, []);
    render("Bag");
    return h("text", null, `${length}`);
  }
  function App() {
    render("App");
    return lib
      .useRelationship(Bags, inventory)
      .map((bag) => h(Bag, { key: bag }));
  }
  start(h(App));
  rendered();
  world.despawn(bag);
  world.insert(inventory, Bags, []);
  world.frame();
  assert.deepEqual(rendered(), ["App"]);
  assert.deepEqual(texts(), []);
});

test("a missing component is undefined, and is seen when it arrives", async () => {
  const { lib, h, world, start, texts } = await tracking();
  const Name = lib.component("test::Name");
  const Locked = lib.component("test::Locked");
  const Paused = lib.resource("test::Paused");
  const bag = world.spawn();
  const App = () =>
    h(
      "text",
      null,
      [
        lib.useComponent(Name, bag),
        lib.useHas(Locked, bag),
        lib.useResource(Paused),
      ].join(),
    );
  start(h(App));
  assert.deepEqual(texts(), [",false,"]);
  world.insert(bag, Name, "Backpack");
  world.insert(bag, Locked, true);
  world.insertResource(Paused, true);
  world.frame();
  assert.deepEqual(texts(), ["Backpack,true,true"]);
  world.remove(bag, Name);
  world.remove(bag, Locked);
  world.removeResource(Paused);
  world.frame();
  assert.deepEqual(texts(), [",false,"]);
});

test("dependencies that JS changes run it again", async () => {
  const { lib, h, world, start, click, texts } = await tracking();
  const Name = lib.component("test::Name");
  const bags = ["Backpack", "Satchel"].map((name) => world.spawn([Name, name]));
  function App() {
    const [i, setI] = lib.useState(0);
    const name = lib.useWorld((world) => world.get(Name, bags[i]), [i]);
    return h("node", { onClick: () => setI(1) }, h("text", null, name));
  }
  start(h(App));
  assert.deepEqual(texts(), ["Backpack"]);
  click();
  assert.deepEqual(texts(), ["Satchel"]);
  world.insert(bags[1], Name, "Pouch");
  world.frame();
  assert.deepEqual(texts(), ["Pouch"], "it follows what it reads now");
  assert.equal(world.watching, 1);
});

test("a change between render and subscription is seen", async () => {
  const { lib, h, world, start, texts } = await tracking();
  const Name = lib.component("test::Name");
  const Rename = lib.event("test::Rename");
  const bag = world.spawn([Name, "Backpack"]);
  world.observe(Rename, (name) => world.insert(bag, Name, name));
  function Child() {
    lib.useEffect(() => lib.trigger(Rename, "Pouch"), []);
    return null;
  }
  const App = () =>
    h("node", null, h("text", null, lib.useComponent(Name, bag)), h(Child));
  start(h(App));
  assert.deepEqual(texts(), ["Pouch"]);
});

test("useSingle is undefined for none and for several", async () => {
  const { lib, h, world, start, texts } = await tracking();
  const Inventory = lib.component("test::Inventory");
  const App = () => h("text", null, `${lib.useSingle(Inventory)}`);
  start(h(App));
  assert.deepEqual(texts(), ["undefined"]);
  const one = world.spawn([Inventory, true]);
  world.frame();
  assert.deepEqual(texts(), [`${one}`]);
  const other = world.spawn([Inventory, true]);
  world.frame();
  assert.deepEqual(texts(), ["undefined"]);
  world.despawn(one);
  world.frame();
  assert.deepEqual(texts(), [`${other}`]);
});

test("useQuery needs all of its components", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Name = lib.component("test::Name");
  const Weight = lib.component("test::Weight");
  const bag = world.spawn([Name, "Backpack"]);
  function App() {
    render("App");
    const row = lib.useQuery([Name, Weight], bag);
    return h("text", null, row ? row.join() : "none");
  }
  start(h(App));
  assert.deepEqual(texts(), ["none"]);
  world.insert(bag, Weight, 0.5);
  world.frame();
  assert.deepEqual(texts(), ["Backpack,0.5"]);
  rendered();
  world.insert(bag, Weight, 0.5);
  world.frame();
  assert.deepEqual(rendered(), [], "its items are the same");
});
