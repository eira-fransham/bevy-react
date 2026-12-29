import { useQuery, useSingle, type Entity } from "bevy-react";
import { Caption, InlineCode, Paragraph } from "@/components/typography";
import { Transform, Velocity } from "@/bevy";
import { Example, Stage } from "@/components";
import { CodeTabs } from "@/components/docs";
import { BevyStyle } from "bevy-react/jsx";
import { Colors, Fonts, FontSizes } from "@/theme";
import { useDemoPage, type ExplanationData } from "@/explanationStore";

const QUERY_TSX = `import { useQuery, type Entity } from "bevy-react";
import { Transform, Velocity } from "./bevy"; // generated

function Telemetry({ ball }: { ball: Entity }) {
  const row = useQuery([Transform, Velocity], ball);
  if (!row) return null;
  const [transform, velocity] = row;
  return <Row position={transform.translation} velocity={velocity} />;
}`;

const QUERY_RUST = `#[derive(Component, Reflect)]
struct Velocity(Vec3);

// Bevy's own components work like the app's.
app.register_react_component::<Transform>()
    .register_react_component::<Velocity>();`;

const PAGE: ExplanationData = {
  title: "Live components",
  startCollapsed: true,
  info: (
    <>
      <Paragraph>
        <InlineCode>useQuery</InlineCode> reads several components of an entity
        at once, or gives <InlineCode>undefined</InlineCode> if it lacks one of
        them. They can be Bevy's own: here the ball's{" "}
        <InlineCode>Transform</InlineCode> comes straight from the 3D scene.
      </Paragraph>
      <CodeTabs tsx={QUERY_TSX} rust={QUERY_RUST} />
      <Paragraph>
        The ball moves in every frame, so the readout renders in every frame,
        and always shows the frame that is on screen.
      </Paragraph>
    </>
  ),
};

export function LiveComponentsDemo() {
  useDemoPage(PAGE);
  return <BallTelemetryExample />;
}

function BallTelemetryExample() {
  return (
    <Example
      title="Ball telemetry"
      info={
        <>
          <Paragraph>
            The live position and velocity of the 3D ball. When the scene is
            switched away the ball despawns, <InlineCode>useSingle</InlineCode>{" "}
            gives <InlineCode>undefined</InlineCode>, and the readout goes with
            it.
          </Paragraph>
          <CodeTabs tsx={QUERY_TSX} rust={QUERY_RUST} />
        </>
      }
      demo={BallTelemetryCard}
    />
  );
}

function BallTelemetryCard() {
  const ball = useSingle(Velocity);
  return ball ? (
    <Telemetry ball={ball} />
  ) : (
    <Caption>waiting for the ball...</Caption>
  );
}

function Telemetry({ ball }: { ball: Entity }) {
  const row = useQuery([Transform, Velocity], ball);
  if (!row) return null;
  const [{ translation }, velocity] = row;
  const [x, y] = translation;
  const [vx, vy] = velocity;
  return (
    <Stage style={telemetryStyle}>
      <Row label="position" x={x} y={y} />
      <Row label="velocity" x={vx} y={vy} />
    </Stage>
  );
}

// Fixed-width columns in the mono face, so the digits don't jitter as the
// signs flip (the pad's leading space parts the number from its axis).
const fmt = (v: number) => v.toFixed(2).padStart(7);

function Row({ label, x, y }: { label: string; x: number; y: number }) {
  return (
    <node style={rowStyle}>
      <text style={labelStyle}>{label}</text>
      <Value axis="x" value={x} />
      <Value axis="y" value={y} />
    </node>
  );
}

// The numbers are Bevy's, so they carry the engine's ember; the axis
// letter stays dim. Spans don't inherit, so the letter restates the face.
function Value({ axis, value }: { axis: string; value: number }) {
  return (
    <text style={valueStyle}>
      <text style={axisStyle}>{axis}</text>
      {fmt(value)}
    </text>
  );
}

const telemetryStyle: BevyStyle = {
  flexDirection: "column",
  gap: 8,
  padding: { horizontal: 20, vertical: 14 },
};

const rowStyle: BevyStyle = {
  flexDirection: "row",
  alignItems: "center",
  gap: 16,
};

const labelStyle: BevyStyle = {
  width: 64,
  fontSize: FontSizes.xs,
  color: Colors.textDim,
};

const valueStyle: BevyStyle = {
  fontFamily: Fonts.mono,
  fontSize: FontSizes.base,
  color: Colors.ember,
};

const axisStyle: BevyStyle = {
  ...valueStyle,
  color: Colors.textDim,
};
