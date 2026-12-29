import { useMessage } from "bevy-react";
import { Act } from "./bevy";

/** A scripted step from `--shoot … --do "<secs> <verb> [arg]"`: runs
 *  `run(arg)` for this component's `verb`. */
export function useDebug(verb: string, run: (arg: string) => void) {
  useMessage(Act, (action) => {
    const [head, ...rest] = action.split(" ");
    if (head === verb) run(rest.join(" "));
  });
}
