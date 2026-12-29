import { memo, type ReactNode, useEffect, useRef } from "react";
import {
  Entity,
  interpolate,
  trigger,
  useComponent,
  useHas,
  useQuery,
  useResource,
  useSharedValue,
  withDelay,
  withSequence,
  withSpring,
  withTiming,
  world,
  type BevyStyle,
  type Gradient,
  type PointerEventData,
} from "bevy-react";
import {
  Entrance,
  Gone,
  Leaving,
  Module,
  OpenAddMenu,
  Place,
  Plug,
  Pulled,
  Selected,
  SetPulled,
  Stack,
  Turn,
  Unplug,
  Wire,
  type Signal,
  type Socket,
} from "../bevy";
import { BODIES } from "../bodies";
import type { BodyProps } from "../bodies/kit";
import { C, SIGNAL, alpha, r } from "../theme";
import { Led, useLive } from "../widgets";
import {
  BODY_PAD,
  CATEGORIES,
  HEADER,
  type Kind,
  ROW,
  ROWS_PAD,
  cardHeight,
  kind,
} from "./catalog";
import { cardsIn, sameSocket, socketName, toGraph } from "./model";

/** What the canvas does with a drag of a card. One stable object, so the
 *  memoized cards never re-render for a new callback. */
export type CardApi = {
  press(card: Entity, e: PointerEventData): void;
  drag(e: PointerEventData): void;
  release(): void;
};

const RADIUS = 12;

