import { useSyncExternalStore } from "react";
import { trigger, useResource, world } from "bevy-react";
import { ChangeSettings, Settings } from "../../bevy";
import { DEFAULTS } from "./data";

export type SettingValue = number | boolean | string;
type Values = Record<string, SettingValue>;

/** The settings that change nothing but the menu, by row id (`data.ts`): the
 *  others are in Bevy's `Settings`. Kept on `globalThis` so a hot reload
 *  (which re-runs this module) keeps them. */
type Store = {
  values: Values;
  listeners: Set<() => void>;
};

const g = globalThis as { __cyberpunkSettings?: Store };
const store: Store = (g.__cyberpunkSettings ??= {
  values: {},
  listeners: new Set(),
});
// Rows added since the last reload start at their defaults.
store.values = { ...DEFAULTS, ...store.values };

function subscribe(listener: () => void) {
  store.listeners.add(listener);
  return () => store.listeners.delete(listener);
}

/** Every setting, by row id. */
export function useSettings(): Values {
  const shown = useSyncExternalStore(subscribe, () => store.values);
  return { ...shown, ...useResource(Settings) };
}

export function setSettings(values: Values) {
  const settings = world.resource(Settings)!;
  const applied = Object.entries(values).filter(([id]) => id in settings);
  if (applied.length > 0)
    trigger(ChangeSettings, { ...settings, ...Object.fromEntries(applied) });
  store.values = { ...store.values, ...values };
  store.listeners.forEach((l) => l());
}

export function setSetting(id: string, value: SettingValue) {
  setSettings({ [id]: value });
}
