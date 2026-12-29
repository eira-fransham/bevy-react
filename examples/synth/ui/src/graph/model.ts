import { Entity, trigger, useQuery, Without, world } from "bevy-react";
import {
  Leaving,
  Module,
  Place,
  SetView,
  Transport,
  SetTransport,
  View,
  Wire,
  type Signal,
  type Socket,
} from "../bevy";
import { type Kind, cardHeight, kind } from "./catalog";

/** Geometry and wiring rules of the patch, whose modules and wires are Bevy's
 *  entities (`graph.rs`). */

export type Vec = readonly [x: number, y: number];

/** The named node a socket renders — what Bevy finds its position by. */
export const socketName = (s: Socket) =>
  `${s.module}:${s.output ? "o" : "i"}${s.port}`;

export const sameSocket = (a: Socket | null, b: Socket | null) =>
  a === b ||
  (!!a &&
    !!b &&
    a.module === b.module &&
    a.output === b.output &&
    a.port === b.port);

export const signalOf = (k: Kind, s: Socket): Signal =>
  (s.output ? kind(k).outputs : kind(k).inputs)[s.port].signal;

/** The modules that aren't on their way out. */
const CARDS = [Entity, Module, Place] as const;
export const useCards = () => useQuery(CARDS, Without(Leaving)).all();
export const allCards = () => world.query(CARDS, Without(Leaving)).all();

export type Box = { x: number; y: number; w: number; h: number };

export const cardBox = (k: Kind, [x, y]: Vec): Box => ({
  x,
  y,
  w: kind(k).width,
  h: cardHeight(k),
});

export function bounds(boxes: Box[]): Box | null {
  if (!boxes.length) return null;
  const x = Math.min(...boxes.map((b) => b.x));
  const y = Math.min(...boxes.map((b) => b.y));
  const w = Math.max(...boxes.map((b) => b.x + b.w)) - x;
  const h = Math.max(...boxes.map((b) => b.y + b.h)) - y;
  return { x, y, w, h };
}

/** The cards that touch a box, by its corners in the graph. */
export function cardsIn(a: Vec, b: Vec): Entity[] {
  const [x0, x1] = [Math.min(a[0], b[0]), Math.max(a[0], b[0])];
  const [y0, y1] = [Math.min(a[1], b[1]), Math.max(a[1], b[1])];
  return allCards()
    .filter(([, module, place]) => {
      const r = cardBox(module.kind, place);
      return r.x <= x1 && r.x + r.w >= x0 && r.y <= y1 && r.y + r.h >= y0;
    })
    .map(([entity]) => entity);
}

/** A window point (logical px) in the graph. */
export function toGraph(x: number, y: number): Vec {
  const { pan, zoom } = world.resource(View);
  return [(x - pan[0]) / zoom, (y - pan[1]) / zoom];
}

export const setView = (x: number, y: number, zoom: number, glide: number) =>
  trigger(SetView, { pan: [x, y], zoom, glide });

export const setTransport = (change: Partial<Transport>) =>
  trigger(SetTransport, { ...world.resource(Transport), ...change });

const GAP_X = 64;
const GAP_Y = 32;

/** Lay modules out left to right by how far each is from a source, each
 *  column ordered by where its inputs come from. */
export function arrange<Id>(
  modules: readonly { id: Id; kind: Kind; y: number }[],
  wires: readonly { from: Id; to: Id }[],
): Map<Id, Vec> {
  const sources = (id: Id) =>
    wires.filter((w) => w.to === id).map((w) => w.from);
  const depth = new Map<Id, number>();
  const walk = (id: Id, seen: Set<Id>): number => {
    const known = depth.get(id);
    if (known !== undefined) return known;
    if (seen.has(id)) return 0;
    seen.add(id);
    const d = Math.max(0, ...sources(id).map((up) => walk(up, seen) + 1));
    depth.set(id, d);
    return d;
  };
  const columns: (typeof modules)[number][][] = [];
  for (const m of modules) (columns[walk(m.id, new Set())] ??= []).push(m);

  const placed = new Map<Id, Vec>();
  let x = 0;
  for (const column of columns.filter(Boolean)) {
    // Barycenter: under the modules that feed it, else where it was.
    const key = (m: (typeof modules)[number]) => {
      const ups = sources(m.id).flatMap((up) => placed.get(up)?.[1] ?? []);
      return ups.length ? ups.reduce((s, v) => s + v, 0) / ups.length : m.y;
    };
    column.sort((a, b) => key(a) - key(b));
    const height = column.reduce(
      (s, m) => s + cardHeight(m.kind) + GAP_Y,
      -GAP_Y,
    );
    let y = -height / 2;
    for (const m of column) {
      placed.set(m.id, [x, y]);
      y += cardHeight(m.kind) + GAP_Y;
    }
    x += Math.max(...column.map((m) => kind(m.kind).width)) + GAP_X;
  }
  return placed;
}

/** Where Arrange puts every card. */
export const arranged = () =>
  arrange(
    allCards().map(([id, { kind }, [, y]]) => ({ id, kind, y })),
    world
      .query(Wire)
      .all()
      .map((w) => ({ from: w.from.module, to: w.to.module })),
  );
