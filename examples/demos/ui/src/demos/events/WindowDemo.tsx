import { UiSize, useResource } from "bevy-react";
import { InlineCode, Paragraph } from "@/components/typography";
import { Example } from "@/components";
import { Code } from "@/components/docs";
import { BevyStyle } from "bevy-react/jsx";
import { Colors, Fonts, FontSizes } from "@/theme";
import { useDemoPage, type ExplanationData } from "@/explanationStore";

const SIZE_TSX = `import { UiSize, useResource } from "bevy-react";

const [width, height] = useResource(UiSize);`;

const PAGE: ExplanationData = {
  title: "Window",
  info: (
    <>
      <Paragraph>
        Built into the core plugin, no registration needed: the{" "}
        <InlineCode>UiSize</InlineCode> resource holds the UI viewport's logical
        size. Like any resource, it renders what reads it when it changes.
      </Paragraph>
      <Code lang="tsx">{SIZE_TSX}</Code>
      <Paragraph>Resize the app window to see it update.</Paragraph>
    </>
  ),
};

export function WindowDemo() {
  useDemoPage(PAGE);
  return <WindowSizeExample />;
}

function WindowSizeExample() {
  return (
    <Example
      title="Window size"
      info={
        <>
          <Paragraph>
            The live viewport size, from the built-in{" "}
            <InlineCode>UiSize</InlineCode> resource. Resize the app window to
            see it change.
          </Paragraph>
          <Code lang="tsx">{SIZE_TSX}</Code>
        </>
      }
      demo={WindowSizeCard}
    />
  );
}

function WindowSizeCard() {
  const [width, height] = useResource(UiSize);

  // The size arrives from Bevy, so it carries the engine's ember.
  return (
    <>
      <text style={promptStyle}>Resize the window to read the resolution</text>
      <text style={sizeStyle}>
        {`${Math.round(width)} x ${Math.round(height)}`}
      </text>
    </>
  );
}

const promptStyle: BevyStyle = {
  fontSize: FontSizes.sm,
  color: Colors.textBody,
};

const sizeStyle: BevyStyle = {
  fontFamily: Fonts.display,
  fontSize: 40,
  fontWeight: "semibold",
  color: Colors.ember,
  textAlign: "center",
};
