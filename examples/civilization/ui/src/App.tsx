import { useState } from "react";
import {
  Entity,
  KeyDown,
  trigger,
  UiSize,
  useMessage,
  useQuery,
  useResource,
  useSingle,
  With,
} from "bevy-react";
import {
  City,
  NextTurn,
  Player,
  Research,
  Select,
  Selected,
  UnitKind,
} from "./bevy";
import { CityPanel } from "./city/CityPanel";
import { useDebug } from "./hooks";
import { ActionPanel } from "./hud/ActionPanel";
import { Banners, TileTooltip } from "./hud/Banners";
import { Leaders } from "./hud/Leaders";
import { Notifications } from "./hud/Notifications";
import { LaunchBar, TopBar, type ScreenId } from "./hud/TopBar";
import { Trackers } from "./hud/Trackers";
import { UnitPanel } from "./hud/UnitPanel";
import { RANKING_TABS, Rankings } from "./screens/Rankings";
import { REPORT_TABS, Reports } from "./screens/Reports";
import { Screen } from "./screens/Screen";
import { TechTree } from "./screens/TechTree";

/** Civilization: every screen is React over the game's entities. */
export function App() {
  const player = useSingle(Entity, With(Player));
  const [width] = useResource(UiSize);
  return player !== undefined && width > 0 && <Civilization />;
}

const TITLES: Record<ScreenId, string> = {
  tech: "Technology",
  reports: "Reports",
  rankings: "World Rankings",
};

function Civilization() {
  const [width, height] = useResource(UiSize);
  const research = useResource(Research);
  const selected = useResource(Selected);
  const cities = useQuery(Entity, With(City));
  const units = useQuery(Entity, With(UnitKind));
  const city = selected !== null ? cities.get(selected) : undefined;
  const unit = selected !== null ? units.get(selected) : undefined;
  const [screen, setScreen] = useState<ScreenId | null>(null);
  const [tabs, setTabs] = useState({
    reports: REPORT_TABS[0],
    rankings: RANKING_TABS[0],
  });
  const [busy, setBusy] = useState(false);

  const nextTurn = () => {
    if (busy) return;
    if (research === null) return setScreen("tech");
    setBusy(true);
    setTimeout(() => {
      trigger(NextTurn);
      setBusy(false);
    }, 650);
  };

  useMessage(KeyDown, (e) => {
    if (e.repeat) return;
    if (e.key === "Escape") {
      if (screen) setScreen(null);
      else trigger(Select, null);
    }
    if (e.key === "Enter" && !screen) nextTurn();
  });

  // Scripted steps for `--shoot` (see `shoot.rs`).
  useDebug("screen", (s) => setScreen(s === "none" ? null : (s as ScreenId)));
  useDebug("tab", (t) =>
    setTabs((tabs) =>
      REPORT_TABS.includes(t)
        ? { ...tabs, reports: t }
        : { ...tabs, rankings: t },
    ),
  );

  // The tech tree is wider than any window: its screen spans this one.
  const boxW = screen === "tech" ? width - 60 : Math.min(1280, width - 60);
  const boxH = height - 32 - 40;
  const label = busy
    ? "PLEASE WAIT"
    : research !== null
      ? "NEXT TURN"
      : "CHOOSE RESEARCH";

  return (
    <node style={{ width: "100%", height: "100%" }}>
      {!screen && (
        <>
          <Banners />
          <TileTooltip />
          {city !== undefined ? (
            <CityPanel key={city} city={city} />
          ) : (
            <>
              <LaunchBar onOpen={setScreen} research={research !== null} />
              <Trackers onResearch={() => setScreen("tech")} />
            </>
          )}
          <Leaders onOpen={() => setScreen("rankings")} />
          <Notifications />
          <ActionPanel label={label} busy={busy} onNext={nextTurn} />
          {unit !== undefined && <UnitPanel key={unit} unit={unit} />}
        </>
      )}
      {screen && (
        <Screen
          title={TITLES[screen]}
          width={boxW}
          height={boxH}
          tabs={
            screen === "reports"
              ? REPORT_TABS
              : screen === "rankings"
                ? RANKING_TABS
                : undefined
          }
          tab={screen === "reports" ? tabs.reports : tabs.rankings}
          onTab={(t) => setTabs((tabs) => ({ ...tabs, [screen]: t }))}
          onClose={() => setScreen(null)}
        >
          {screen === "tech" ? (
            <TechTree width={boxW} height={boxH} />
          ) : screen === "reports" ? (
            <Reports tab={tabs.reports} width={boxW} height={boxH} />
          ) : (
            <Rankings tab={tabs.rankings} />
          )}
        </Screen>
      )}
      <TopBar />
    </node>
  );
}
