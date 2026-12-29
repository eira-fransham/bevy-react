// Gamepad demo: a game-like menu driven by any connected controller (LB/RB
// pages, d-pad/stick navigation with hold auto-repeat, A to select with
// rumble), and a live schematic visualizer for every detected pad below.
// Mouse works everywhere too (hover focuses, click selects) — mouse actions
// just skip the rumble (there is no acting pad).

import { useCallback, useEffect, useRef, useState } from "react";
import { InlineCode, ListItem, Paragraph, List } from "@/components/typography";
import { trigger, Entity, useMessage, useQuery, With } from "bevy-react";
import {
  GamepadAxisChangedEvent,
  GamepadButtonChangedEvent,
  Controller,
  Rumble,
} from "@/bevy";
import { Example } from "@/components";
import { CodeTabs } from "@/components/docs";
import { useDemoPage, type ExplanationData } from "@/explanationStore";
import { GameMenu } from "./GameMenu";
import { PadVisualizer } from "./PadVisualizer";
import { MENU_PAGES } from "./menuData";
import {
  INITIAL_NAV,
  actionForAxis,
  actionForButton,
  applyAction,
  axisDir,
  type NavAction,
  type NavState,
} from "./menuNav";
import { inputName, usePads } from "./usePads";

const MENU_TSX = `import { trigger, useMessage } from "bevy-react";
import { GamepadButtonChangedEvent, Rumble } from "./bevy"; // generated

useMessage(GamepadButtonChangedEvent, ({ entity, button, state }) => {
  if (state === "pressed" && button.kind === "south") {
    select();
    trigger(Rumble, { entity, seconds: 0.2, strong: 0.4, weak: 0.6 });
  }
});`;

const MENU_RUST = `// Bevy's own messages work like the app's.
app.register_react_message::<GamepadButtonChangedEvent>()
    .register_react_event::<Rumble>()
    .add_observer(rumble);`;

const PAGE: ExplanationData = {
  title: "Gamepad",
  info: (
    <>
      <Paragraph>
        A game-like menu driven by Bevy's gamepad messages, which{" "}
        <InlineCode>useMessage</InlineCode> hears one by one: LB/RB switch
        pages, the d-pad or either stick moves the focus (hold to auto-repeat),
        and A selects, with a rumble on the acting pad by an event of the app's
        own. The mouse drives the same menu actions, minus the rumble.
      </Paragraph>
      <CodeTabs tsx={MENU_TSX} rust={MENU_RUST} />
      <List>
        <ListItem>
          A message of Bevy's needs only{" "}
          <InlineCode>register_react_message</InlineCode>. The pad in it is its
          entity.
        </ListItem>
        <ListItem>
          Sticks use Bevy's convention: up is +1 (the web Gamepad API is
          inverted).
        </ListItem>
        <ListItem>
          Below the menu, every detected controller renders as a live canvas
          schematic — buttons light up, triggers fill, stick dots follow the
          axes.
        </ListItem>
      </List>
    </>
  ),
};

const REPEAT_DELAY_MS = 350;
const REPEAT_MS = 120;
const PULSE_MS = 180;

