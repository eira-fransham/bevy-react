import { useMemo, useRef, useState } from "react";
import {
  Entity,
  trigger,
  useQuery,
  useResource,
  useWorld,
  With,
  world,
  type PointerEventData,
} from "bevy-react";
import {
  Add,
  CloseAddMenu,
  Leaving,
  MenuAt,
  Module,
  Move,
  OpenAddMenu,
  Place,
  Pulled,
  Raise,
  Select,
  Selected,
  View,
} from "../bevy";
import { AddMenu } from "../chrome/AddMenu";
import { useDebug } from "../hooks";
import { alpha } from "../theme";
import { ZoomContext } from "../widgets";
import { HEADER, type Kind, KINDS, ROW, ROWS_PAD, kind } from "./catalog";
import { cardsIn, setView, toGraph, type Vec } from "./model";
import { type CardApi, NodeCard } from "./NodeCard";

/** The node every card is laid out in (`ROOT` in `view.rs`): Bevy owns its
 *  transform, gliding the view toward where it should be. */
export const GRAPH_ROOT = "graph-root";

/** Zoom levels are powers of this, so a zoom lays text out at one of a
 *  bounded set of sizes. */
const ZOOM_STEP = 1.12;
export const zoomLevel = (zoom: number) =>
  Math.max(-11, Math.min(7, Math.round(Math.log(zoom) / Math.log(ZOOM_STEP))));
export const zoomAt = (level: number) => ZOOM_STEP ** level;

type Gesture =
  | { kind: "pan"; from: Vec; view: View; moved: boolean; button: number }
  | { kind: "box"; from: Vec; base: readonly Entity[] }
  | {
      kind: "move";
      from: Vec;
      start: (readonly [Entity, Vec])[];
      moved: boolean;
      press: Entity;
      shift: boolean;
      was: boolean;
    };

const client = (e: PointerEventData): Vec => [e.clientX, e.clientY];
const selection = () => world.query(Entity, With(Selected)).all();

