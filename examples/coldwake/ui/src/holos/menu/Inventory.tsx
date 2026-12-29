import { useEffect } from "react";
import { Entity, trigger, useQuery, useResource } from "bevy-react";
import {
  Equip,
  Gun,
  InHand,
  Name,
  Pack,
  Play,
  ShowItem,
  UseSlot,
} from "../../bevy";
import { credits, useGoods } from "../../items";
import { C, F, T } from "../../theme";
import { HoloButton, Rule } from "../shared/kit";
import { ItemIcon, KIND_LABEL } from "../shared/items";

const USABLE = new Set(["health", "stasis", "air", "ammo"]);

/** The suit's inventory: the pack's slots, the selected item up close on
 *  the turntable, and the weapons he carries. */
export function Inventory({
  active,
  selected,
  onSelect,
}: {
  active: boolean;
  selected: number;
  onSelect: (slot: number) => void;
}) {
  const { slots } = useResource(Pack);
  const good = useGoods();
  const item = slots[selected]?.item;
  const used = slots.filter(Boolean).length;

  // The turntable shows the selection while this hologram is up.
  useEffect(() => {
    if (active && item) trigger(ShowItem, item);
  }, [active, item]);

  return (
    <node style={{ flexDirection: "row", gap: 28, flexGrow: 1 }}>
      {/* Four 120 px slots and their gaps take 516 px; the slack keeps a
          fractional surface scale from wrapping the fourth. */}
      <node
        style={{ flexDirection: "column", gap: 14, width: 520, flexShrink: 0 }}
      >
        <node style={{ flexDirection: "row", justifyContent: "spaceBetween" }}>
          <text style={{ ...T.small, letterSpacing: 3 }}>SUIT INVENTORY</text>
          <text style={{ ...T.small, letterSpacing: 2, color: C.cyan }}>
            {`${used} / ${slots.length}`}
          </text>
        </node>
        <node style={{ flexDirection: "row", flexWrap: "wrap", gap: 12 }}>
          {slots.map((s, i) => (
            <button
              key={i}
              onClick={() => {
                onSelect(i);
                trigger(Play, "tick");
              }}
              style={{
                width: 120,
                height: 112,
                alignItems: "center",
                justifyContent: "center",
                border: 1,
                borderColor: i === selected ? C.white : C.clear,
                backgroundColor:
                  i === selected ? "rgba(240, 253, 255, 0.1)" : C.clear,
                cursor: "pointer",
              }}
              hoverStyle={{ backgroundColor: "rgba(127, 227, 255, 0.1)" }}
            >
              {s ? (
                <ItemIcon
                  good={good(s.item)}
                  size={96}
                  count={s.count}
                  lit={i === selected}
                />
              ) : (
                <node
                  style={{
                    width: 96,
                    height: 96,
                    border: 1,
                    borderColor: "rgba(127, 227, 255, 0.12)",
                  }}
                />
              )}
            </button>
          ))}
        </node>
        <Weapons />
      </node>
      <Detail slot={selected} live={active} />
    </node>
  );
}

