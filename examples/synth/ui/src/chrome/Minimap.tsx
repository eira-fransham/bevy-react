import { useRef } from "react";
import {
  Entity,
  UiSize,
  useQuery,
  useResource,
  With,
  type PointerEventData,
} from "bevy-react";
import { Selected, View, Wire } from "../bevy";
import { CATEGORIES, kind } from "../graph/catalog";
import { bounds, cardBox, setView, useCards } from "../graph/model";
import { C, alpha, glass } from "../theme";

const W = 208;
const H = 132;

/** The whole patch in a corner: press or drag to fly the view there. One
 *  svg in world coordinates — the modules, their wires, the view's outline —
 *  framed by its `viewBox`, so a pan or a zoom changes the frame and the
 *  outline, not every module. */
export function Minimap() {
  const { pan, zoom } = useResource(View);
  const [width, height] = useResource(UiSize);
  const selected = useQuery(Entity, With(Selected)).all();
  const wired = useQuery(Wire).all();
  const cards = useCards().map(([entity, { kind }, place]) => ({
    entity,
    kind,
    box: cardBox(kind, place),
  }));
  const seen = {
    x: -pan[0] / zoom,
    y: -pan[1] / zoom,
    w: width / zoom,
    h: height / zoom,
  };
  const b = bounds(cards.map((c) => c.box)) ?? seen;
  const pad = 80;
  const x0 = Math.min(b.x, seen.x) - pad;
  const y0 = Math.min(b.y, seen.y) - pad;
  const x1 = Math.max(b.x + b.w, seen.x + seen.w) + pad;
  const y1 = Math.max(b.y + b.h, seen.y + seen.h) + pad;
  const s = Math.min(W / (x1 - x0), H / (y1 - y0));
  const ox = (W - (x1 - x0) * s) / 2 - x0 * s;
  const oy = (H - (y1 - y0) * s) / 2 - y0 * s;
  // One map pixel, in world units.
  const px = 1 / s;

  // The scale is frozen while dragging, or the map would slide under the hand.
  const frozen = useRef<{ s: number; ox: number; oy: number } | null>(null);
  const fly = (e: PointerEventData, glide: number) => {
    const m = frozen.current ?? { s, ox, oy };
    const x = (e.x * W - m.ox) / m.s;
    const y = (e.y * H - m.oy) / m.s;
    setView(width / 2 - x * zoom, height / 2 - y * zoom, zoom, glide);
  };

  let wires = "";
  for (const { from, to } of wired) {
    const a = cards.find((c) => c.entity === from.module)?.box;
    const z = cards.find((c) => c.entity === to.module)?.box;
    if (!a || !z) continue;
    const [ax, ay] = [a.x + a.w, a.y + 50];
    const [zx, zy] = [z.x, z.y + 50];
    const mid = Math.round((ax + zx) / 2);
    wires += `M${ax} ${ay}C${mid} ${ay} ${mid} ${zy} ${zx} ${zy}`;
  }

  return (
    <node
      onPointerDown={(e) => {
        frozen.current = { s, ox, oy };
        fly(e, 260);
      }}
      onPointerMove={(e) => fly(e, 0)}
      onPointerUp={() => {
        frozen.current = null;
      }}
      style={{
        ...glass,
        positionType: "absolute",
        right: 14,
        bottom: 14,
        width: W + 2,
        height: H + 2,
        overflowX: "clip",
        overflowY: "clip",
        cursor: "pointer",
      }}
    >
      <svg
        viewBox={`${-ox * px} ${-oy * px} ${W * px} ${H * px}`}
        style={{
          positionType: "absolute",
          left: 0,
          top: 0,
          width: W,
          height: H,
        }}
      >
        <path
          d={wires}
          fill="none"
          stroke={alpha("#ffffff", 0.22)}
          strokeWidth={px}
        />
        {cards.map(({ entity, kind: k, box }) => {
          const color = CATEGORIES[kind(k).category].color;
          return (
            <rect
              key={entity}
              x={box.x}
              y={box.y}
              width={box.w}
              height={box.h}
              // World units: about 2 map px, and it never changes with the
              // frame.
              rx={30}
              fill={alpha(color, selected.includes(entity) ? 0.9 : 0.45)}
            />
          );
        })}
        <rect
          x={seen.x}
          y={seen.y}
          width={seen.w}
          height={seen.h}
          rx={3 * px}
          fill={alpha(C.text, 0.04)}
          stroke={alpha(C.text, 0.55)}
          strokeWidth={px}
        />
      </svg>
    </node>
  );
}
