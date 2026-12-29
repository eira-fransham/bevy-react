import {
  Entity,
  trigger,
  useComponent,
  useQuery,
  useResource,
  useSingle,
  With,
  Without,
  type AnchorScaling,
} from "bevy-react";
import {
  City,
  CityOf,
  Civ,
  HoveredTile,
  Item,
  Production,
  Select,
  Selected,
  Turn,
  UnitKind,
  UnitOf,
  Unseen,
  Yields,
} from "../bevy";
import { growth, turnsLeft } from "../game";
import { C, Fonts, YIELDS, fmt, panel, tone } from "../theme";
import { Icon } from "../ui/Icon";
import { conic, radial } from "../ui/kit";
import { UNITS } from "./UnitPanel";

const ANCHOR_SCALING: AnchorScaling = {
  baseDistance: 20,
  factor: 1.1,
  min: 0.7,
  max: 1,
};

/** The city banners and unit flags: screen-space React pinned to points of
 *  the 3D map with `<anchor>`, following it as the camera moves. */
export function Banners() {
  const cities = useQuery(Entity, With(City)).all();
  const units = useQuery(Entity, With(UnitKind), Without(Unseen)).all();
  return (
    <>
      {cities.map((city) => (
        <CityBanner key={city} city={city} />
      ))}
      {units.map((unit) => (
        <UnitFlag key={unit} unit={unit} />
      ))}
    </>
  );
}

function CityBanner({ city }: { city: Entity }) {
  const row = useQuery([City, Yields, CityOf]).get(city);
  const civs = useQuery(Civ);
  const items = useQuery(Item);
  const producing = useComponent(Production, city);
  const turn = useResource(Turn);
  const selected = useResource(Selected) === city;
  if (!row) return null;
  const [{ name, capital, population }, yields, owner] = row;
  const { color } = civs.get(owner)!;
  const it = producing && items.get(producing.item);
  return (
    <anchor
      entity={city}
      style={{ flexDirection: "row", alignItems: "center", height: 42 }}
      scale={ANCHOR_SCALING}
    >
      <node
        style={{
          width: 46,
          height: 46,
          borderRadius: 23,
          padding: 4,
          margin: { right: -12 },
          backgroundGradient: conic(growth(turn, population), C.food),
          zIndex: 1,
        }}
      >
        <node
          style={{
            flexGrow: 1,
            borderRadius: 19,
            alignItems: "center",
            justifyContent: "center",
            backgroundColor: C.ink,
          }}
        >
          <text style={{ fontSize: 20, fontWeight: "bold", color: C.text }}>
            {`${population}`}
          </text>
        </node>
      </node>
      <button
        onClick={() => trigger(Select, city)}
        style={{
          height: 36,
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
          padding: { left: 21, right: it ? 21 : 15 },
          borderRadius: 4,
          border: 1,
          borderColor: selected ? C.goldHi : tone(color, 1.45),
          backgroundGradient: {
            type: "linear",
            angle: 180,
            stops: [{ color: tone(color, 1.05) }, { color: tone(color, 0.55) }],
          },
          boxShadow: selected
            ? { color: "rgba(246, 228, 168, 0.7)", blurRadius: 15 }
            : { color: "rgba(0, 0, 0, 0.55)", blurRadius: 9, yOffset: 3 },
        }}
        hoverStyle={{ borderColor: C.goldHi }}
      >
        {capital && <Icon name="star" size={18} color={C.goldHi} />}
        <text
          style={{
            fontFamily: Fonts.display,
            fontWeight: "bold",
            fontSize: 18,
            letterSpacing: 1.5,
            color: "#ffffff",
            textShadow: { color: "rgba(0, 0, 0, 0.7)", offsetX: 0, offsetY: 1 },
          }}
        >
          {name.toUpperCase()}
        </text>
      </button>
      {it && (
        <node
          style={{
            flexDirection: "column",
            alignItems: "center",
            margin: { left: -12 },
          }}
        >
          <node
            style={{
              width: 42,
              height: 42,
              borderRadius: 21,
              padding: 4,
              backgroundGradient: conic(
                producing.progress / it.cost,
                C.production,
              ),
            }}
          >
            <node
              style={{
                flexGrow: 1,
                borderRadius: 17,
                alignItems: "center",
                justifyContent: "center",
                backgroundColor: C.ink,
              }}
            >
              <Icon name={it.icon} size={20} color={C.production} />
            </node>
          </node>
          <node
            style={{
              positionType: "absolute",
              top: 42,
              padding: { horizontal: 6 },
              borderRadius: 4,
              backgroundColor: "rgba(6, 13, 21, 0.85)",
            }}
          >
            <text style={{ fontSize: 15, color: C.production }}>
              {`${turnsLeft(it.cost, producing.progress, yields.production)}`}
            </text>
          </node>
        </node>
      )}
    </anchor>
  );
}

