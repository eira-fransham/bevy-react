import { useEffect } from "react";
import {
  interpolate,
  useMessage,
  useSharedValue,
  withTiming,
  type BevyStyle,
} from "bevy-react";
import { Act } from "./bevy";

/** A scripted step from `--shoot … --do "<secs> <verb> [arg]"`: runs
 *  `run(arg)` for this component's `verb`. */
export function useDebug(verb: string, run: (arg: string) => void) {
  useMessage(Act, (action) => {
    const [head, ...rest] = action.split(" ");
    if (head === verb) run(rest.join(" "));
  });
}

/** Slide in from an offset when mounted (Bevy runs the animation; React
 *  renders once). */
export function useSlideIn(x: number, y: number, duration = 320): BevyStyle {
  const t = useSharedValue(0);
  useEffect(() => {
    t.value = withTiming(1, { duration, easing: "easeOut" });
  }, [t, duration]);
  return {
    transform: {
      translateX: { animated: interpolate(t, [0, 1], [x, 0]) },
      translateY: { animated: interpolate(t, [0, 1], [y, 0]) },
    },
  };
}

/** Fade and grow in when mounted. */
export function useFadeIn(duration = 260): BevyStyle {
  const t = useSharedValue(0);
  useEffect(() => {
    t.value = withTiming(1, { duration, easing: "easeOut" });
  }, [t, duration]);
  return {
    opacity: { animated: t },
    transform: { scale: { animated: interpolate(t, [0, 1], [0.97, 1]) } },
  };
}
