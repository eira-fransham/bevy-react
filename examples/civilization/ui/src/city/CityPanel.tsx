import {
  Entity,
  trigger,
  useComponent,
  useQuery,
  useRelated,
  useResource,
} from "bevy-react";
import {
  Built,
  City,
  CityOf,
  Civ,
  Item,
  Make,
  Production,
  Select,
  Turn,
  Yields,
} from "../bevy";
import { growth, plural, turnsLeft } from "../game";
import { useSlideIn } from "../hooks";
import {
  C,
  Fonts,
  OWNS_POINTER,
  YIELDS,
  caps,
  fmt,
  panel,
  signed,
  tone,
} from "../theme";
import { Icon, type IconName } from "../ui/Icon";
import { Bar, CloseButton, Header, Medallion } from "../ui/kit";

const WIDTH = 360;

/** The city screen, down the left side: its yields from the tiles it
 *  works, its growth, what it is building and what it could build next. */
export function CityPanel({ city }: { city: Entity }) {
  const row = useQuery([City, Yields]).get(city);
  const civ = useComponent(Civ, useRelated(CityOf, city));
  const turn = useResource(Turn);
  const enter = useSlideIn(-80, 0);
  if (!row || !civ) return null;
  const [{ name, capital, population, housing, tiles }, yields] = row;
  const surplus = yields.food - population * 2;
  const amenities = 2 + (capital ? 2 : 0);
  const unhappy = Math.ceil(population / 2);
  const grown = growth(turn, population);
  return (
    <node
      style={{
        ...panel,
        ...enter,
        positionType: "absolute",
        left: 12,
        top: 44,
        bottom: 12,
        width: WIDTH,
        flexDirection: "column",
      }}
      hoverStyle={OWNS_POINTER}
    >
      <node
        style={{
          flexDirection: "row",
          alignItems: "center",
          gap: 12,
          padding: { horizontal: 12, vertical: 10 },
          borderRadius: { top: 3, right: 3 },
          backgroundGradient: {
            type: "linear",
            angle: 180,
            stops: [
              { color: tone(civ.color, 0.9) },
              { color: tone(civ.color, 0.35) },
            ],
          },
          border: { bottom: 1 },
          borderColor: C.gold,
        }}
      >
        <Medallion
          size={48}
          inner={C.slate}
          outer={C.ink}
          progress={grown}
          ring={C.food}
        >
          <text style={{ fontSize: 17, fontWeight: "bold", color: C.text }}>
            {`${population}`}
          </text>
        </Medallion>
        <node style={{ flexDirection: "column", flexGrow: 1, gap: 1 }}>
          <node style={{ flexDirection: "row", alignItems: "center", gap: 6 }}>
            {capital && <Icon name="star" size={15} color={C.goldHi} />}
            <text
              style={{
                fontFamily: Fonts.display,
                fontWeight: "bold",
                fontSize: 21,
                letterSpacing: 1.5,
                color: "#ffffff",
                textShadow: {
                  color: "rgba(0, 0, 0, 0.6)",
                  offsetX: 0,
                  offsetY: 1,
                },
              }}
            >
              {name.toUpperCase()}
            </text>
          </node>
          <text style={{ fontSize: 12, color: tone(civ.color, 1.6) }}>
            {capital ? `Capital of ${civ.name}` : civ.name}
          </text>
        </node>
        <CloseButton onClick={() => trigger(Select, null)} />
      </node>

      <node
        style={{
          flexDirection: "row",
          justifyContent: "spaceBetween",
          padding: { horizontal: 16, vertical: 12 },
          backgroundColor: "rgba(0, 0, 0, 0.25)",
        }}
      >
        {YIELDS.map((y) => (
          <node
            key={y.key}
            style={{ flexDirection: "column", alignItems: "center", gap: 3 }}
          >
            <Icon name={y.key} size={20} color={y.color} />
            <text style={{ fontSize: 14, fontWeight: "bold", color: y.color }}>
              {signed(y.key === "food" ? surplus : yields[y.key])}
            </text>
          </node>
        ))}
      </node>

      <node style={{ flexDirection: "column", gap: 9, padding: 14 }}>
        <Stat
          icon="food"
          color={C.food}
          label="Growth"
          value={plural(Math.max(1, Math.ceil((1 - grown) * 12)), "turn")}
          fill={grown}
        />
        <Stat
          icon="housing"
          color="#7ec8c0"
          label="Housing"
          value={`${population} / ${housing}`}
          fill={population / housing}
        />
        <Stat
          icon="amenities"
          color={amenities >= unhappy ? C.good : C.bad}
          label="Amenities"
          value={`${amenities} / ${unhappy}`}
          fill={Math.min(1, amenities / unhappy)}
        />
        <Stat
          icon="map"
          color={C.muted}
          label="Territory"
          value={`${tiles} tiles`}
        />
      </node>

      <Works city={city} civ={civ} rate={yields.production} />
    </node>
  );
}

function Stat({
  icon,
  color,
  label,
  value,
  fill,
}: {
  icon: IconName;
  color: string;
  label: string;
  value: string;
  fill?: number;
}) {
  return (
    <node style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
      <Icon name={icon} size={16} color={color} />
      <text style={{ width: 82, fontSize: 12, color: C.text }}>{label}</text>
      <node style={{ flexGrow: 1 }}>
        {fill !== undefined && <Bar value={fill} width={150} color={color} />}
      </node>
      <text style={{ fontSize: 12, fontWeight: "semibold", color: C.text }}>
        {value}
      </text>
    </node>
  );
}

