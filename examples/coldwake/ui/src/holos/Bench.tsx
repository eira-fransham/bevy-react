import { useState } from "react";
import { Entity, trigger, useQuery } from "bevy-react";
import { Circuit, Gear, Gun, Install, Name, Play } from "../bevy";
import { useDebug } from "../hooks";
import { useCarried } from "../items";
import { C, F, T } from "../theme";
import { CircuitBoard, KIND_COLOR, legend, statNames } from "./bench/Circuit";
import { Holo } from "./Holo";
import { Corners, Rule, Shell, Tabs } from "./shared/kit";

/** The upgrade bench: pick a weapon or the suit, power circuit
 *  nodes with power cells (one each, next to a powered node), watch the
 *  stats move. Hovering a node previews what it would do. */
export function Bench() {
  const bench = useQuery([Entity, Name, Gear, Circuit]);
  const guns = useQuery(Gun);
  const cells = useCarried("powerCell");
  const [picked, setPicked] = useState(() => bench.all()[0][0]);
  const [hover, setHover] = useState<number | null>(null);
  const [, name, gear, circuit] = bench.get(picked)!;
  const locked = bench
    .all()
    .map(([entity]) => entity)
    .filter((entity) => guns.get(entity)?.owned === false);

  const pick = (next: Entity) => {
    if (next === picked) return;
    setPicked(next);
    setHover(null);
    trigger(Play, "tab");
  };
  const install = (node: number) => trigger(Install, { entity: picked, node });
  const find = (id: string) => circuit.nodes.findIndex((n) => n.id === id);
  useDebug("bench", (id) => {
    const next = bench.all().find(([, , gear]) => gear === id)?.[0];
    if (next && !locked.includes(next)) setPicked(next);
  });
  useDebug("install", (id) => install(find(id)));
  useDebug("hover", (id) => setHover(id ? find(id) : null));

  return (
    <Holo name="bench" page={gear} seed={7}>
      <Shell>
        <node style={{ flexDirection: "row", alignItems: "center", gap: 18 }}>
          <node style={{ flexDirection: "column", gap: 3 }}>
            <text style={{ ...T.header, fontSize: 28, letterSpacing: 6 }}>
              UPGRADE BENCH
            </text>
            <text style={{ ...T.small, letterSpacing: 2 }}>
              HALDEN TOOLWORKS · CIRCUIT BENCH C-2
            </text>
          </node>
          <node style={{ flexGrow: 1 }} />
          <node style={{ flexDirection: "column", alignItems: "end", gap: 1 }}>
            <text style={{ ...T.small, letterSpacing: 3 }}>POWER CELLS</text>
            <text
              style={{
                ...T.number,
                fontSize: 42,
                color: cells > 0 ? C.green : C.red,
              }}
            >
              {String(cells)}
            </text>
          </node>
        </node>
        <node style={{ margin: { top: 10 } }}>
          <Tabs
            tabs={bench
              .all()
              .map(([id, name]) => ({ id, label: name.toUpperCase() }))}
            active={picked}
            onPick={pick}
            disabled={locked}
          />
        </node>
        <Rule />
        <node
          style={{
            flexDirection: "row",
            gap: 26,
            flexGrow: 1,
            margin: { top: 18 },
          }}
        >
          <node
            style={{
              padding: 4,
              flexShrink: 0,
              border: 1,
              borderColor: "rgba(127, 227, 255, 0.25)",
              backgroundColor: "rgba(2, 12, 20, 0.5)",
            }}
          >
            <Corners size={22} width={2} />
            <CircuitBoard
              gear={gear}
              nodes={circuit.nodes}
              hover={hover}
              onHover={setHover}
              onInstall={install}
            />
          </node>
          <Figures
            gear={gear}
            name={name}
            circuit={circuit}
            hover={hover}
            cells={cells}
          />
        </node>
        <node style={{ flexDirection: "row", gap: 24, margin: { top: 12 } }}>
          {legend(gear).map(({ kind, name }) => (
            <node
              key={kind}
              style={{ flexDirection: "row", alignItems: "center", gap: 8 }}
            >
              <node
                style={{
                  width: 12,
                  height: 12,
                  borderRadius: 6,
                  border: 2,
                  borderColor: KIND_COLOR[kind],
                }}
              />
              <text style={{ ...T.small, letterSpacing: 2 }}>{name}</text>
            </node>
          ))}
        </node>
      </Shell>
    </Holo>
  );
}

/** How a stat reads: the RIG's armor in %, times in seconds. */
function format(gear: Gear, stat: "damage" | "capacity" | "reload", v: number) {
  if (gear === "rig") return stat === "damage" ? `${v}%` : `${v} S`;
  return stat === "reload" ? `${v.toFixed(2)} S` : String(v);
}

/** The gear's stats now, and — over a node power can reach — what it
 *  would make them. */
function Figures({
  gear,
  name,
  circuit,
  hover,
  cells,
}: {
  gear: Gear;
  name: string;
  circuit: Circuit;
  hover: number | null;
  cells: number;
}) {
  const now = circuit.stats;
  const node = hover === null ? undefined : circuit.nodes[hover];
  const then = node?.gives ?? now;
  const names = statNames(gear);
  const rows = (["damage", "capacity", "reload"] as const).map((stat) => ({
    stat,
    name: names[stat],
    now: now[stat],
    then: then[stat],
  }));
  const state = !node
    ? null
    : node.powered
      ? { text: "POWERED", color: C.green }
      : node.gives
        ? { text: "1 POWER CELL TO POWER", color: cells > 0 ? C.amber : C.red }
        : { text: "NO POWER REACHES IT", color: C.cyanDim };
  return (
    <node style={{ flexDirection: "column", gap: 16, flexGrow: 1 }}>
      <text style={{ ...T.small, letterSpacing: 3 }}>
        {gear === "rig" ? "RIG MK-II" : name.toUpperCase()}
      </text>
      {rows.map((r) => (
        <node key={r.stat} style={{ flexDirection: "column", gap: 4 }}>
          <text style={{ ...T.small, letterSpacing: 2 }}>{r.name}</text>
          <node style={{ flexDirection: "row", alignItems: "center", gap: 14 }}>
            <text style={{ ...T.number, fontSize: 30 }}>
              {format(gear, r.stat, r.now)}
            </text>
            {r.then !== r.now && (
              <text style={{ ...T.number, fontSize: 22, color: C.green }}>
                {`› ${format(gear, r.stat, r.then)}`}
              </text>
            )}
          </node>
        </node>
      ))}
      <node style={{ flexDirection: "column", gap: 4 }}>
        <text style={{ ...T.small, letterSpacing: 2 }}>{names.special}</text>
        <text
          style={{
            fontFamily: F.semibold,
            fontSize: 20,
            letterSpacing: 2,
            color: then.special ? C.green : C.cyanDeep,
          }}
        >
          {now.special ? "ACTIVE" : then.special ? "› ACTIVE" : "LOCKED"}
        </text>
      </node>
      <node style={{ flexGrow: 1 }} />
      <Rule />
      {node && state ? (
        <node style={{ flexDirection: "column", gap: 3 }}>
          <text style={{ ...T.label, color: KIND_COLOR[node.kind] }}>
            {names[node.kind]}
          </text>
          <text style={{ ...T.small, letterSpacing: 2, color: state.color }}>
            {state.text}
          </text>
        </node>
      ) : (
        <text style={{ ...T.small, letterSpacing: 2 }}>
          POWER A NODE NEXT TO A POWERED ONE · 1 CELL EACH
        </text>
      )}
    </node>
  );
}
