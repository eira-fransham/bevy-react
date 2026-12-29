import { trigger } from "bevy-react";
import { PlaySfx, type Sfx } from "./bevy";

/** Play a UI sound. */
export function sfx(sound: Sfx) {
  trigger(PlaySfx, sound);
}
