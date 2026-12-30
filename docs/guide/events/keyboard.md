---
description: Handle keys on the focused element and those around it with onKeyDown and onKeyUp, or window-wide with the built-in keyDown and keyUp events.
demo: Keyboard
---

# Keyboard

A key goes to the element that has the [focus](focus.md) first, then to the
elements around it (`onKeyDown` and `onKeyUp`), and last to the window-wide
`keyDown` and `keyUp` [events](../communication/bevy-to-react.md). Those fire
for every key the app window receives unless an element stopped it, and are
typed in every generated `bevy.ts` without any Rust code or registration. A
component can also use them as [messages](../communication/ecs.md#hooks), with
`useMessage(KeyDown, (key) => …)`.

## Usage

```tsx
import { useEffect } from "react";
import { bevy } from "./bevy"; // generated

function Menu({ onClose }: { onClose: () => void }) {
  useEffect(
    () =>
      bevy.on("keyDown", (e) => {
        if (e.key === "Escape") onClose();
      }),
    [onClose],
  );
  return <node>{/* … */}</node>;
}
```

## Keys at an element

```tsx
<node onKeyDown={(e) => e.key === "Escape" && close()}>
  <editableText
    onKeyDown={(e) => {
      if (e.key !== "Enter") return;
      e.stopPropagation();
      submit();
    }}
  />
</node>
```

- `onKeyDown` and `onKeyUp` go on any element that can take a `tabIndex`,
  though it needs none itself: a key pressed in the field above also reaches
  the `<node>`.
- `e.stopPropagation()` keeps the key from the elements further out and from
  the window-wide events. It doesn't keep it from Bevy, which has already
  seen it.
- A key bubbles through Bevy's tree, and [`<root>`](../elements/root.md),
  [`<surface>`](../elements/surface.md) and [`<anchor>`](../elements/anchor.md)
  are detached from the element they are rendered in. A key pressed in one
  stops at it and then goes to the window, so give a dialog in a `<root>` its
  `onKeyDown` on an element inside the `<root>`.
- The element is the one focused when the key arrived. Escape in a text field
  still reaches the field's `onKeyDown`, and then its `onBlur` fires.
- This needs Bevy's `InputDispatchPlugin` (in `DefaultPlugins`) and a primary
  window. Without them keys are window-wide only.

## The events

- `keyDown` fires when a key is pressed, and again for each OS auto-repeat
  while it is held (with `repeat: true`).
- `keyUp` fires when the key is released.

Both, and the two element handlers, carry a `KeyboardEventData` (importable
from your `./bevy` module):

| Field      | Type             | Meaning                                                                      |
| ---------- | ---------------- | ---------------------------------------------------------------------------- |
| `key`      | `string`         | The logical key: the typed character (`"a"`, `"A"`, `"1"`) or a key name     |
| `code`     | `string`         | The physical key, independent of the keyboard layout (`"KeyA"`, `"Digit1"`)  |
| `text`     | `string \| null` | The text the key produces, if any; `null` for arrows, modifiers and the like |
| `repeat`   | `boolean`        | Whether this `keyDown` is an OS auto-repeat                                  |
| `ctrlKey`  | `boolean`        | A Control key is held                                                        |
| `shiftKey` | `boolean`        | A Shift key is held                                                          |
| `altKey`   | `boolean`        | An Alt key is held                                                           |
| `metaKey`  | `boolean`        | A Super key (Windows, Command) is held                                       |
| `handled`  | `boolean`        | A Bevy widget used the key: a text field, or a button for Enter and Space    |

- Key names are Bevy's, which mostly match the web's: `"Enter"`,
  `"Escape"`, `"Tab"`, `"Backspace"`, `"ArrowLeft"`, `"Shift"`. The space bar
  is `"Space"` (the web uses `" "`); its `text` is `" "`.
- `code` values are Bevy's `KeyCode` names, which follow the web's `code`
  values for most keys (`"Enter"`, `"Space"`, `"ArrowLeft"`, `"ShiftLeft"`).
  The Windows/Command keys are `"SuperLeft"` and `"SuperRight"`.
- Match shortcuts on `key` when the character matters (`"?"`, `"+"`) and on
  `code` when the position does (WASD on any layout).
- The modifier flags show the state at the end of the frame the key event
  arrived in: either side counts, and a modifier's own `keyDown` already has
  its flag set.

Filter auto-repeat out when a key should act once per press:

```tsx
bevy.on("keyDown", (e) => {
  if (e.repeat) return;
  if (e.code === "KeyS" && e.ctrlKey) save();
});
```

## Text input and focus

The window-wide events also fire while the user types in an
[`<editableText>`](../elements/editable-text.md). `handled` tells the keys it
used from the rest, so single-key shortcuts can leave those alone:

```tsx
bevy.on("keyDown", (e) => {
  if (e.handled) return;
  if (e.key === "m") toggleMap();
});
```

A field doesn't use every key. Escape, Enter in a single-line field, and
shortcuts it doesn't know, such as Ctrl+Z (Cmd+Z on macOS), are not `handled`
while the user types. Stop those at the field, or at an element around it, if
they mean something else to the window.

The same holds on the Bevy side: systems that read `ButtonInput<KeyCode>`
see every keystroke, including the ones typed into an `<editableText>`, and
React can't stop them. If gameplay keys must pause while the player types,
tell Bevy with a [message](../communication/react-to-bevy.md) from `onFocus`
and `onBlur`.

Keys that act on the focused element still arrive here: Tab, when the app
uses [Tab navigation](focus.md#tab-navigation), and the Enter or Space that
[clicks a focused button](focus.md#keyboard-activation) are also `keyDown`
events.

## Limits

- No `preventDefault`: React can't keep a key from an `<editableText>` or from
  Bevy systems.
- Each key event is one trip across the bridge. That suits shortcuts and
  menus; continuous input such as character movement belongs in a Bevy system
  reading `ButtonInput<KeyCode>`.
- Events are not buffered: a key pressed before a listener subscribes is
  missed.

The built-in event types are listed in the generated
[`bevy.ts`](../../reference/bevy.ts) reference.