function UnitFlag({ unit }: { unit: Entity }) {
  const row = useQuery([UnitKind, UnitOf]).get(unit);
  const civs = useQuery(Civ);
  const selected = useResource(Selected) === unit;
  if (!row) return null;
  const [kind, owner] = row;
  const { color } = civs.get(owner)!;
  return (
    <anchor entity={unit} offset={[0, 1.0, 0]} scale={ANCHOR_SCALING}>
      <button
        onClick={() => trigger(Select, unit)}
        style={{
          width: 42,
          height: 42,
          borderRadius: 21,
          alignItems: "center",
          justifyContent: "center",
          border: 3,
          borderColor: selected ? C.goldHi : "rgba(255, 255, 255, 0.75)",
          backgroundGradient: radial(tone(color, 1.2), tone(color, 0.45)),
          boxShadow: {
            color: "rgba(0, 0, 0, 0.55)",
            blurRadius: 8,
            yOffset: 3,
          },
        }}
        hoverStyle={{ transform: { scale: 1.12 } }}
      >
        <Icon name={UNITS[kind].icon} size={22} color="#ffffff" />
      </button>
    </anchor>
  );
}

/** The hovered tile's terrain and yields, pinned beside it: Bevy puts a ring
 *  on the tile under the pointer, which knows what is there. */
export function TileTooltip() {
  const hovered = useSingle([Entity, HoveredTile]);
  const cities = useQuery([City, CityOf]);
  const civs = useQuery(Civ);
  const units = useQuery(UnitKind);
  if (!hovered) return null;
  const [ring, tile] = hovered;
  const [city, owner] = (tile.city !== null && cities.get(tile.city)) || [];
  const civ = owner !== undefined ? civs.get(owner) : undefined;
  const unit = tile.unit !== null ? units.get(tile.unit) : undefined;
  const yields = YIELDS.filter((y) => tile.yields[y.key] > 0);
  return (
    <anchor entity={ring} style={{ width: 2, height: 2, globalZIndex: 1 }}>
      <node
        style={{
          ...panel,
          positionType: "absolute",
          left: 34,
          bottom: 18,
          padding: { horizontal: 12, vertical: 9 },
          flexDirection: "column",
          gap: 5,
          backgroundGradient: undefined,
          backgroundColor: C.navy,
        }}
      >
        {!tile.explored ? (
          <text
            style={{
              fontSize: 13,
              fontWeight: "semibold",
              color: C.muted,
              lineBreak: "noWrap",
            }}
          >
            Unexplored lands
          </text>
        ) : (
          <>
            <text
              style={{
                fontSize: 13,
                fontWeight: "semibold",
                color: C.goldHi,
                lineBreak: "noWrap",
              }}
            >
              {tile.name}
            </text>
            {!tile.passable ? (
              <text style={{ fontSize: 12, color: C.muted }}>Impassable</text>
            ) : (
              <node style={{ flexDirection: "row", gap: 10 }}>
                {yields.map((y) => (
                  <node
                    key={y.key}
                    style={{
                      flexDirection: "row",
                      alignItems: "center",
                      gap: 3,
                    }}
                  >
                    <Icon name={y.key} size={14} color={y.color} />
                    <text
                      style={{
                        fontSize: 12,
                        fontWeight: "semibold",
                        color: y.color,
                      }}
                    >
                      {fmt(tile.yields[y.key])}
                    </text>
                  </node>
                ))}
                {tile.farm && (
                  <text style={{ fontSize: 12, color: C.muted }}>Farm</text>
                )}
              </node>
            )}
            {civ && city && (
              <text
                style={{
                  fontSize: 12,
                  color: civ.color,
                  lineBreak: "noWrap",
                }}
              >
                {`${civ.name} · ${city.name}`}
              </text>
            )}
            {unit && (
              <text style={{ fontSize: 12, color: C.text }}>
                {UNITS[unit].name}
              </text>
            )}
          </>
        )}
      </node>
    </anchor>
  );
}
