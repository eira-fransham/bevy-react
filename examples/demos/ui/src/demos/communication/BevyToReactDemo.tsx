import { useComponent, useSingle, type Entity } from "bevy-react";
import { InlineCode, Paragraph } from "@/components/typography";
import { Bounces } from "@/bevy";
import { Example, Readout } from "@/components";
import { CodeTabs } from "@/components/docs";
import { Colors } from "@/theme";
import { useDemoPage, type ExplanationData } from "@/explanationStore";

const READ_TSX = `import { useComponent, useSingle, type Entity } from "bevy-react";
import { Bounces } from "./bevy"; // generated

function BounceCard() {
  const ball = useSingle(Bounces); // the one entity that has it
  return ball && <BounceCount ball={ball} />;
}

function BounceCount({ ball }: { ball: Entity }) {
  return <text>{useComponent(Bounces, ball)}</text>;
}`;

const READ_RUST = `/// How often a ball has hit a wall.
#[derive(Component, Reflect, Default)]
struct Bounces(u32);

fn bounce(mut balls: Query<(&mut Transform, &mut Velocity, &mut Bounces)>) {
    // …
    bounces.0 += 1;
}

app.register_react_component::<Bounces>();`;

const PAGE: ExplanationData = {
  title: "Bevy to React",
  startCollapsed: true,
  info: (
    <>
      <Paragraph>
        React components read the ECS where it lives. Any component that derives{" "}
        <InlineCode>Reflect</InlineCode> can be registered with{" "}
        <InlineCode>register_react_component</InlineCode>, and{" "}
        <InlineCode>useComponent</InlineCode> then returns its value for an
        entity. A React component renders again when Bevy's change detection
        says that something it read has changed. There is nothing to send, and
        nothing to subscribe to.
      </Paragraph>
      <CodeTabs tsx={READ_TSX} rust={READ_RUST} />
    </>
  ),
};

export function BevyToReactDemo() {
  useDemoPage(PAGE);
  return <BounceExample />;
}

function BounceExample() {
  return (
    <Example
      title="Bounce counter"
      info={
        <>
          <Paragraph>
            The bouncing-ball scene counts every wall hit in the ball's{" "}
            <InlineCode>Bounces</InlineCode> component. The card finds the ball
            with <InlineCode>useSingle</InlineCode> and shows the count. Watch
            the ball in the 3D scene — every wall hit ticks the counter.
          </Paragraph>
          <CodeTabs tsx={READ_TSX} rust={READ_RUST} />
        </>
      }
      demo={BounceCard}
    />
  );
}

function BounceCard() {
  const ball = useSingle(Bounces);
  return ball && <BounceCount ball={ball} />;
}

function BounceCount({ ball }: { ball: Entity }) {
  const bounces = useComponent(Bounces, ball) ?? 0;
  // The count is Bevy's, so it carries the engine's ember.
  return <Readout label="Bounces" value={bounces} color={Colors.ember} />;
}
