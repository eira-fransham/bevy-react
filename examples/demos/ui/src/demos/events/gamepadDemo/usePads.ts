// The connected pads with their live button and axis values.

import { useState } from "react";
import { Entity, useMessage, useQuery, With } from "bevy-react";
import {
  Controller,
  GamepadAxisChangedEvent,
  GamepadButtonChangedEvent,
  Name,
  type GamepadAxis,
  type GamepadButton,
} from "@/bevy";

type Inputs = {
  buttons: Record<string, { pressed: boolean; value: number }>;
  axes: Record<string, number>;
};

export type PadState = Inputs & { name: string };

export function inputName(input: GamepadButton | GamepadAxis): string {
  return input.kind === "other" ? `other(${input.value})` : input.kind;
}

const RESTING: Inputs = { buttons: {}, axes: {} };

export function usePads(): (readonly [Entity, PadState])[] {
  const pads = useQuery([Entity, Name], With(Controller)).all();
  const [inputs, setInputs] = useState(new Map<Entity, Inputs>());
  const update = (pad: Entity, change: (inputs: Inputs) => Inputs) =>
    setInputs((all) => new Map(all).set(pad, change(all.get(pad) ?? RESTING)));

  useMessage(GamepadButtonChangedEvent, ({ entity, button, state, value }) =>
    update(entity, (pad) => ({
      ...pad,
      buttons: {
        ...pad.buttons,
        [inputName(button)]: { pressed: state === "pressed", value },
      },
    })),
  );
  useMessage(GamepadAxisChangedEvent, ({ entity, axis, value }) =>
    update(entity, (pad) => ({
      ...pad,
      axes: { ...pad.axes, [inputName(axis)]: value },
    })),
  );

  return pads.map(([entity, name]) => [
    entity,
    { name, ...(inputs.get(entity) ?? RESTING) },
  ]);
}
