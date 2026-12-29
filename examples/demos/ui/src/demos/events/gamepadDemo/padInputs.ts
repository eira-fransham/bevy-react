// What a pad's buttons and axes are at.

import type { Gamepad, GamepadAxis, GamepadButton } from "@/bevy";

export function inputName(input: GamepadButton | GamepadAxis): string {
  return input.kind === "other" ? `other(${input.value})` : input.kind;
}

export const isPressed = (pad: Gamepad, button: string) =>
  pad.digital.pressed.some((pressed) => pressed.kind === button);

/** How far a button is pressed, `0..1`, or where an axis is, `-1..1`. */
export const valueOf = (pad: Gamepad, kind: "button" | "axis", name: string) =>
  pad.analog.axisData.find(
    ([input]) => input.kind === kind && input.value.kind === name,
  )?.[1] ?? 0;