export const NodeCard = memo(function NodeCard({
  entity,
  lifted,
  gliding,
  api,
}: {
  entity: Entity;
  /** Being dragged. */
  lifted: boolean;
  /** Gliding to an arranged position. */
  gliding: boolean;
  api: CardApi;
}) {
  const [module, [x, y], stack] = useQuery([Module, Place, Stack]).get(entity)!;
  const entrance = useComponent(Entrance, entity) ?? 0;
  const selected = useHas(Selected, entity);
  const leaving = useHas(Leaving, entity);
  const wired = useQuery(Wire)
    .all()
    .some((w) => w.from.module === entity || w.to.module === entity);
  const def = kind(module.kind);
  const color = CATEGORIES[def.category].color;
  const { spin, steps } = useLive();

  // Pop in (staggered by `Entrance`), shrink away when deleted.
  const appear = useSharedValue(0);
  useEffect(() => {
    appear.value = withDelay(
      entrance,
      withSpring(1, { stiffness: 240, damping: 16 }),
    );
  }, [appear, entrance]);
  useEffect(() => {
    if (leaving) {
      appear.value = withTiming(0, {
        duration: 180,
        easing: "easeIn",
        onComplete: () => trigger(Gone, entity),
      });
    }
  }, [appear, leaving, entity]);

  // Lifted while dragged, leaning into the motion and springing back.
  const lift = useSharedValue(0);
  const tilt = useSharedValue(0);
  useEffect(() => {
    lift.value = withSpring(lifted ? 1 : 0, { stiffness: 380, damping: 22 });
  }, [lift, lifted]);
  const lastX = useRef(x);
  useEffect(() => {
    const dx = x - lastX.current;
    lastX.current = x;
    if (!lifted || dx === 0) return;
    const lean = Math.max(-7, Math.min(7, dx * 0.35));
    tilt.value = withSequence(
      withTiming(lean, { duration: 90, easing: "easeOut" }),
      withSpring(0, { stiffness: 150, damping: 8 }),
    );
  }, [tilt, x, lifted]);

  const ring: Gradient = {
    type: "conic",
    start: { animated: spin },
    stops: [
      { color },
      { color: alpha(color, 0.12), angle: 90 },
      { color: "#ffffff", angle: 180 },
      { color: alpha(color, 0.12), angle: 270 },
      { color, angle: 360 },
    ],
  };
  const drop = {
    color: "rgba(0, 0, 0, 0.55)",
    yOffset: r(lifted ? 22 : 10),
    blurRadius: r(lifted ? 40 : 24),
  };
  const rows = Math.max(def.inputs.length, def.outputs.length);
  // The body that takes this kind of module.
  const Body = BODIES[module.kind] as (p: BodyProps<Kind>) => ReactNode;
  const set: BodyProps<Kind>["set"] = (knobs) =>
    trigger(Turn, { entity, module: { ...module, ...knobs } as Module });

  return (
    <node
      style={{
        positionType: "absolute",
        left: r(x),
        top: r(y),
        width: r(def.width),
        height: r(cardHeight(module.kind)),
        zIndex: stack,
        transform: {
          scale: { animated: interpolate(appear, [0, 1, 2], [0.02, 1, 2]) },
        },
        transition: gliding
          ? { layout: { stiffness: 110, damping: 16 } }
          : undefined,
      }}
    >
      <node
        onPointerDown={(e) => api.press(entity, e)}
        onPointerMove={api.drag}
        onPointerUp={api.release}
        style={{
          flexGrow: 1,
          flexDirection: "column",
          borderRadius: r(RADIUS),
          border: r(1.5),
          borderColor: selected ? "transparent" : C.edge,
          borderGradient: selected ? ring : undefined,
          backgroundGradient: {
            type: "linear",
            angle: 180,
            // See-through: the wires run under the cards.
            stops: [
              { color: alpha("#181d2b", 0.72) },
              { color: alpha("#11151f", 0.8) },
            ],
          },
          boxShadow: selected
            ? [
                {
                  color: alpha(color, 0.32),
                  blurRadius: r(26),
                  spreadRadius: r(1),
                },
                drop,
              ]
            : drop,
          transform: {
            scale: { animated: interpolate(lift, [0, 1, 2], [1, 1.035, 1.07]) },
            rotate: { animated: tilt },
          },
          cursor: lifted ? "grabbing" : "grab",
        }}
      >
        {/* The cursor light (`spotlight.rs`, all in Bevy): the border catches
            it, the surface takes a soft wash. First: under the content. */}
        <node
          style={{
            positionType: "absolute",
            left: r(-1.5),
            top: r(-1.5),
            right: r(-1.5),
            bottom: r(-1.5),
            borderRadius: r(RADIUS),
            spotlight: { color, edge: 1.5, wash: 0.12 },
          }}
        />
        <node
          style={{
            height: r(HEADER),
            flexDirection: "row",
            alignItems: "center",
            gap: r(8),
            padding: { horizontal: r(12) },
            borderRadius: `${r(RADIUS - 1.5)} ${r(RADIUS - 1.5)} 0 0`,
            backgroundGradient: {
              type: "linear",
              angle: 90,
              stops: [
                { color: alpha(color, 0.3) },
                { color: alpha(color, 0.03) },
              ],
            },
          }}
        >
          <Icon d={def.icon} color={color} size={r(16)} />
          <text
            style={{
              flexGrow: 1,
              fontSize: r(12),
              fontWeight: "semibold",
              letterSpacing: r(0.5),
              color: C.text,
            }}
          >
            {def.title.toUpperCase()}
          </text>
          <Led
            color={color}
            level={(j) => (wired && j % 2 === 0 ? 1 : 0)}
            size={6}
          />
        </node>
        <node style={{ height: r(1), backgroundColor: C.edge }} />
        {rows > 0 && (
          <node
            style={{
              flexDirection: "column",
              padding: { vertical: r(ROWS_PAD) },
            }}
          >
            {Array.from({ length: rows }, (_, i) => (
              <node
                key={i}
                style={{
                  height: r(ROW),
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "spaceBetween",
                }}
              >
                {[def.inputs[i], def.outputs[i]].map((p, k) => {
                  const output = k === 1;
                  return p ? (
                    <SocketRow
                      key={k}
                      at={{ module: entity, output, port: i }}
                      name={p.name}
                      signal={p.signal}
                    />
                  ) : (
                    <node key={k} />
                  );
                })}
              </node>
            ))}
          </node>
        )}
        <node
          style={{
            height: r(def.body),
            flexDirection: "column",
            padding: { horizontal: r(BODY_PAD) },
          }}
        >
          <Body module={module} set={set} color={color} steps={steps} />
        </node>
      </node>
    </node>
  );
});

/** How a socket looks while a wire is being pulled. */
type Look = "idle" | "open" | "shut" | "target";

