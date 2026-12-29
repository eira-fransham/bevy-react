import { useComponent, useQuery, useResource } from "bevy-react";
import { Civic, History, Research, Studied, Tech } from "../bevy";
import { plural, turnsLeft, usePlayer } from "../game";
import { C, OWNS_POINTER, panel } from "../theme";
import { Icon, type IconName } from "../ui/Icon";
import { Header, Medallion } from "../ui/kit";

const WIDTH = 300;

/** The research and civic in progress, under the launch bar. */
export function Trackers({ onResearch }: { onResearch: () => void }) {
  const history = useComponent(History, usePlayer());
  const techs = useQuery([Tech, Studied]);
  const research = useResource(Research);
  const civic = useResource(Civic);
  if (!history) return null;
  const science = history.science.at(-1)!;
  const culture = history.culture.at(-1)!;
  const [tech, studied = 0] = (research !== null && techs.get(research)) || [];
  return (
    <node
      style={{
        positionType: "absolute",
        left: 12,
        top: 100,
        width: WIDTH,
        flexDirection: "column",
        gap: 8,
      }}
    >
      {tech ? (
        <Tracker
          title="Research"
          color={C.science}
          icon={tech.icon}
          name={tech.name}
          progress={studied / tech.cost}
          detail={plural(turnsLeft(tech.cost, studied, science), "turn")}
          hint={`Boost: ${tech.boost}`}
          onClick={onResearch}
        />
      ) : (
        <Tracker
          title="Research"
          color={C.science}
          icon="science"
          name="Choose a research"
          progress={0}
          detail="Your scholars are idle"
          onClick={onResearch}
        />
      )}
      <Tracker
        title="Civic"
        color={C.culture}
        icon="culture"
        name={civic.name}
        progress={civic.progress / civic.cost}
        detail={plural(turnsLeft(civic.cost, civic.progress, culture), "turn")}
      />
    </node>
  );
}

function Tracker({
  title,
  color,
  icon,
  name,
  progress,
  detail,
  hint,
  onClick,
}: {
  title: string;
  color: string;
  icon: IconName;
  name: string;
  progress: number;
  detail: string;
  hint?: string;
  onClick?: () => void;
}) {
  return (
    <node
      onClick={onClick}
      style={{
        ...panel,
        flexDirection: "column",
        padding: { horizontal: 10, top: 7, bottom: 9 },
        gap: 6,
      }}
      hoverStyle={onClick ? { borderColor: C.gold } : OWNS_POINTER}
    >
      <Header color={color}>{title}</Header>
      <node style={{ flexDirection: "row", alignItems: "center", gap: 10 }}>
        <Medallion size={52} progress={progress} ring={color}>
          <Icon name={icon} size={22} color={color} />
        </Medallion>
        <node style={{ flexDirection: "column", gap: 2 }}>
          <text style={{ fontSize: 14, fontWeight: "semibold", color: C.text }}>
            {name}
          </text>
          <text style={{ fontSize: 12, color }}>{detail}</text>
          {hint && (
            <text style={{ width: WIDTH - 90, fontSize: 11, color: C.muted }}>
              {hint}
            </text>
          )}
        </node>
      </node>
    </node>
  );
}
