import { Entity, useQuery, useSingle, With } from "bevy-react";
import { Cities, City, Civ, History, Player, Yields } from "./bevy";
import { C } from "./theme";
import type { IconName } from "./ui/Icon";

export type Metric = keyof History;

export const METRICS: {
  key: Metric;
  name: string;
  unit: string;
  color: string;
  icon: IconName;
}[] = [
  {
    key: "score",
    name: "Score",
    unit: "points",
    color: C.goldHi,
    icon: "trophy",
  },
  {
    key: "science",
    name: "Science",
    unit: "per turn",
    color: C.science,
    icon: "science",
  },
  {
    key: "culture",
    name: "Culture",
    unit: "per turn",
    color: C.culture,
    icon: "culture",
  },
  { key: "gold", name: "Gold", unit: "per turn", color: C.coin, icon: "gold" },
  {
    key: "faith",
    name: "Faith",
    unit: "per turn",
    color: C.faith,
    icon: "faith",
  },
  {
    key: "military",
    name: "Military",
    unit: "strength",
    color: C.bad,
    icon: "strength",
  },
  {
    key: "population",
    name: "Population",
    unit: "citizens",
    color: C.food,
    icon: "person",
  },
];

/** The player's civilization, which is there before the interface is. */
export const usePlayer = () => useSingle(Entity, With(Player))!;

/** A civilization, with its cities added up. */
export interface Empire extends Civ {
  entity: Entity;
  isPlayer: boolean;
  history: History;
  /** How many cities it has. */
  cities: number;
  population: number;
  tiles: number;
  yields: Yields;
}

/** Every civilization, the player's first. */
export function useEmpires(): Empire[] {
  const player = usePlayer();
  const civs = useQuery([Entity, Civ, History, Cities]).all();
  const cities = useQuery([City, Yields]);
  const empires = civs.map(([entity, civ, history, own]) => {
    const rows = own.map((city) => cities.get(city)!);
    return {
      ...civ,
      entity,
      history,
      isPlayer: entity === player,
      cities: own.length,
      ...sumCities(rows),
    };
  });
  return empires.sort((a, b) => Number(b.isPlayer) - Number(a.isPlayer));
}

export function sumCities(rows: (readonly [City, Yields])[]) {
  const sum = (of: (city: City, yields: Yields) => number) =>
    rows.reduce((n, [city, yields]) => n + of(city, yields), 0);
  return {
    population: sum((city) => city.population),
    tiles: sum((city) => city.tiles),
    yields: {
      food: sum((_, y) => y.food),
      production: sum((_, y) => y.production),
      gold: sum((_, y) => y.gold),
      science: sum((_, y) => y.science),
      culture: sum((_, y) => y.culture),
      faith: sum((_, y) => y.faith),
    },
  };
}

/** How near a city is to its next citizen, 0..1. Growth is pretend: it creeps
 *  on with the turns. */
export const growth = (turn: number, population: number) =>
  ((turn * 7 + population * 13) % 20) / 20;

/** The calendar: forty years a turn at first, fewer as history speeds up. */
export function year(turn: number) {
  let y = -4000;
  let left = turn;
  for (const [turns, span] of [
    [75, 40],
    [60, 25],
    [50, 20],
    [80, 10],
    [Infinity, 5],
  ]) {
    const n = Math.min(left, turns);
    y += n * span;
    left -= n;
    if (left <= 0) break;
  }
  return y < 0 ? `${-y} BC` : `${y} AD`;
}

export const plural = (n: number, word: string) =>
  `${n} ${word}${n === 1 ? "" : "s"}`;

/** Turns until `cost` at `rate` per turn, from `banked`. */
export const turnsLeft = (cost: number, banked: number, rate: number) =>
  Math.max(1, Math.ceil((cost - banked) / Math.max(0.1, rate)));
