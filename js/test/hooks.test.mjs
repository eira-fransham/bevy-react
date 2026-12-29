// The hooks that read the World: which components render when it changes.
//
// Run: npm test -w bevy-react

import { after, test } from "node:test";
import assert from "node:assert/strict";
import { cleanUp, errors, newApp } from "./ecs-app.mjs";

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
        lib.useWorld((world) => world.getResource(Paused), []),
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
  const Name = lib.component("test::Name");
  const App = () =>
    h("text", null, `${lib.useSingle([lib.Entity, Name])?.join()}`);
  start(h(App));
  assert.deepEqual(texts(), ["undefined"]);
  const one = world.spawn([Name, "Backpack"]);
  world.frame();
  assert.deepEqual(texts(), [`${one},Backpack`]);
  world.insert(one, Name, "Pouch");
  world.frame();
  assert.deepEqual(texts(), [`${one},Pouch`]);
  const other = world.spawn([Name, "Satchel"]);
  world.frame();
  assert.deepEqual(texts(), ["undefined"]);
  world.despawn(one);
  world.frame();
  assert.deepEqual(texts(), [`${other},Satchel`]);
});

test("a query's get needs all of its components", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Name = lib.component("test::Name");
  const Weight = lib.component("test::Weight");
  const Locked = lib.component("test::Locked");
  const bag = world.spawn([Name, "Backpack"]);
  function App() {
    render("App");
    const row = lib.useQuery([Name, Weight], lib.Without(Locked)).get(bag);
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
  world.insert(bag, Locked, true);
  world.frame();
  assert.deepEqual(texts(), ["none"], "it no longer passes the filter");
});

test("a query of entities ignores their values, and one of values doesn't", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Name = lib.component("test::Name");
  const Locked = lib.component("test::Locked");
  function Count() {
    render("Count");
    const open = lib.useQuery(lib.Entity, lib.With(Name), lib.Without(Locked));
    return h("text", null, `${open.all().length}`);
  }
  function Names() {
    render("Names");
    return h("text", null, lib.useQuery(Name).all().join());
  }
  const first = world.spawn([Name, "Backpack"]);
  start(h("node", null, h(Count), h(Names)));
  assert.deepEqual(texts(), ["1", "Backpack"]);
  rendered();

  world.insert(first, Name, "Pouch");
  world.frame();
  assert.deepEqual(rendered(), ["Names"]);
  world.insert(first, Locked, true);
  world.frame();
  assert.deepEqual(rendered(), ["Count"]);
  world.spawn([Name, "Satchel"]);
  world.frame();
  assert.deepEqual(texts(), ["1", "Pouch,Satchel"]);
});

test("a query is a new object only when what was read has changed", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Name = lib.component("test::Name");
  const Other = lib.component("test::Other");
  const bags = ["Backpack", "Satchel"].map((name) =>
    world.spawn([Name, name], [Other, 0]),
  );
  const rows = [];
  function App() {
    lib.useComponent(Other, bags[0]);
    const names = lib.useQuery([lib.Entity, Name]);
    const longest = lib.useMemo(() => {
      render("memo");
      rows.push(names.all());
      return Math.max(...names.all().map(([, name]) => name.length));
    }, [names]);
    return h("text", null, `${longest}`);
  }
  start(h(App));
  assert.deepEqual(rendered(), ["memo"]);
  world.insert(bags[0], Other, 1);
  world.frame();
  assert.deepEqual(rendered(), [], "something else changed");
  // Still followed, though the last render didn't read it.
  world.insert(bags[1], Name, "Messenger bag");
  world.frame();
  assert.deepEqual(rendered(), ["memo"]);
  assert.deepEqual(texts(), ["13"]);
  assert.equal(rows.length, 2);
});

test("a handler reads through a query what is true now", async () => {
  const { lib, h, world, start, click, texts } = await tracking();
  const Name = lib.component("test::Name");
  const bag = world.spawn([Name, "Backpack"]);
  const Rename = lib.event("test::Rename");
  world.observe(Rename, (name) => world.insert(bag, Name, name));
  const seen = [];
  function App() {
    const names = lib.useQuery(Name);
    lib.useMessage(lib.message("test::Note"), () => seen.push(names.get(bag)));
    const onClick = () => {
      lib.trigger(Rename, "Pouch");
      lib.write(lib.message("test::Note"), 1);
    };
    return h("node", { onClick }, h("text", null, names.get(bag)));
  }
  start(h(App));
  click();
  assert.deepEqual(seen, ["Pouch"], "before it renders");
  assert.deepEqual(texts(), ["Pouch"]);
});

test("world.query works in useWorld", async () => {
  const { lib, h, world, start, texts, render, rendered } = await tracking();
  const Name = lib.component("test::Name");
  const bag = world.spawn([Name, "Backpack"]);
  world.spawn([Name, "Satchel"]);
  function App() {
    render("App");
    const rows = lib.useWorld(
      (world) =>
        world
          .query([Name])
          .all()
          .filter(([name]) => name.startsWith("S")),
      [],
    );
    return h("text", null, rows.join());
  }
  start(h(App));
  assert.deepEqual(texts(), ["Satchel"]);
  rendered();
  world.insert(bag, Name, "Pouch");
  world.frame();
  assert.deepEqual(rendered(), [], "the rows are equal");
});

test("a missing resource throws, and says which", async () => {
  const { lib, h, start } = await tracking();
  const Paused = lib.resource("test::Paused");
  const App = () => h("text", null, `${lib.useResource(Paused)}`);
  const seen = await errors(() => start(h(App)));
  assert.match(seen.join(), /no resource test::Paused/);
});

test("useMessage gets each message once, while it is mounted", async () => {
  const { lib, h, world, start, texts } = await tracking();
  const Opened = lib.message("test::Opened");
  const Shown = lib.resource("test::Shown");
  world.insertResource(Shown, true);
  world.write(Opened, "too early");
  function Doors() {
    const [doors, setDoors] = lib.useState([]);
    lib.useMessage(Opened, (door) => setDoors((all) => [...all, door]));
    return h("text", null, doors.join());
  }
  start(h(() => (lib.useResource(Shown) ? h(Doors) : null)));
  world.write(Opened, "north");
  world.write(Opened, "south");
  world.frame();
  assert.deepEqual(texts(), ["north,south"]);
  world.frame();
  assert.deepEqual(texts(), ["north,south"]);
  world.write(Opened, "east");
  world.frame();
  assert.deepEqual(texts(), ["north,south,east"]);
  world.insertResource(Shown, false);
  world.frame();
  assert.equal(world.watching, 1, "only the resource");
});

test("a failing message handler leaves the others alone", async () => {
  const { lib, h, world, start } = await tracking();
  const Opened = lib.message("test::Opened");
  const seen = [];
  function App() {
    lib.useMessage(Opened, () => {
      throw new Error("mine");
    });
    lib.useMessage(Opened, (door) => seen.push(door));
    return null;
  }
  start(h(App));
  world.write(Opened, "north");
  const logged = await errors(() => world.frame());
  assert.match(logged.join(), /test::Opened.*mine/);
  assert.deepEqual(seen, ["north"]);
});