/** A socket and its name. Pull a wire out of it, or drop one on it. */
function SocketRow({
  at,
  name,
  signal,
}: {
  at: Socket;
  name: string;
  signal: Signal;
}) {
  const input = !at.output;
  const color = SIGNAL[signal];
  const wired = useQuery(Wire)
    .all()
    .some((w) => sameSocket(at.output ? w.from : w.to, at));
  const pull = useResource(Pulled);
  const fits =
    !!pull &&
    pull.from.output !== at.output &&
    pull.from.module !== at.module &&
    pull.signal === signal;
  const look: Look = !pull
    ? "idle"
    : sameSocket(at, pull.to) || sameSocket(at, pull.from)
      ? "target"
      : fits
        ? "open"
        : "shut";

  const down = (e: PointerEventData) => {
    if (e.button !== 0) return;
    // A wired input lets go of its wire: the hand takes it from there.
    const held =
      input &&
      world
        .query([Entity, Wire])
        .all()
        .find(([, wire]) => sameSocket(wire.to, at));
    if (held) trigger(Unplug, held[0]);
    const from = held ? held[1].from : at;
    trigger(SetPulled, { from, to: null, at: null, signal });
  };
  const enter = () => {
    const pull = world.resource(Pulled);
    if (pull && !pull.at && fits) trigger(SetPulled, { ...pull, to: at });
  };
  const leave = () => {
    const pull = world.resource(Pulled);
    if (pull && !pull.at && sameSocket(pull.to, at))
      trigger(SetPulled, { ...pull, to: null });
  };
  const up = (e: PointerEventData) => {
    const pull = world.resource(Pulled);
    if (!pull) return;
    const p = toGraph(e.clientX, e.clientY);
    if (pull.to) {
      trigger(Plug, { a: pull.from, b: pull.to, signal });
      trigger(SetPulled, null);
    } else if (cardsIn(p, p).length) {
      trigger(SetPulled, null);
    } else {
      // Dropped on bare canvas: offer the modules that would fit.
      const drop = [e.clientX, e.clientY] as const;
      trigger(SetPulled, { ...pull, at: drop });
      trigger(OpenAddMenu, drop);
    }
  };

  const { spin } = useLive();
  const scale = { idle: 1, open: 1.1, shut: 0.8, target: 1.6 }[look];
  // Sockets that would take the pulled wire breathe, all in step.
  const breath = interpolate(
    spin,
    [0, 45, 90, 135, 180, 225, 270, 315, 360],
    [1, 1.3, 1, 1.3, 1, 1.3, 1, 1.3, 1],
  );
  const dim = look === "shut" ? 0.25 : 1;
  const hit: BevyStyle = {
    positionType: "absolute",
    left: input ? r(-12.75) : undefined,
    right: input ? undefined : r(-12.75),
    top: r(0),
    width: r(24),
    height: r(24),
    alignItems: "center",
    justifyContent: "center",
    transform: { scale },
    transition: { transform: { stiffness: 420, damping: 20 } },
    cursor: "crosshair",
  };
  return (
    <node
      style={{
        flexDirection: input ? "row" : "rowReverse",
        alignItems: "center",
        height: r(ROW),
        padding: { left: r(input ? 14 : 0), right: r(input ? 0 : 14) },
      }}
    >
      <node
        name={socketName(at)}
        onPointerDown={down}
        onPointerUp={up}
        onPointerEnter={enter}
        onPointerLeave={leave}
        style={hit}
        hoverStyle={
          look === "idle" ? { transform: { scale: 1.35 } } : undefined
        }
      >
        <node
          style={{
            width: r(12),
            height: r(12),
            borderRadius: "50%",
            border: r(2),
            borderColor: color,
            backgroundColor: wired || look === "target" ? color : C.cardDeep,
            boxShadow:
              look === "open" || look === "target"
                ? {
                    color: alpha(color, 0.75),
                    blurRadius: r(10),
                    spreadRadius: r(1),
                  }
                : undefined,
            opacity: dim,
            transform: { scale: look === "open" ? { animated: breath } : 1 },
            transition: { opacity: { duration: 160 } },
          }}
        />
      </node>
      <text
        style={{
          fontSize: r(10),
          color: look === "shut" ? C.faint : C.dim,
          letterSpacing: r(0.3),
        }}
      >
        {name}
      </text>
    </node>
  );
}

/** A catalog icon; `size` is a length (`r(16)` inside the graph). */
export function Icon({
  d,
  color,
  size,
}: {
  d: string;
  color: string;
  size: number | string;
}) {
  return (
    <svg viewBox="0 0 24 24" style={{ width: size, height: size }}>
      <path
        d={d}
        fill="none"
        stroke={color}
        strokeWidth={2}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
