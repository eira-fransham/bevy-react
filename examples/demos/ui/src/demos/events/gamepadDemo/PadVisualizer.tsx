// The detected-controllers strip: one box per connected pad, laid out as a
// wrapping horizontal row, each with a live canvas-drawn schematic. Falls
// back to a single "No controllers detected" box.

import { useMemo } from "react";
import { Entity, Option, useQuery, With } from "bevy-react";
import { BevyStyle } from "bevy-react/jsx";
import { Gamepad, Name } from "@/bevy";
import { Colors, FontSizes } from "@/theme";
import { makePadPainter, PAD_CANVAS_H, PAD_CANVAS_W } from "./padPainter";

export function PadVisualizer() {
  const pads = useQuery(Entity, With(Gamepad)).all();
  return (
    <node style={{ flexDirection: "row", flexWrap: "wrap", gap: 16 }}>
      {pads.length === 0 ? (
        <node style={boxStyle}>
          <text style={{ fontSize: FontSizes.sm, color: Colors.textDim }}>
            No controllers detected
          </text>
        </node>
      ) : (
        pads.map((pad, i) => <PadBox key={pad} number={i + 1} entity={pad} />)
      )}
    </node>
  );
}

function PadBox({ number, entity }: { number: number; entity: Entity }) {
  const [pad, name] = useQuery([Gamepad, Option(Name)]).get(entity)!;
  const draw = useMemo(() => makePadPainter(pad), [pad]);
  return (
    <node style={boxStyle}>
      <text
        style={{
          fontSize: FontSizes.sm,
          fontWeight: "semibold",
          color: Colors.text,
        }}
      >
        {`#${number} ${name ?? "Gamepad"}`}
      </text>
      <canvas
        style={{ width: PAD_CANVAS_W, height: PAD_CANVAS_H }}
        draw={draw}
      />
    </node>
  );
}

// A plate on the example's stage (the `Stage` look).
const boxStyle: BevyStyle = {
  flexDirection: "column",
  alignItems: "center",
  gap: 6,
  padding: 12,
  borderRadius: 12,
  border: 1,
  borderColor: Colors.line,
  backgroundColor: Colors.card,
  minWidth: PAD_CANVAS_W + 24,
  minHeight: 80,
  justifyContent: "center",
};
