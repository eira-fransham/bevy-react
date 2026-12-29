import { useState } from "react";
import { InlineCode, Paragraph } from "@/components/typography";
import { AnchorScaling } from "bevy-react";
import { BevyStyle } from "bevy-react/jsx";
import { trigger, useResource, type Entity } from "bevy-react";
import { Cubes, SelectCube, SelectedCube } from "@/bevy";
import { Checkbox, ControlColumn, Example, Slider } from "@/components";
import { Code } from "@/components/docs";
import { Colors, Fonts, FontSizes } from "@/theme";
import { useDemoPage, type ExplanationData } from "@/explanationStore";

const TYPESCRIPT = `<anchor
  entity={cube}
  offset={[0, 0.8, 0]}
  onClick={() => trigger(SelectCube, cube)}
>
  <node style={dot} />
  <text>{label}</text>
</anchor>`;

const PAGE: ExplanationData = {
  title: "<anchor>",
  startCollapsed: true,
  info: (
    <>
      <Paragraph>
        <InlineCode>{"<anchor>"}</InlineCode> pins a UI subtree to a 3D entity:
        the node tracks the entity on screen every frame, with a world-space{" "}
        <InlineCode>offset</InlineCode> and an optional{" "}
        <InlineCode>scale</InlineCode> config (min/max/factor/baseDistance) that
        shrinks or grows it with camera distance.
      </Paragraph>
      <Code lang="tsx">{TYPESCRIPT}</Code>
      <Paragraph>
        The entities are the ones in the ECS: here the page reads the{" "}
        <InlineCode>Cubes</InlineCode> resource, a list of entities, and maps
        each one to a badge whose accent dot matches the cube's palette color.
        Orbit the camera and watch the badges track their cubes.
      </Paragraph>
      <Paragraph>
        Anchored subtrees are ordinary, interactive UI: every badge here has a
        hover style and an <InlineCode>onClick</InlineCode>. Clicking one
        triggers a <InlineCode>SelectCube</InlineCode> event with that entity,
        and Bevy swaps the cube onto an emissive material so it glows in its own
        color. Click the same badge again to clear the selection.
      </Paragraph>
    </>
  ),
};

export function AnchorDemo() {
  useDemoPage(PAGE);

  const cubes = useResource(Cubes);
  const selected = useResource(SelectedCube);
  const [scalingEnabled, setScalingEnabled] = useState(true);
  const [baseDistance, setBaseDistance] = useState(24);
  const [scaleFactor, setScaleFactor] = useState(1);

  const scaling: AnchorScaling | undefined = scalingEnabled
    ? {
        min: 0.4,
        max: 3,
        factor: scaleFactor,
        baseDistance: baseDistance,
      }
    : undefined;

  return (
    <>
      {/* The live example is the scene itself (every badge is an anchor), so
          this card carries docs + controls but no second modal instance —
          duplicating world-anchored badges would just double-draw them. */}
      <Example
        title="Distance scaling"
        info={
          <>
            <Paragraph>
              The <InlineCode>scale</InlineCode> config makes badges shrink and
              grow with camera distance: <InlineCode>factor</InlineCode> sets
              how strongly distance affects size,{" "}
              <InlineCode>baseDistance</InlineCode> is where scale is exactly 1,
              and min/max clamp the result. Toggle it off and every badge
              renders at its natural size regardless of depth.
            </Paragraph>
            <Code lang="tsx">{`<anchor
  entity={cube}
  offset={[0, 0.8, 0]}
  scale={{ min: 0.4, max: 3, factor, baseDistance }}
>
  <text>{label}</text>
</anchor>`}</Code>
          </>
        }
      >
        <ControlColumn style={{ maxWidth: 420 }}>
          <Checkbox
            label="Scale with distance"
            enabled={scalingEnabled}
            onChange={setScalingEnabled}
          />

          {scalingEnabled && (
            <>
              <Slider
                value={scaleFactor}
                onChange={setScaleFactor}
                name="Scale factor"
                decimals={1}
                min={0}
                max={3}
              />
              <Slider
                value={baseDistance}
                onChange={setBaseDistance}
                name="Base distance"
                decimals={1}
                min={1}
                max={50}
              />
            </>
          )}
        </ControlColumn>
      </Example>

      {cubes?.map((cube, i) => (
        <Badge
          key={cube}
          cube={cube}
          index={i}
          scaling={scaling}
          selected={cube === selected}
        />
      ))}
    </>
  );
}

// Mirror of the cube palette in `scenes/crowded_cubes.rs` (`setup_cube_assets`):
// cube `i` wears `palette[i % 8]`. Keep the two lists in sync.
const CUBE_PALETTE = [
  "#7aa3f7",
  "#f7758f",
  "#9ecc6b",
  "#f7c95c",
  "#ba8ced",
  "#66d9d6",
  "#f29966",
  "#ccccd9",
] as const;

type BadgeProps = {
  cube: Entity;
  /** Its place in `Cubes`. */
  index: number;
  scaling: AnchorScaling | undefined;
  selected: boolean;
};

function Badge({ cube, index, scaling, selected }: BadgeProps) {
  const accent = CUBE_PALETTE[index % CUBE_PALETTE.length];
  return (
    <anchor
      entity={cube}
      offset={[0, 0.8, 0]}
      scale={scaling}
      style={
        selected
          ? { ...badgeStyle, outline: { width: 2, offset: 2, color: accent } }
          : badgeStyle
      }
      hoverStyle={badgeHover}
      onClick={() => trigger(SelectCube, selected ? null : cube)}
    >
      <node style={{ ...dotStyle, backgroundColor: accent }} />
      <text style={badgeText}>{`#${index}`}</text>
    </anchor>
  );
}

// A dark HUD nameplate: a raised graphite pill with a hairline rim, and the
// cube's palette color as an accent dot — the crowd stays calm while each
// badge still pairs with its cube. Opaque, so the 3D scene never bleeds
// through the label.
const badgeStyle: BevyStyle = {
  flexDirection: "row",
  alignItems: "center",
  justifyContent: "center",
  gap: 5,
  padding: { top: 3, right: 9, bottom: 3, left: 7 },
  backgroundColor: Colors.raised,
  border: 1,
  borderColor: Colors.lineStrong,
  borderRadius: 999,
  boxShadow: { color: Colors.shadow, yOffset: 2, blurRadius: 6 },
  cursor: "pointer",
};

const badgeHover: BevyStyle = {
  backgroundColor: Colors.well,
  borderColor: Colors.controlStrong,
};

const dotStyle: BevyStyle = {
  width: 6,
  height: 6,
  borderRadius: 999,
};

// The cube's id, read like any identifier: mono.
const badgeText: BevyStyle = {
  fontFamily: Fonts.mono,
  color: Colors.text,
  fontSize: FontSizes.xs,
  fontWeight: "semibold",
};
