import { useEffect } from "react";
import {
  interpolate,
  KeyDown,
  useMessage,
  useSharedValue,
  withDelay,
  withTiming,
  type BevyStyle,
  type KeyboardEventData,
} from "bevy-react";
import { Act } from "./bevy";

/** Key presses (no auto-repeat unless `repeat`), while mounted. `run` gets
 *  the message; match on `e.key` or `e.code`. */
export function useKeys(run: (e: KeyboardEventData) => void, repeat = false) {
  useMessage(KeyDown, (e) => {
    if (e.repeat && !repeat) return;
    run(e);
  });
}

/** A scripted step from `--shoot … --do "<secs> <verb> [arg]"`: runs
 *  `run(arg)` for this component's `verb`. */
export function useDebug(verb: string, run: (arg: string) => void) {
  useMessage(Act, (action) => {
    const [head, ...rest] = action.split(" ");
    if (head === verb) run(rest.join(" "));
  });
}

/** Slide in from `x` px while fading in, after `delay` ms (Bevy runs the
 *  animation; React renders once). */
export function useEnter(x = -24, delay = 0, duration = 280): BevyStyle {
  const t = useSharedValue(0);
  useEffect(() => {
    t.value = withDelay(delay, withTiming(1, { duration, easing: "easeOut" }));
  }, [t, delay, duration]);
  return {
    opacity: { animated: t },
    transform: { translateX: { animated: interpolate(t, [0, 1], [x, 0]) } },
  };
}