const KINDS = {
  district: "Districts",
  building: "Buildings",
  unit: "Units",
};

/** What a city of the player's is making, has made, and could make next. */
function Works({
  city,
  civ,
  rate,
}: {
  city: Entity;
  civ: Civ;
  /** Its production per turn. */
  rate: number;
}) {
  const works = useQuery([Production, Built]).get(city);
  const items = useQuery([Entity, Item]);
  if (!works) {
    return (
      <node style={{ padding: 14 }}>
        <text style={{ fontSize: 12, color: C.muted }}>
          {`A city of ${civ.name}. Its works are hidden from you.`}
        </text>
      </node>
    );
  }
  const [now, built] = works;
  const [, current] = items.get(now.item)!;
  const choices = items.all().filter(([item]) => !built.includes(item));
  return (
    <node
      style={{
        flexDirection: "column",
        flexGrow: 1,
        flexShrink: 1,
        minHeight: 0,
      }}
    >
      <node
        style={{ padding: { horizontal: 14 }, flexDirection: "column", gap: 8 }}
      >
        <Header color={C.production}>Producing</Header>
        <node style={{ flexDirection: "row", alignItems: "center", gap: 10 }}>
          <Medallion
            size={46}
            progress={now.progress / current.cost}
            ring={C.production}
          >
            <Icon name={current.icon} size={20} color={C.production} />
          </Medallion>
          <node style={{ flexDirection: "column", gap: 2, flexGrow: 1 }}>
            <text
              style={{ fontSize: 14, fontWeight: "semibold", color: C.text }}
            >
              {current.name}
            </text>
            <text style={{ fontSize: 12, color: C.production }}>
              {`${plural(turnsLeft(current.cost, now.progress, rate), "turn")} · ${fmt(now.progress)}/${current.cost}`}
            </text>
          </node>
        </node>
        {built.length > 0 && (
          <node style={{ flexDirection: "row", flexWrap: "wrap", gap: 5 }}>
            {built.map((id) => {
              const [, { name, icon }] = items.get(id)!;
              return (
                <node
                  key={id}
                  style={{
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 4,
                    padding: { horizontal: 7, vertical: 3 },
                    borderRadius: 10,
                    backgroundColor: "rgba(255, 255, 255, 0.06)",
                  }}
                >
                  <Icon name={icon} size={11} color={C.muted} />
                  <text style={{ fontSize: 11, color: C.muted }}>{name}</text>
                </node>
              );
            })}
          </node>
        )}
        <Header>Choose production</Header>
      </node>
      <node
        style={{
          flexGrow: 1,
          flexShrink: 1,
          minHeight: 0,
          overflowY: "scroll",
          flexDirection: "column",
          padding: { horizontal: 10, bottom: 10 },
          scrollbar: {
            thickness: 6,
            position: "float",
            thumb: { backgroundColor: C.goldLo, borderRadius: 3 },
          },
        }}
      >
        {Object.entries(KINDS).map(([kind, title]) => (
          <node
            key={kind}
            style={{ flexDirection: "column", gap: 4, margin: { top: 8 } }}
          >
            <text style={{ ...caps, color: C.muted, margin: { left: 4 } }}>
              {title}
            </text>
            {choices
              .filter(([, it]) => it.kind === kind)
              .map(([item, it]) => (
                <Choice
                  key={item}
                  it={it}
                  turns={turnsLeft(it.cost, 0, rate)}
                  active={item === now.item}
                  onClick={() => trigger(Make, { city, item })}
                />
              ))}
          </node>
        ))}
      </node>
    </node>
  );
}

function Choice({
  it,
  turns,
  active,
  onClick,
}: {
  it: Item;
  turns: number;
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      onClick={onClick}
      style={{
        flexDirection: "row",
        alignItems: "center",
        gap: 10,
        padding: { horizontal: 8, vertical: 6 },
        borderRadius: 3,
        border: 1,
        borderColor: active ? C.production : "rgba(255, 255, 255, 0.06)",
        backgroundColor: active
          ? "rgba(240, 155, 61, 0.16)"
          : "rgba(255, 255, 255, 0.03)",
      }}
      hoverStyle={{
        backgroundColor: "rgba(95, 191, 244, 0.14)",
        borderColor: C.slateHi,
      }}
    >
      <node
        style={{
          width: 30,
          height: 30,
          borderRadius: 15,
          alignItems: "center",
          justifyContent: "center",
          backgroundColor: C.ink,
          border: 1,
          borderColor: C.goldLo,
        }}
      >
        <Icon name={it.icon} size={16} color={C.goldHi} />
      </node>
      <node style={{ flexDirection: "column", flexGrow: 1, gap: 1 }}>
        <text style={{ fontSize: 13, fontWeight: "semibold", color: C.text }}>
          {it.name}
        </text>
        <text style={{ fontSize: 11, color: C.muted }}>{it.effect}</text>
      </node>
      <node style={{ flexDirection: "column", alignItems: "flexEnd", gap: 1 }}>
        <node style={{ flexDirection: "row", alignItems: "center", gap: 3 }}>
          <Icon name="production" size={11} color={C.production} />
          <text
            style={{ fontSize: 12, color: C.production }}
          >{`${it.cost}`}</text>
        </node>
        <text style={{ fontSize: 11, color: C.muted }}>
          {plural(turns, "turn")}
        </text>
      </node>
    </button>
  );
}