export function Canvas({ gliding }: { gliding: boolean }) {
  const modules = useQuery(Entity, With(Module)).all();
  const zoom = useWorld((world) => world.resource(View).zoom, []);
  const menu = useResource(MenuAt);
  const [lifted, setLifted] = useState<Entity[]>([]);
  const [box, setBox] = useState<{ a: Vec; b: Vec } | null>(null);
  const gesture = useRef<Gesture | null>(null);
  const wheel = useRef(0);

  const startPan = (e: PointerEventData) => {
    gesture.current = {
      kind: "pan",
      from: client(e),
      view: world.resource(View),
      moved: false,
      button: e.button ?? 0,
    };
  };
  /** How far the pointer is from where the gesture began, once it has moved
   *  enough to be a drag. */
  const dragged = (g: Gesture & { moved: boolean }, e: PointerEventData) => {
    const [dx, dy] = [e.clientX - g.from[0], e.clientY - g.from[1]];
    if (!g.moved && Math.hypot(dx, dy) < 3) return null;
    g.moved = true;
    return [dx, dy];
  };
  const pan = (e: PointerEventData) => {
    const g = gesture.current;
    if (g?.kind !== "pan") return;
    const by = dragged(g, e);
    const { pan, zoom } = g.view;
    if (by) setView(pan[0] + by[0], pan[1] + by[1], zoom, 0);
  };

  const api = useMemo<CardApi>(
    () => ({
      press(card, e) {
        if (world.has(Leaving, card)) return;
        trigger(CloseAddMenu);
        if (e.button === 1) return startPan(e);
        if (e.button !== 0) return;
        const selected = selection();
        const was = selected.includes(card);
        const cards = was
          ? selected
          : e.shiftKey
            ? [...selected, card]
            : [card];
        if (!was) trigger(Select, cards);
        trigger(Raise, [...cards.filter((c) => c !== card), card]);
        gesture.current = {
          kind: "move",
          from: client(e),
          start: cards.map((c) => [c, world.get(Place, c)!]),
          moved: false,
          press: card,
          shift: e.shiftKey,
          was,
        };
      },
      drag(e) {
        const g = gesture.current;
        if (g?.kind !== "move") return pan(e);
        const starts = !g.moved;
        const by = dragged(g, e);
        if (!by) return;
        if (starts) setLifted(g.start.map(([card]) => card));
        const { zoom } = world.resource(View);
        trigger(
          Move,
          g.start.map(
            ([card, [x, y]]) =>
              [
                card,
                [Math.round(x + by[0] / zoom), Math.round(y + by[1] / zoom)],
              ] as const,
          ),
        );
      },
      release() {
        const g = gesture.current;
        gesture.current = null;
        if (g?.kind !== "move") return;
        setLifted([]);
        if (g.moved) return;
        // A click: just this card, or Shift toggles it.
        if (!g.shift) trigger(Select, [g.press]);
        else if (g.was)
          trigger(
            Select,
            selection().filter((card) => card !== g.press),
          );
      },
    }),
    // They read the `World` and the gesture, whichever render made them.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [],
  );

  const pick = (k: Kind) => {
    if (!menu) return;
    const [x, y] = toGraph(...menu);
    const module = KINDS[k].start;
    const pull = world.resource(Pulled);
    if (pull) {
      // The socket that takes the wire lands under the drop point.
      const { inputs, outputs, width } = kind(k);
      const ports = pull.from.output ? inputs : outputs;
      const port = Math.max(
        0,
        ports.findIndex((p) => p.signal === pull.signal),
      );
      trigger(Add, {
        module,
        at: [
          pull.from.output ? x + 14 : x - width - 14,
          y - HEADER - ROWS_PAD - ROW * (port + 0.5),
        ],
        plug: [pull.from, port, pull.signal],
      });
    } else {
      trigger(Add, { module, at: [x, y], plug: null });
    }
    trigger(CloseAddMenu);
  };
  useDebug("menu", ([x, y]) => trigger(OpenAddMenu, [+x, +y]));

  return (
    <node
      onPointerDown={(e) => {
        trigger(CloseAddMenu);
        if (e.button === 2) return trigger(OpenAddMenu, client(e));
        if (e.button === 0 && e.shiftKey) {
          gesture.current = {
            kind: "box",
            from: client(e),
            base: selection(),
          };
          return setBox({ a: client(e), b: client(e) });
        }
        startPan(e);
      }}
      onPointerMove={(e) => {
        const g = gesture.current;
        if (g?.kind !== "box") return pan(e);
        setBox({ a: g.from, b: client(e) });
        const hits = cardsIn(toGraph(...g.from), toGraph(...client(e)));
        trigger(Select, [...new Set([...g.base, ...hits])]);
      }}
      onPointerUp={() => {
        const g = gesture.current;
        gesture.current = null;
        setBox(null);
        // A click on bare canvas lets go of the selection.
        if (g?.kind === "pan" && !g.moved && g.button === 0)
          trigger(Select, []);
      }}
      onWheel={(e) => {
        wheel.current += e.deltaMode === "line" ? e.deltaY : e.deltaY / 50;
        const steps = Math.trunc(wheel.current);
        if (!steps) return;
        wheel.current -= steps;
        const to = zoomAt(zoomLevel(world.resource(View).zoom) + steps);
        const [x, y] = toGraph(...client(e));
        setView(e.clientX - x * to, e.clientY - y * to, to, 170);
      }}
      style={{
        positionType: "absolute",
        left: 0,
        top: 0,
        width: "100%",
        height: "100%",
        overflowX: "clip",
        overflowY: "clip",
      }}
    >
      <ZoomContext.Provider value={zoom}>
        <node
          name={GRAPH_ROOT}
          style={{
            positionType: "absolute",
            left: 0,
            top: 0,
            width: 0,
            height: 0,
          }}
        >
          {modules.map((module) => (
            <NodeCard
              key={module}
              entity={module}
              lifted={lifted.includes(module)}
              gliding={gliding}
              api={api}
            />
          ))}
        </node>
      </ZoomContext.Provider>
      {box && (
        <node
          style={{
            positionType: "absolute",
            left: Math.min(box.a[0], box.b[0]),
            top: Math.min(box.a[1], box.b[1]),
            width: Math.abs(box.b[0] - box.a[0]),
            height: Math.abs(box.b[1] - box.a[1]),
            borderRadius: 4,
            border: 1,
            borderColor: alpha("#8fb4ff", 0.7),
            backgroundColor: alpha("#8fb4ff", 0.08),
          }}
        />
      )}
      {menu && <AddMenu at={menu} onPick={pick} />}
    </node>
  );
}
