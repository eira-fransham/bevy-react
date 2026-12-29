import { trigger, useResource } from "bevy-react";
import { InlineCode, Paragraph } from "@/components/typography";
import { CubeCount, SetCubeCount } from "@/bevy";
import { Button, Example, Readout, SecondaryButton } from "@/components";
import { CodeTabs } from "@/components/docs";
import { BevyStyle } from "bevy-react/jsx";
import { Colors, FontSizes } from "@/theme";
import { useDemoPage, type ExplanationData } from "@/explanationStore";

const EVENT_TSX = `import { trigger, useResource } from "bevy-react";
import { CubeCount, SetCubeCount } from "./bevy"; // generated

const count = useResource(CubeCount) ?? 0;

<button onClick={() => trigger(SetCubeCount, count + 1)}>
  <text>{count}</text>
</button>`;

const EVENT_RUST = `#[derive(Resource, Reflect)]
struct CubeCount(u32);

#[derive(Event, Reflect)]
struct SetCubeCount(u32);

fn set_cube_count(
    set: On<SetCubeCount>,
    mut count: ResMut<CubeCount>,
) {
    count.0 = set.0.min(MAX_CUBES);
}

// Registration generates the TypeScript for both types:
app.insert_resource(CubeCount(3))
    .register_react_resource::<CubeCount>()
    .register_react_event::<SetCubeCount>()
    .add_observer(set_cube_count);`;

const PAGE: ExplanationData = {
  title: "React to Bevy",
  startCollapsed: true,
  info: (
    <>
      <Paragraph>
        React changes the ECS by triggering Bevy events: any{" "}
        <InlineCode>Event</InlineCode> or <InlineCode>EntityEvent</InlineCode>{" "}
        that derives <InlineCode>Reflect</InlineCode> and is registered with{" "}
        <InlineCode>register_react_event</InlineCode>. The generated{" "}
        <InlineCode>SetCubeCount</InlineCode> is both the event and its
        TypeScript type, and ordinary observers handle it.
      </Paragraph>
      <CodeTabs tsx={EVENT_TSX} rust={EVENT_RUST} />
      <Paragraph>
        The observers run as soon as the click handler returns, before React
        renders again, so the answer shows in the same frame.
      </Paragraph>
    </>
  ),
};

export function ReactToBevyDemo() {
  useDemoPage(PAGE);
  return <CubeCounterExample />;
}

function CubeCounterExample() {
  return (
    <Example
      title="Cube counter"
      info={
        <>
          <Paragraph>
            The count is the <InlineCode>CubeCount</InlineCode> resource, not
            React state. The buttons trigger{" "}
            <InlineCode>SetCubeCount</InlineCode>, whose observer keeps the
            count between 0 and 8. The readout and the row of cubes in the 3D
            scene both follow the resource.
          </Paragraph>
          <CodeTabs tsx={EVENT_TSX} rust={EVENT_RUST} />
        </>
      }
      demo={CubeCounterCard}
    />
  );
}

function CubeCounterCard() {
  const count = useResource(CubeCount) ?? 0;

  return (
    <>
      {/* It stays its own `<text>` (the roundtrip test reads it), and `+`
          stays the bare text child of its `<button>`. */}
      <Readout label="Cubes" value={count} color={Colors.ember} />

      <node style={{ flexDirection: "row", gap: 12 }}>
        <Button
          onClick={() => trigger(SetCubeCount, count + 1)}
          pinch={{ radius: 0.8 }}
          style={stepButtonStyle}
          labelStyle={stepLabelStyle}
        >
          +
        </Button>
        <SecondaryButton
          onClick={() => trigger(SetCubeCount, Math.max(0, count - 1))}
          pinch={{ radius: 0.8 }}
          style={stepButtonStyle}
          labelStyle={stepLabelStyle}
        >
          −
        </SecondaryButton>
      </node>
    </>
  );
}

// Square steppers: `minWidth: 0` lifts Button's base minimum width.
const stepButtonStyle: BevyStyle = {
  width: 52,
  height: 52,
  minWidth: 0,
  padding: 0,
};

const stepLabelStyle: BevyStyle = {
  fontSize: FontSizes.xxl,
  fontWeight: "semibold",
};
