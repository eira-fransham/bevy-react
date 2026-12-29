import { useState } from "react";
import { KeyDown, KeyUp, useMessage, type KeyboardEventData } from "bevy-react";
import { InlineCode, Paragraph, TextMono } from "@/components/typography";
import { Example } from "@/components";
import { Code } from "@/components/docs";
import { BevyStyle } from "bevy-react/jsx";
import { Colors, Fonts, FontSizes } from "@/theme";
import { useDemoPage, type ExplanationData } from "@/explanationStore";

const TYPESCRIPT = `import { KeyDown, KeyUp, useMessage } from "bevy-react";

useMessage(KeyDown, (e) => {
  if (e.key === "Escape") close();
});
useMessage(KeyUp, (e) => {
  /* ... */
});`;

function modifierLabel(e: KeyboardEventData | null): string {
  if (!e) {
    return "-";
  }
  const mods = [
    e.ctrlKey && "Ctrl",
    e.shiftKey && "Shift",
    e.altKey && "Alt",
    e.metaKey && "Meta",
  ].filter(Boolean);
  return mods.length ? mods.join(" + ") : "-";
}

const PAGE: ExplanationData = {
  title: "Keyboard",
  info: (
    <>
      <Paragraph>
        Bevy to React: window-global keystrokes. The{" "}
        <InlineCode>KeyDown</InlineCode> and <InlineCode>KeyUp</InlineCode>{" "}
        messages are built into the core plugin — no app-side Rust or
        registration needed. <InlineCode>useMessage</InlineCode> calls its
        handler once with each message. A key carries{" "}
        <InlineCode>key</InlineCode>, <InlineCode>code</InlineCode>,{" "}
        <InlineCode>repeat</InlineCode> and the modifier flags.
      </Paragraph>
      <Code lang="tsx">{TYPESCRIPT}</Code>
      <Paragraph>
        Focus the app window and press any key — no node needs focus.
      </Paragraph>
    </>
  ),
};

export function KeyboardDemo() {
  useDemoPage(PAGE);
  return <KeyboardExample />;
}

function KeyboardExample() {
  return (
    <Example
      title="Keyboard events"
      info={
        <>
          <Paragraph>
            One handler each for <InlineCode>KeyDown</InlineCode> and{" "}
            <InlineCode>KeyUp</InlineCode>: presses add to the held-keys line
            (OS auto-repeat is filtered out via{" "}
            <InlineCode>e.repeat</InlineCode>), releases remove them, and the
            last key's modifier flags render below. Focus the app window and
            press any key — no node needs focus.
          </Paragraph>
          <Code lang="tsx">{TYPESCRIPT}</Code>
        </>
      }
      demo={KeyboardCard}
    />
  );
}

function KeyboardCard() {
  const [lastEvent, setLastEvent] = useState<KeyboardEventData | null>(null);
  const [held, setHeld] = useState<string[]>([]);

  useMessage(KeyDown, (e) => {
    if (e.repeat) return;
    setLastEvent(e);
    setHeld((keys) => (keys.includes(e.key) ? keys : [...keys, e.key]));
  });
  useMessage(KeyUp, (e) => {
    setLastEvent(null);
    setHeld((keys) => keys.filter((key) => key !== e.key));
  });

  return (
    <>
      <text style={promptStyle}>Press the keys to test the events</text>
      {/* The held keys as keycaps: input arriving from Bevy, so they carry
          the engine's ember. The row keeps its height while empty. */}
      <node style={keysStyle}>
        {held.map((key, i) => (
          <node key={`${key}-${i}`} style={keycapStyle}>
            <text style={keycapLabelStyle}>{key}</text>
          </node>
        ))}
      </node>
      <TextMono style={modifiersStyle}>
        {`modifiers: ${modifierLabel(lastEvent) || "-"}`}
      </TextMono>
    </>
  );
}

const promptStyle: BevyStyle = {
  fontSize: FontSizes.sm,
  color: Colors.textBody,
};

const KEYCAP = 44;

const keysStyle: BevyStyle = {
  flexDirection: "row",
  flexWrap: "wrap",
  justifyContent: "center",
  gap: 8,
  minHeight: KEYCAP,
};

// A keycap: a raised chip, its thicker bottom rim the key's depth.
const keycapStyle: BevyStyle = {
  minWidth: KEYCAP,
  height: KEYCAP,
  padding: { horizontal: 12 },
  justifyContent: "center",
  alignItems: "center",
  borderRadius: 8,
  border: { top: 1, left: 1, right: 1, bottom: 3 },
  borderColor: Colors.lineStrong,
  backgroundColor: Colors.raised,
  boxShadow: { blurRadius: 6, color: Colors.emberGlow },
};

const keycapLabelStyle: BevyStyle = {
  fontFamily: Fonts.mono,
  fontSize: FontSizes.base,
  fontWeight: "semibold",
  color: Colors.ember,
};

const modifiersStyle: BevyStyle = {
  fontSize: FontSizes.xs,
  color: Colors.textDim,
};
