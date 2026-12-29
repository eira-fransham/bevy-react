import { useRef } from "react";
import { useResource } from "bevy-react";
import { type Hint, Prompt, type Surface } from "../bevy";
import { C, F } from "../theme";
import { Holo } from "./Holo";
import { Key } from "./Terminal";

/** What F would have him use. */
const USE: Partial<Record<Surface, string>> = {
  store: "use the store",
  bench: "use the bench",
  save: "use the save station",
  elevator: "use the lift panel",
  hack: "bypass the lock",
  controls: "read the terminal",
};

/** A hint's keys and what they do. */
function keys(hint: Hint): [key: string, what: string][] {
  switch (hint.kind) {
    case "takeMouse":
      return [["CLICK", "take the mouse"]];
    case "use":
      return [["F", USE[hint.value] ?? "use it"]];
    case "intro":
      return [
        ["WASD", "move"],
        ["RMB", "aim"],
        ["TAB", "suit menu"],
      ];
  }
}

/** The line of light beside his right arm (460 × 48): what to press where
 *  he stands. Folded while it has nothing to say. */
export function PromptLine() {
  const now = useResource(Prompt);
  // Folding away, it keeps its last line.
  const last = useRef<Hint | null>(null);
  if (now) last.current = now;
  const shown = now ?? last.current;

  return (
    <Holo
      name="prompt"
      page={shown?.kind === "use" ? shown.value : (shown?.kind ?? "none")}
      seed={23}
      style={{ alignItems: "center", justifyContent: "center" }}
    >
      {/* A plate of dark glass under the line: it has to read over
          whatever stands behind it, a lit panel included. */}
      {shown && (
        <node
          style={{
            flexDirection: "row",
            alignItems: "center",
            gap: 20,
            padding: { horizontal: 14, vertical: 6 },
            backgroundColor: C.shade,
            border: 1,
            borderColor: C.cyanFaint,
          }}
        >
          {keys(shown).map(([key, what]) => (
            <node
              key={key}
              style={{ flexDirection: "row", alignItems: "center", gap: 8 }}
            >
              <Key>{key}</Key>
              <text
                style={{
                  fontFamily: F.regular,
                  fontSize: 16,
                  color: C.cyanHi,
                  lineBreak: "noWrap",
                }}
              >
                {what}
              </text>
            </node>
          ))}
        </node>
      )}
    </Holo>
  );
}
