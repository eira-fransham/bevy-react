import { CodeTabs } from "@/components/docs";
import {
  H2,
  InlineCode,
  ListItem,
  Paragraph,
  List,
} from "@/components/typography";
import { ExplanationData, useDemoPage } from "@/explanationStore";

const PAGE: ExplanationData = {
  title: "How it works?",
  docsOnly: true,
  info: (
    <>
      <H2>The big picture</H2>
      <Paragraph>
        Your React app runs in an embedded JS engine (V8 or QuickJS) on its own
        thread. A custom reconciler (instead of react-dom) turns each React
        commit into a batch of small UI operations — create node, set props,
        move child — and the Bevy side applies them to real{" "}
        <InlineCode>bevy_ui</InlineCode> entities in the ECS. Nothing is
        emulated: layout, rendering, and picking are plain Bevy.
      </Paragraph>

      <H2>Updates are deltas</H2>
      <Paragraph>
        When a component re-renders, only the fields that actually changed cross
        the bridge — a style diff, a swapped handler. A re-render that produces
        identical values sends nothing at all. That makes idiomatic React
        (re-render freely, let the diff sort it out) cheap by default.
      </Paragraph>

      <H2>Events flow back</H2>
      <Paragraph>
        Interactions travel the other way: Bevy picks the topmost node with a
        matching handler and routes the event to your{" "}
        <InlineCode>onClick</InlineCode> /{" "}
        <InlineCode>onPointerMove</InlineCode> /{" "}
        <InlineCode>onWheel</InlineCode> callback by node id. Events do not
        bubble — exactly one node owns each event, the topmost one under the
        pointer that listens for it.
      </Paragraph>

      <H2>Talking to your app</H2>
      <Paragraph>
        Your components read the ECS directly, with hooks, and change it by
        triggering Bevy events. A type needs{" "}
        <InlineCode>#[derive(Reflect)]</InlineCode> and to be registered:
      </Paragraph>
      <List>
        <ListItem>
          State: <InlineCode>register_react_component</InlineCode> and{" "}
          <InlineCode>register_react_resource</InlineCode>, read with{" "}
          <InlineCode>useComponent</InlineCode>,{" "}
          <InlineCode>useResource</InlineCode> and others. What reads a value
          renders again when Bevy's change detection says it changed.
        </ListItem>
        <ListItem>
          Changes: <InlineCode>register_react_event</InlineCode>, sent with{" "}
          <InlineCode>trigger</InlineCode> and handled by your observers.
        </ListItem>
      </List>
      <CodeTabs
        tsx={`import { trigger, useComponent } from "bevy-react";
import { PlayerName, Rename } from "./bevy"; // generated

const name = useComponent(PlayerName, player);

trigger(Rename, { entity: player, name: "Ada" });`}
        rust={`#[derive(Component, Reflect)]
struct PlayerName(String);

#[derive(EntityEvent, Reflect)]
struct Rename {
    entity: Entity,
    name: String,
}

app.register_react_component::<PlayerName>()
    .register_react_event::<Rename>()
    .add_observer(rename);`}
      />
      <Paragraph>
        The generated <InlineCode>bevy.ts</InlineCode> is the contract: change a
        Rust type, regenerate, and the TypeScript compiler points at every call
        site that needs updating.
      </Paragraph>

      <H2>Hot reload</H2>
      <Paragraph>
        The JS runtime and the React tree survive edits. Saving a file rebuilds
        only your app bundle, re-executes it in the live runtime, and React Fast
        Refresh re-renders — components keep their{" "}
        <InlineCode>useState</InlineCode> and running animations. Only a syntax
        error or a non-component change falls back to a full reload.
      </Paragraph>

      <H2>Layers & effects</H2>
      <Paragraph>
        Some styles promote a subtree to a composited layer: it is captured to
        an offscreen texture once, then re-composited each frame. Promotion is
        what powers group <InlineCode>opacity</InlineCode>,{" "}
        <InlineCode>filter</InlineCode> chains,{" "}
        <InlineCode>backdropFilter</InlineCode>,{" "}
        <InlineCode>transform3d</InlineCode>, and{" "}
        <InlineCode>morphFilter</InlineCode> view transitions.
      </Paragraph>
      <List>
        <ListItem>
          Moving, fading, or changing filter params on a layer never re-renders
          its content — those are composite-time knobs, animating them is nearly
          free.
        </ListItem>
        <ListItem>
          A clean layer skips its capture pass entirely; only actual content
          changes re-capture.
        </ListItem>
        <ListItem>
          The Styling section demos each of these — the devtools (F12) Layers
          tab shows live promotions.
        </ListItem>
      </List>
    </>
  ),
};

export function HowItWorks() {
  useDemoPage(PAGE);
  return <></>;
}