export function GamepadDemo() {
  useDemoPage(PAGE);
  const [nav, setNav] = useState<NavState>(INITIAL_NAV);
  const [pulseKey, setPulseKey] = useState<string | null>(null);

  // Source of truth lives in refs: one input batch can carry several actions,
  // and repeat timers fire outside React renders.
  const navRef = useRef(nav);
  const prevPressed = useRef(new Map<string, boolean>());
  const prevAxisDir = useRef(new Map<string, -1 | 0 | 1>());
  const repeatTimers = useRef(new Map<string, ReturnType<typeof setTimeout>>());
  const pulseTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  /** Apply an action and run its side effects (rumble targets the acting
   * pad; mouse actions pass no pad and stay silent). */
  const applyAndCommit = useCallback((action: NavAction, pad?: Entity) => {
    const next = applyAction(navRef.current, action, MENU_PAGES);
    navRef.current = next;
    setNav(next);
    // Only item selection rumbles; page changes stay silent.
    if (action.kind === "activate" || action.kind === "activateAt") {
      if (pulseTimer.current != null) clearTimeout(pulseTimer.current);
      setPulseKey(`${next.page}:${next.col}:${next.row}`);
      pulseTimer.current = setTimeout(() => setPulseKey(null), PULSE_MS);
      if (pad !== undefined) {
        trigger(Rumble, { entity: pad, seconds: 0.18, strong: 1, weak: 0.5 });
      }
    }
  }, []);

  const stopRepeat = useCallback((key: string) => {
    const timer = repeatTimers.current.get(key);
    if (timer != null) {
      clearTimeout(timer);
      repeatTimers.current.delete(key);
    }
  }, []);

  /** Hold-to-repeat for direction steps: first step already happened; after
   * the initial delay, keep stepping until the source deactivates. */
  const startRepeat = useCallback(
    (key: string, action: NavAction, pad: Entity) => {
      stopRepeat(key);
      const tick = () => {
        applyAndCommit(action, pad);
        repeatTimers.current.set(key, setTimeout(tick, REPEAT_MS));
      };
      repeatTimers.current.set(key, setTimeout(tick, REPEAT_DELAY_MS));
    },
    [applyAndCommit, stopRepeat],
  );

  useMessage(GamepadButtonChangedEvent, ({ entity, button, state }) => {
    const name = inputName(button);
    const key = `${entity}:${name}`;
    const pressed = state === "pressed";
    const was = prevPressed.current.get(key) ?? false;
    prevPressed.current.set(key, pressed);
    // Rising edge only: analog ticks (triggers) stay pressed and must not
    // re-fire the action.
    if (pressed && !was) {
      const action = actionForButton(name);
      if (action) {
        applyAndCommit(action, entity);
        if (action.kind === "col" || action.kind === "row") {
          startRepeat(key, action, entity);
        }
      }
    } else if (!pressed && was) {
      stopRepeat(key);
    }
  });

  useMessage(GamepadAxisChangedEvent, ({ entity, axis, value }) => {
    const name = inputName(axis);
    const key = `${entity}:${name}`;
    const dir = axisDir(value);
    if (dir === (prevAxisDir.current.get(key) ?? 0)) return;
    prevAxisDir.current.set(key, dir);
    stopRepeat(key);
    const action = dir !== 0 ? actionForAxis(name, dir) : null;
    if (action) {
      applyAndCommit(action, entity);
      startRepeat(key, action, entity);
    }
  });

  const pads = useQuery(Entity, With(Controller)).all();

  // A pad that disconnects stops sending events; kill its held repeats.
  useEffect(() => {
    for (const key of [...repeatTimers.current.keys()]) {
      if (!pads.some((pad) => key.startsWith(`${pad}:`))) stopRepeat(key);
    }
  }, [pads, stopRepeat]);

  useEffect(() => {
    const timers = repeatTimers.current;
    return () => {
      for (const timer of timers.values()) clearTimeout(timer);
      timers.clear();
      if (pulseTimer.current != null) clearTimeout(pulseTimer.current);
    };
  }, []);

  // The menu's state lives here (the gamepad edge detection feeds it), so its
  // card takes it as children: the modal shows the docs, not a second menu.
  return (
    <>
      <Example
        title="Game menu"
        info={
          <>
            <Paragraph>
              LB/RB switch pages, the d-pad or either stick moves the focus
              (hold to auto-repeat), and A selects — with a rumble on the acting
              pad. The mouse drives the same actions: hover focuses, click
              selects.
            </Paragraph>
            <CodeTabs tsx={MENU_TSX} rust={MENU_RUST} />
          </>
        }
      >
        <GameMenu
          nav={nav}
          pulseKey={pulseKey}
          dispatch={(action) => applyAndCommit(action)}
        />
      </Example>
      <DetectedControllersExample />
    </>
  );
}

const PADS_TSX = `import { Entity, useQuery, With } from "bevy-react";
import { Controller, Name } from "./bevy"; // generated

const pads = useQuery([Entity, Name], With(Controller)).all();`;

const PADS_RUST = `/// On every gamepad, for the UI to find them by.
#[derive(Component, Reflect, Default)]
struct Controller;

app.register_required_components::<Gamepad, Controller>();
app.register_react_component::<Controller>()
    .register_react_component::<Name>();`;

function DetectedControllersExample() {
  return (
    <Example
      title="Detected controllers"
      info={
        <>
          <Paragraph>
            Every detected controller renders as a live canvas schematic —
            buttons light up, triggers fill, stick dots follow the axes. A pad
            is an entity, so a query lists those that are connected.
          </Paragraph>
          <CodeTabs tsx={PADS_TSX} rust={PADS_RUST} />
        </>
      }
      demo={DetectedControllersCard}
    />
  );
}

function DetectedControllersCard() {
  const pads = usePads();
  return <PadVisualizer pads={pads} />;
}
