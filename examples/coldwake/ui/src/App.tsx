import { Air } from "./holos/Air";
import { Ammo } from "./holos/Ammo";
import { Bench } from "./holos/Bench";
import { Elevator } from "./holos/Elevator";
import { Floor } from "./holos/Floor";
import { Hack } from "./holos/Hack";
import { Lock } from "./holos/Lock";
import { Menu } from "./holos/Menu";
import { PromptLine } from "./holos/PromptLine";
import { SaveStation } from "./holos/SaveStation";
import { Spine } from "./holos/Spine";
import { Stasis } from "./holos/Stasis";
import { Store } from "./holos/Store";
import { Terminal } from "./holos/Terminal";

/** Nothing is drawn on the screen itself: every readout is a surface out in
 *  the room. */
export function App() {
  return (
    <>
      <Terminal />
      <PromptLine />
      <Spine />
      <Stasis />
      <Air />
      <Ammo />
      <Menu />
      <Store />
      <Bench />
      <Lock />
      <SaveStation />
      <Elevator />
      <Floor />
      <Hack />
    </>
  );
}
