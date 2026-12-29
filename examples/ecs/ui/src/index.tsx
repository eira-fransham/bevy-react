import { memo, useCallback, useState } from "react";
import {
  Entity,
  mount,
  trigger,
  useComponent,
  useRelationshipSources,
  useResource,
  useSingle,
  world,
  With,
} from "bevy-react";
import {
  Items,
  Inventory,
  MoveItem,
  Paused,
  Rename,
  Span,
  BagName,
  Bags,
} from "./bevy";

const SLOT_WIDTH = 12;
const BAG_HEIGHT = 40;

function App() {
  const inventory = useSingle(Entity, With(Inventory));
  const paused = useResource(Paused);
  const [moves, setMoves] = useState(0);
  const onMove = useCallback(() => setMoves((n) => n + 1), []);
  return (
    <node
      style={{ width: "100%", flexDirection: "column", padding: 16, gap: 4 }}
    >
      <text name="status">{`${paused ? "Paused" : "Running"}, moved: ${moves}`}</text>
      {inventory !== undefined && (
        <BagList inventory={inventory} onMove={onMove} />
      )}
    </node>
  );
}

function BagList({
  inventory,
  onMove,
}: {
  inventory: Entity;
  onMove: () => void;
}) {
  const bags = useRelationshipSources(Bags, inventory);
  return bags.map((bag) => <Bag key={bag} bag={bag} onMove={onMove} />);
}

function Bag({ bag, onMove }: { bag: Entity; onMove: () => void }) {
  const name = useComponent(BagName, bag);
  const items = useRelationshipSources(Items, bag);
  return (
    <node style={{ height: BAG_HEIGHT, alignItems: "center" }}>
      <button
        name={`rename ${bag}`}
        style={{ width: 120 }}
        onClick={() => trigger(Rename, { entity: bag, name: `${name}!` })}
      >
        <text name={`bag ${bag}`}>{name}</text>
      </button>
      <node style={{ height: "100%", flexGrow: 1 }}>
        {items.map((item) => (
          <Item key={item} item={item} bag={bag} onMove={onMove} />
        ))}
      </node>
    </node>
  );
}

/** Moves by one slot when it is clicked. */
const Item = memo(function Item({
  item,
  bag,
  onMove,
}: {
  item: Entity;
  bag: Entity;
  onMove: () => void;
}) {
  const span = useComponent(Span, item);
  if (!span) return null;
  return (
    <node
      name={`item ${item}`}
      style={{
        positionType: "absolute",
        left: span.start * SLOT_WIDTH,
        width: (span.end - span.start) * SLOT_WIDTH,
        height: BAG_HEIGHT - 4,
        backgroundColor: "#4a90d9",
        borderRadius: 4,
      }}
      onClick={() => {
        const start = world.get(Span, item)!.start + 1;
        trigger(MoveItem, { item, bag, start });
        onMove();
      }}
    />
  );
});

mount(<App />);
