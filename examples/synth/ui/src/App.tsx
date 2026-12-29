import { useEffect, useMemo, useRef, useState } from "react";
import {
  Entity,
  KeyDown,
  trigger,
  UiSize,
  useMessage,
  useResource,
  useSharedValue,
  With,
  withRepeat,
  withTiming,
  world,
} from "bevy-react";
import {
  Add,
  CloseAddMenu,
  Delete,
  DriveLights,
  Duplicate,
  Load,
  MenuAt,
  Module,
  Move,
  Name,
  OpenAddMenu,
  Select,
  Selected,
  Transport,
  View,
} from "./bevy";
import { Minimap } from "./chrome/Minimap";
import { PALETTE_W, Palette } from "./chrome/Palette";
import { Hints, TopBar } from "./chrome/TopBar";
import { Canvas } from "./graph/Canvas";
import { type Kind, KINDS, cardHeight } from "./graph/catalog";
import {
  allCards,
  arranged,
  type Box,
  bounds,
  cardBox,
  setTransport,
  setView,
  toGraph,
} from "./graph/model";
import { PRESETS } from "./graph/presets";
import { useDebug } from "./hooks";
import { LiveContext } from "./widgets";

/** Where the graph shows: right of the palette, under the top bar. */
const INSET = { left: PALETTE_W + 28, top: 84, right: 24, bottom: 60 };

/** The middle and the size of that, in the window. */
function stage() {
  const [width, height] = world.resource(UiSize);
  const w = width - INSET.left - INSET.right;
  const h = height - INSET.top - INSET.bottom;
  return { x: INSET.left + w / 2, y: INSET.top + h / 2, w, h };
}

/** A glide to a view that shows `boxes` whole, at most at zoom 1. It is
 *  worked out now, to start at any time: a timer can't read the `World`. */
function framing(boxes: Box[], glide: number) {
  const b = bounds(boxes);
  if (!b) return () => {};
  const { x, y, w, h } = stage();
  // On a 1/64 grid (the wheel's steps snap back onto powers of 1.12).
  const zoom = Math.min(1, Math.floor(Math.min(w / b.w, h / b.h) * 64) / 64);
  const [px, py] = [x - (b.x + b.w / 2) * zoom, y - (b.y + b.h / 2) * zoom];
  return () => setView(px, py, zoom, glide);
}

const fit = () =>
  framing(
    allCards().map(([, module, place]) => cardBox(module.kind, place)),
    520,
  )();

/** Add a module with its corner at a window point. */
const add = (k: Kind, x: number, y: number) =>
  trigger(Add, { module: KINDS[k].start, at: toGraph(x, y), plug: null });

export function App() {
  const [preset, setPreset] = useState(0);
  const [gliding, setGliding] = useState(false);
  const [width] = useResource(UiSize);

  // The transport: eighth notes, two bars round. Bevy drives it from where
  // the sound is (`synth/mod.rs`), so every light shows what plays.
  const steps = useSharedValue(0);
  const spin = useSharedValue(0);
  // Stable between renders: every card and scope reads it.
  const live = useMemo(() => ({ steps, spin }), [steps, spin]);
  useEffect(() => trigger(DriveLights, { value: steps.id }), [steps]);
  useEffect(() => {
    spin.value = withRepeat(withTiming(360, { duration: 4000 }));
  }, [spin]);

  // A preset: the old patch shrinks away, the new one pops in at its tempo.
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const load = (i: number) => {
    clearTimeout(timer.current);
    const { bpm, patch, boxes } = PRESETS[i];
    const old = allCards().map(([entity]) => entity);
    const frame = framing(boxes, 650);
    trigger(Delete, old);
    setTransport({ bpm });
    setPreset(i);
    timer.current = setTimeout(
      () => {
        trigger(Load, patch);
        frame();
      },
      old.length ? 240 : 0,
    );
  };
  useEffect(() => {
    // Once the window size is known. After a hot reload the patch is there.
    if (width && !allCards().length) load(0);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [width > 0]);

  const arrange = () => {
    const to = [...arranged()];
    const frame = framing(
      to.map(([card, at]) => cardBox(world.get(Module, card)!.kind, at)),
      700,
    );
    setGliding(true);
    // A frame later, so the cards hold `transition: { layout }` before
    // their rects change.
    setTimeout(() => {
      trigger(Move, to);
      frame();
    }, 40);
    setTimeout(() => setGliding(false), 1400);
  };

  // Mid-view, each click a little further along so they don't stack.
  const nudge = useRef(0);
  const addMid = (k: Kind) => {
    const n = (nudge.current++ % 6) * 26;
    const { x, y } = stage();
    const { zoom } = world.resource(View);
    add(
      k,
      x - (KINDS[k].width / 2) * zoom + n,
      y - (cardHeight(k) / 2) * zoom + n,
    );
  };

  // Shortcuts. The Add menu takes the keyboard while it is open.
  useMessage(KeyDown, (e) => {
    if (e.repeat) return;
    const menu = world.resource(MenuAt);
    if (e.key === "Escape") trigger(CloseAddMenu);
    if (menu) return;
    const ctrl = e.ctrlKey || e.metaKey;
    if (ctrl && e.code === "KeyA")
      trigger(
        Select,
        allCards().map(([card]) => card),
      );
    else if (ctrl && e.code === "KeyD") trigger(Duplicate);
    else if (ctrl) return;
    else if (e.code === "KeyA" && e.shiftKey) trigger(OpenAddMenu, null);
    else if (e.code === "Space")
      setTransport({ playing: !world.resource(Transport).playing });
    else if (e.code === "KeyF") fit();
    else if (e.code === "KeyL") arrange();
    else if (["Delete", "Backspace", "KeyX"].includes(e.code))
      trigger(Delete, world.query(Entity, With(Selected)).all());
    else if (e.code === "Escape") trigger(Select, []);
  });

  // `--shoot` verbs (see shoot.rs).
  useDebug("preset", ([i]) => load(+i));
  useDebug("play", () => setTransport({ playing: true }));
  useDebug("pause", () => setTransport({ playing: false }));
  useDebug("fit", fit);
  useDebug("arrange", arrange);
  useDebug("add", ([k, x, y]) => add(k as Kind, +x, +y));
  useDebug("view", ([x, y, zoom]) => setView(+x, +y, +zoom, 400));
  useDebug("select", (names) => {
    const cards = world.query([Entity, Name], With(Module)).all();
    trigger(
      Select,
      cards.filter(([, name]) => names.includes(name)).map(([card]) => card),
    );
  });

  return (
    <LiveContext.Provider value={live}>
      <node style={{ width: "100%", height: "100%" }}>
        <Canvas gliding={gliding} />
        <Palette onAdd={addMid} onDrop={(k, x, y) => add(k, x - 20, y - 18)} />
        <TopBar
          presets={PRESETS}
          preset={preset}
          onPreset={load}
          onArrange={arrange}
          onFit={fit}
        />
        <Minimap />
        <Hints />
      </node>
    </LiveContext.Provider>
  );
}
