// The detected-controllers strip: one box per connected pad, laid out as a
// wrapping horizontal row, each with a live canvas-drawn schematic. Falls
// back to a single "No controllers detected" box.

import { useMemo } from "react";
import type { Entity } from "bevy-react";
import { BevyStyle } from "bevy-react/jsx";
import { Colors, FontSizes } from "@/theme";
import { makePadPainter, PAD_CANVAS_H, PAD_CANVAS_W } from "./padPainter";
import type { PadState } from "./usePads";

export function PadVisualizer({
  pads,
}: {
  pads: (readonly [Entity, PadState])[];
}) {
  return (
    <node style={{ flexDirection: "row", flexWrap: "wrap", gap: 16 }}>
      {pads.length === 0 ? (
        <node style={boxStyle}>
          <text style={{ fontSize: FontSizes.sm, color: Colors.textDim }}>
            No controllers detected
          </text>
        </node>
      ) : (
        pads.map(([entity, pad], i) => (
          <PadBox key={entity} label={`#${i + 1} ${pad.name}`} pad={pad} />
        ))
      )}
    </node>
  );
}

function PadBox({ label, pad }: { label: string; pad: PadState }) {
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
        {label}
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
