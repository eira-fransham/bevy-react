import { useEffect, useState } from "react";
import { trigger, useQuery, useResource, world } from "bevy-react";
import {
  Buy,
  Catalog,
  Gun,
  type Item,
  Pack,
  Play,
  Retrieve,
  Sell,
  ShowItem,
  Stow,
} from "../bevy";
import { useDebug } from "../hooks";
import { credits, useCarried, useGoods } from "../items";
import { C, T } from "../theme";
import { Holo, useLive } from "./Holo";
import { HoloButton, Rule, Shell, Tabs } from "./shared/kit";
import { Detail, ItemRow, List } from "./store/parts";

const TABS = [
  { id: "buy", label: "BUY" },
  { id: "sell", label: "SELL" },
  { id: "safe", label: "SAFE" },
] as const;
type Tab = (typeof TABS)[number]["id"];

/** The store kiosk's hologram: buy, sell, and the safe that keeps what the
 *  suit can't carry. Credits up top in amber. */
export function Store() {
  const active = useLive("store");
  const [tab, setTab] = useState<Tab>("buy");
  const [item, setItem] = useState<Item>("smallMedpack");
  const [slot, setSlot] = useState(0);
  const pack = useResource(Pack);

  // The turntable shows what this page is about while he is at the store.
  const shown =
    tab === "buy" ? item : tab === "sell" ? pack.slots[slot]?.item : undefined;
  useEffect(() => {
    if (active && shown) trigger(ShowItem, shown);
  }, [active, shown]);

  const pick = (next: Tab) => {
    if (next === tab) return;
    setTab(next);
    trigger(Play, "tab");
  };
  useDebug("store", (id) => {
    if (TABS.some((t) => t.id === id)) setTab(id as Tab);
  });
  const find = (id: string) => {
    const good = world.resource(Catalog).find((good) => good.item === id);
    if (good) {
      setTab("buy");
      setItem(good.item);
    }
    return good;
  };
  useDebug("select", find);
  useDebug("buy", (id) => {
    const good = find(id);
    if (good) trigger(Buy, good.item);
  });
  useDebug("sell", (n) => {
    const at = Number(n);
    if (!pack.slots[at]) return;
    setTab("sell");
    setSlot(at);
    trigger(Sell, at);
  });

  return (
    <Holo name="store" page={tab} seed={5}>
      <Shell>
        <node style={{ flexDirection: "row", alignItems: "center", gap: 18 }}>
          <node style={{ flexDirection: "column", gap: 3 }}>
            <text style={{ ...T.header, fontSize: 28, letterSpacing: 8 }}>
              STORE
            </text>
            <text style={{ ...T.small, letterSpacing: 2 }}>
              CONCOURSE C · HALDEN SUPPLY TERMINAL 07
            </text>
          </node>
          <node style={{ flexGrow: 1 }} />
          <node style={{ flexDirection: "column", alignItems: "end", gap: 1 }}>
            <text style={{ ...T.small, letterSpacing: 3 }}>CREDITS</text>
            <text style={{ ...T.number, fontSize: 42, color: C.amber }}>
              {credits(pack.credits)}
            </text>
          </node>
        </node>
        <node
          style={{
            flexDirection: "row",
            justifyContent: "spaceBetween",
            alignItems: "center",
            margin: { top: 10 },
          }}
        >
          <Tabs tabs={TABS} active={tab} onPick={pick} />
          <text style={{ ...T.small, letterSpacing: 2 }}>WHEEL · SCROLL</text>
        </node>
        <Rule />
        <node
          style={{
            flexDirection: "row",
            gap: 30,
            flexGrow: 1,
            margin: { top: 16 },
          }}
        >
          {tab === "buy" && (
            <BuyPage item={item} live={active} onItem={setItem} />
          )}
          {tab === "sell" && (
            <SellPage slot={slot} live={active} onSlot={setSlot} />
          )}
          {tab === "safe" && <Safe />}
        </node>
      </Shell>
    </Holo>
  );
}

