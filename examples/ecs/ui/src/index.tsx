import { memo, useCallback, useState } from "react";
import {
  mount,
  trigger,
  useComponent,
  useRelationship,
  useResource,
  useSingle,
  world,
  type Entity,
} from "bevy-react";
import {
  Clips,
  Composition,
  MoveClip,
  Playing,
  Rename,
  Span,
  TrackName,
  Tracks,
} from "./bevy";

const PIXELS_PER_BEAT = 12;
const TRACK_HEIGHT = 40;

function App() {
  const composition = useSingle(Composition);
  const playing = useResource(Playing);
  const [moves, setMoves] = useState(0);
  const onMove = useCallback(() => setMoves((n) => n + 1), []);
  return (
    <node
      style={{ width: "100%", flexDirection: "column", padding: 16, gap: 4 }}
    >
      <text name="status">{`${playing ? "Playing" : "Stopped"}, moved: ${moves}`}</text>
      {composition !== undefined && (
        <TrackList composition={composition} onMove={onMove} />
      )}
    </node>
  );
}

function TrackList({
  composition,
  onMove,
}: {
  composition: Entity;
  onMove: () => void;
}) {
  const tracks = useRelationship(Tracks, composition);
  return tracks.map((track) => (
    <Track key={track} track={track} onMove={onMove} />
  ));
}

function Track({ track, onMove }: { track: Entity; onMove: () => void }) {
  const name = useComponent(TrackName, track);
  const clips = useRelationship(Clips, track);
  return (
    <node style={{ height: TRACK_HEIGHT, alignItems: "center" }}>
      <button
        name={`rename ${track}`}
        style={{ width: 120 }}
        onClick={() => trigger(Rename, { entity: track, name: `${name}!` })}
      >
        <text name={`track ${track}`}>{name}</text>
      </button>
      <node style={{ height: "100%", flexGrow: 1 }}>
        {clips.map((clip) => (
          <Clip key={clip} clip={clip} track={track} onMove={onMove} />
        ))}
      </node>
    </node>
  );
}

/** Moves by one beat when it is clicked. */
const Clip = memo(function Clip({
  clip,
  track,
  onMove,
}: {
  clip: Entity;
  track: Entity;
  onMove: () => void;
}) {
  const span = useComponent(Span, clip);
  if (!span) return null;
  return (
    <node
      name={`clip ${clip}`}
      style={{
        positionType: "absolute",
        left: span.start * PIXELS_PER_BEAT,
        width: (span.end - span.start) * PIXELS_PER_BEAT,
        height: TRACK_HEIGHT - 4,
        backgroundColor: "#4a90d9",
        borderRadius: 4,
      }}
      onClick={() => {
        const start = world.get(Span, clip)!.start + 1;
        trigger(MoveClip, { clip, track, start });
        onMove();
      }}
    />
  );
});

mount(<App />);
