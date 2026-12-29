import { useEffect, useState } from "react";
import { Entity, trigger, useQuery, useResource, world } from "bevy-react";
import { Log, Objective, Pack, Play, ReadLog, Suit } from "../bevy";
import { useDebug } from "../hooks";
import { credits, useCarried } from "../items";
import { OBJECTIVES } from "../objectives";
import { C, F, T } from "../theme";
import { Holo, useLive } from "./Holo";
import { Inventory } from "./menu/Inventory";
import { Logs } from "./menu/Logs";
import { MapTab } from "./menu/MapTab";
import { Objectives } from "./menu/Objectives";
import { Bar, Rule, Shell, Tabs } from "./shared/kit";

const TABS = [
  { id: "inventory", label: "INVENTORY" },
  { id: "map", label: "MAP" },
  { id: "objectives", label: "OBJECTIVES" },
  { id: "logs", label: "LOGS" },
] as const;
type Tab = (typeof TABS)[number]["id"];

/** How long an audio log's transmission plays. */
const PLAY_MS = 4200;

/** The suit's RIG menu, projected in front of the engineer while Tab has it
 *  up: his vitals and credits, then four pages — the inventory, the deck
 *  map, the objective chain and the logs. A click switches pages, each
 *  change sweeping a scan line across the hologram. */
export function Menu() {
  const active = useLive("menu");
  const [tab, setTab] = useState<Tab>("inventory");
  const [slot, setSlot] = useState(0);
  const logs = useQuery([Entity, Log]);
  const [log, setLog] = useState(() => logs.all()[0][0]);
  const [playing, setPlaying] = useState(false);

  const pick = (next: Tab) => {
    if (next === tab) return;
    setTab(next);
    trigger(Play, "tab");
  };
  const openLog = (entity: Entity) => {
    setLog(entity);
    setPlaying(false);
    trigger(ReadLog, entity);
    trigger(Play, "tick");
  };
  const startPlaying = () => {
    setPlaying(true);
    trigger(Play, "log");
  };

  useEffect(() => {
    if (!playing) return;
    const t = setTimeout(() => setPlaying(false), PLAY_MS);
    return () => clearTimeout(t);
  }, [playing]);

  useDebug("tab", (id) => {
    if (TABS.some((t) => t.id === id)) setTab(id as Tab);
  });
  useDebug("select", (item) => {
    const at = world.resource(Pack).slots.findIndex((s) => s?.item === item);
    if (at >= 0) {
      setTab("inventory");
      setSlot(at);
    }
  });
  useDebug("log", (n) => {
    const found = logs.all()[Number(n)];
    if (!found) return;
    const [entity, { audio }] = found;
    setTab("logs");
    openLog(entity);
    if (audio) startPlaying();
  });

  return (
    <Holo name="menu" page={tab} seed={3}>
      <Shell>
        <Header />
        <node
          style={{
            flexDirection: "row",
            justifyContent: "spaceBetween",
            alignItems: "center",
            margin: { top: 12 },
          }}
        >
          <Tabs tabs={TABS} active={tab} onPick={pick} />
          <text style={{ ...T.small, letterSpacing: 2 }}>TAB · CLOSE</text>
        </node>
        <Rule />
        <node style={{ flexGrow: 1, margin: { top: 16, bottom: 12 } }}>
          {tab === "inventory" && (
            <Inventory active={active} selected={slot} onSelect={setSlot} />
          )}
          {tab === "map" && <MapTab active={active} />}
          {tab === "objectives" && <Objectives />}
          {tab === "logs" && (
            <Logs
              selected={log}
              playing={playing}
              onSelect={openLog}
              onPlay={startPlaying}
            />
          )}
        </node>
        <Rule />
        <Footer />
      </Shell>
    </Holo>
  );
}

/** Who and how: the suit, its vitals and stasis, credits, power cells. */
function Header() {
  const suit = useResource(Suit);
  const pack = useResource(Pack);
  const cells = useCarried("powerCell");
  const vitals =
    suit.health > 0.4 ? C.cyan : suit.health > 0.2 ? C.amber : C.red;
  return (
    <node style={{ flexDirection: "row", alignItems: "center", gap: 40 }}>
      <node style={{ flexDirection: "column", gap: 3 }}>
        <text style={{ ...T.header, fontSize: 26, letterSpacing: 6 }}>RIG</text>
        <text style={{ ...T.small, letterSpacing: 2 }}>
          {"T. OKAFOR · HALDEN ICE & ORE"}
        </text>
      </node>
      <Gauge label="VITALS" value={suit.health} color={vitals} />
      <Gauge label="STASIS" value={suit.stasis} color={C.cyan} />
      <node style={{ flexGrow: 1 }} />
      <node style={{ flexDirection: "column", alignItems: "end", gap: 1 }}>
        <text style={{ ...T.small, letterSpacing: 2 }}>POWER CELLS</text>
        <text style={{ ...T.number, fontSize: 24, color: C.green }}>
          {String(cells)}
        </text>
      </node>
      <node style={{ flexDirection: "column", alignItems: "end", gap: 1 }}>
        <text style={{ ...T.small, letterSpacing: 2 }}>CREDITS</text>
        <text style={{ ...T.number, fontSize: 30, color: C.amber }}>
          {credits(pack.credits)}
        </text>
      </node>
    </node>
  );
}

function Gauge({
  label,
  value,
  color,
}: {
  label: string;
  value: number;
  color: string;
}) {
  return (
    <node style={{ flexDirection: "column", gap: 6 }}>
      <node style={{ flexDirection: "row", justifyContent: "spaceBetween" }}>
        <text style={{ ...T.small, letterSpacing: 2 }}>{label}</text>
        <text style={{ fontFamily: F.semibold, fontSize: 14, color }}>
          {`${Math.round(value * 100)}%`}
        </text>
      </node>
      <Bar value={value} color={color} width={200} />
    </node>
  );
}

/** The current objective, always in view. */
function Footer() {
  const current = OBJECTIVES[useResource(Objective).step];
  return (
    <node
      style={{
        flexDirection: "row",
        alignItems: "center",
        gap: 16,
        margin: { top: 10 },
      }}
    >
      <text style={{ ...T.small, letterSpacing: 3, color: C.amber }}>
        OBJECTIVE
      </text>
      <text style={{ ...T.label, fontSize: 18, color: C.white }}>
        {current.title}
      </text>
      <text
        style={{ ...T.body, fontSize: 16, color: C.cyanDim, flexShrink: 1 }}
      >
        {current.text}
      </text>
    </node>
  );
}