/** The selected slot up close. */
function Detail({ slot, live }: { slot: number; live: boolean }) {
  const s = useResource(Pack).slots[slot];
  const goods = useGoods();
  if (!s) {
    return (
      <node
        style={{ flexGrow: 1, alignItems: "center", justifyContent: "center" }}
      >
        <text style={{ ...T.label, color: C.cyanDim, letterSpacing: 4 }}>
          EMPTY SLOT
        </text>
      </node>
    );
  }
  const good = goods(s.item);
  return (
    <node style={{ flexGrow: 1, flexDirection: "column", gap: 12 }}>
      <node
        style={{
          flexDirection: "row",
          justifyContent: "spaceBetween",
          alignItems: "end",
        }}
      >
        <text style={{ ...T.header, fontSize: 26, color: C.white }}>
          {good.name.toUpperCase()}
        </text>
        <text style={{ ...T.small, letterSpacing: 3 }}>
          {KIND_LABEL[good.kind]}
        </text>
      </node>
      <Rule />
      <node style={{ flexDirection: "row", gap: 22 }}>
        {/* The `preview` camera renders only while a portal shows it: only
            while this hologram is up. Its pixels change every frame, behind
            the hologram's cached layer: `cache: "never"` re-captures. */}
        <node
          style={{
            width: 340,
            height: 280,
            flexShrink: 0,
            border: 1,
            borderColor: "rgba(127, 227, 255, 0.25)",
            backgroundColor: "rgba(2, 10, 16, 1)",
          }}
        >
          {live && (
            <portal
              target="preview"
              style={{ width: "100%", height: "100%", cache: "never" }}
            />
          )}
        </node>
        <node
          style={{
            flexDirection: "column",
            gap: 14,
            flexGrow: 1,
            flexShrink: 1,
          }}
        >
          <text style={T.body}>{good.text}</text>
          <text
            style={{
              ...T.label,
              fontSize: 17,
              color: C.cyanHi,
              lineBreak: "wordBoundary",
            }}
          >
            {good.effect}
          </text>
          <node style={{ flexDirection: "row", gap: 26 }}>
            <node style={{ flexDirection: "column", gap: 2 }}>
              <text style={{ ...T.small, letterSpacing: 2 }}>CARRIED</text>
              <text style={{ ...T.number, fontSize: 26 }}>
                {String(s.count)}
              </text>
            </node>
            <node style={{ flexDirection: "column", gap: 2 }}>
              <text style={{ ...T.small, letterSpacing: 2 }}>VALUE</text>
              <text style={{ ...T.number, fontSize: 26, color: C.amber }}>
                {credits(good.sellsFor)}
              </text>
            </node>
          </node>
        </node>
      </node>
      <node style={{ flexDirection: "row", gap: 16, margin: { top: 6 } }}>
        <HoloButton
          label="USE"
          wide
          disabled={!USABLE.has(good.kind)}
          onClick={() => trigger(UseSlot, slot)}
        />
      </node>
    </node>
  );
}

/** The weapons he carries: the equipped one marked, the others a click
 *  away; the ones he hasn't bought, dark. */
function Weapons() {
  const guns = useQuery([Entity, Name, Gun]).all();
  const inHand = useResource(InHand);
  return (
    <node style={{ flexDirection: "column", gap: 8, margin: { top: 4 } }}>
      <text style={{ ...T.small, letterSpacing: 3 }}>WEAPONS</text>
      <node style={{ flexDirection: "row", gap: 10 }}>
        {guns.map(([entity, name, { owned, rounds, size, spare }]) => {
          const on = entity === inHand;
          return (
            <button
              key={entity}
              onClick={() => owned && trigger(Equip, entity)}
              style={{
                width: 165,
                flexDirection: "column",
                gap: 2,
                padding: { horizontal: 10, vertical: 7 },
                border: 1,
                borderColor: on
                  ? C.white
                  : owned
                    ? C.cyanLine
                    : "rgba(127, 227, 255, 0.12)",
                backgroundColor: on ? "rgba(240, 253, 255, 0.08)" : C.clear,
                cursor: owned ? "pointer" : "default",
              }}
              hoverStyle={
                owned
                  ? { backgroundColor: "rgba(127, 227, 255, 0.1)" }
                  : undefined
              }
            >
              <text
                style={{
                  fontFamily: F.semibold,
                  fontSize: 16,
                  letterSpacing: 1.5,
                  color: on ? C.white : owned ? C.cyan : C.cyanDeep,
                  lineBreak: "noWrap",
                }}
              >
                {name.toUpperCase()}
              </text>
              <text
                style={{
                  fontFamily: F.regular,
                  fontSize: 13,
                  letterSpacing: 1.5,
                  color: on ? C.green : owned ? C.cyanDim : C.cyanDeep,
                  lineBreak: "noWrap",
                }}
              >
                {!owned
                  ? "NOT OWNED"
                  : `${on ? "EQUIPPED · " : ""}${rounds}/${size} · ${spare}`}
              </text>
            </button>
          );
        })}
      </node>
    </node>
  );
}