function BuyPage({
  item,
  live,
  onItem,
}: {
  item: Item;
  live: boolean;
  onItem: (item: Item) => void;
}) {
  const pack = useResource(Pack);
  const guns = useQuery(Gun).all();
  const good = useGoods()(item);
  const carried = useCarried(item);
  const afford = good.price <= pack.credits;
  const owns = (item: Item) => guns.some((g) => g.item === item && g.owned);
  // Just bought: a weapon goes to his hands, not the pack.
  const owned = owns(item);
  // Everything with a price that isn't salvage, and the weapons he doesn't
  // own yet.
  const goods = useResource(Catalog).filter(
    (g) => g.price > 0 && g.kind !== "valuable" && !owns(g.item),
  );
  return (
    <>
      <List>
        {goods.map((g) => (
          <ItemRow
            key={g.item}
            good={g}
            on={g.item === item}
            value={credits(g.price)}
            valueColor={g.price <= pack.credits ? C.amber : C.amberDim}
            onClick={() => {
              onItem(g.item);
              trigger(Play, "tick");
            }}
          />
        ))}
      </List>
      <Detail good={good} live={live}>
        <node style={{ flexDirection: "row", gap: 34 }}>
          <Figure
            label="PRICE"
            value={credits(good.price)}
            color={afford ? C.amber : C.red}
          />
          <Figure label="IN PACK" value={owned ? "OWNED" : String(carried)} />
        </node>
        <node style={{ flexDirection: "row", alignItems: "center", gap: 18 }}>
          {owned ? (
            <text style={{ ...T.small, letterSpacing: 2, color: C.green }}>
              OWNED · Q DRAWS IT
            </text>
          ) : (
            <HoloButton
              label="BUY"
              wide
              tone={C.amber}
              onClick={() => trigger(Buy, item)}
            />
          )}
          {!owned && !afford && (
            <text style={{ ...T.small, letterSpacing: 2, color: C.red }}>
              INSUFFICIENT CREDITS
            </text>
          )}
        </node>
      </Detail>
    </>
  );
}

function SellPage({
  slot,
  live,
  onSlot,
}: {
  slot: number;
  live: boolean;
  onSlot: (slot: number) => void;
}) {
  const { slots } = useResource(Pack);
  const good = useGoods();
  const s = slots[slot];
  return (
    <>
      <List>
        {slots.map((x, i) =>
          x ? (
            <ItemRow
              key={i}
              good={good(x.item)}
              count={x.count}
              on={i === slot}
              value={credits(good(x.item).sellsFor)}
              onClick={() => {
                onSlot(i);
                trigger(Play, "tick");
              }}
            />
          ) : null,
        )}
      </List>
      <Detail good={s ? good(s.item) : undefined} live={live}>
        {s && (
          <>
            <node style={{ flexDirection: "row", gap: 34 }}>
              <Figure
                label="PAYS"
                value={credits(good(s.item).sellsFor)}
                color={C.amber}
              />
              <Figure label="CARRIED" value={String(s.count)} />
            </node>
            <HoloButton
              label="SELL ONE"
              wide
              tone={C.amber}
              onClick={() => trigger(Sell, slot)}
            />
          </>
        )}
      </Detail>
    </>
  );
}

/** The pack and the safe side by side: click a slot to move it across. */
function Safe() {
  const pack = useResource(Pack);
  const good = useGoods();
  const used = pack.slots.filter(Boolean).length;
  return (
    <>
      <node style={{ flexDirection: "column", gap: 10 }}>
        <Heading
          text={`SUIT · ${used} / ${pack.slots.length}`}
          hint="CLICK TO STORE →"
        />
        <List width={590}>
          {pack.slots.map((x, i) =>
            x ? (
              <ItemRow
                key={i}
                good={good(x.item)}
                count={x.count}
                on={false}
                value="›"
                valueColor={C.cyan}
                onClick={() => trigger(Stow, i)}
              />
            ) : null,
          )}
        </List>
      </node>
      <node style={{ flexDirection: "column", gap: 10 }}>
        <Heading
          text={`SAFE · ${pack.safe.length} STACKS`}
          hint="← CLICK TO TAKE"
        />
        <List width={590}>
          {pack.safe.map((x, i) => (
            <ItemRow
              key={x.item}
              good={good(x.item)}
              count={x.count}
              on={false}
              value="‹"
              valueColor={C.cyan}
              onClick={() => trigger(Retrieve, i)}
            />
          ))}
        </List>
      </node>
    </>
  );
}

function Heading({ text, hint }: { text: string; hint: string }) {
  return (
    <node
      style={{
        flexDirection: "row",
        justifyContent: "spaceBetween",
        width: 590,
      }}
    >
      <text style={{ ...T.small, letterSpacing: 3, color: C.cyan }}>
        {text}
      </text>
      <text style={{ ...T.small, letterSpacing: 2 }}>{hint}</text>
    </node>
  );
}

function Figure({
  label,
  value,
  color = C.cyan,
}: {
  label: string;
  value: string;
  color?: string;
}) {
  return (
    <node style={{ flexDirection: "column", gap: 2 }}>
      <text style={{ ...T.small, letterSpacing: 2 }}>{label}</text>
      <text style={{ ...T.number, fontSize: 28, color }}>{value}</text>
    </node>
  );
}
