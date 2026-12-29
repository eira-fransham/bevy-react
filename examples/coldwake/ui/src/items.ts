import { useResource } from "bevy-react";
import { Catalog, type Good, type Item, Pack } from "./bevy";

/** Looks an item up in the store's catalog. */
export function useGoods(): (item: Item) => Good {
  const catalog = useResource(Catalog);
  return (item) => catalog.find((good) => good.item === item)!;
}

/** How many of `item` the pack holds. */
export function useCarried(item: Item): number {
  const { slots } = useResource(Pack);
  return slots.reduce((n, s) => (s?.item === item ? n + s.count : n), 0);
}

/** `14250` → `"14,250"`. */
export function credits(n: number): string {
  return String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}
