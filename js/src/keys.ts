/** The window-wide event that each of the keyboard's messages is, by path. A
 *  key gets there only if no element stopped it, which Bevy can't know. */
export const KEY_EVENTS: ReadonlyMap<string, "keyDown" | "keyUp"> = new Map([
  ["bevy_react_core::keyboard::KeyDown", "keyDown"],
  ["bevy_react_core::keyboard::KeyUp", "keyUp"],
]);
