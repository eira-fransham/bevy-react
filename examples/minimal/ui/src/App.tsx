import { useState } from "react";
import { BevyStyle } from "bevy-react/jsx";

// Read Bevy's World with hooks, and change it by triggering events:
//
//   import { trigger, useComponent, useResource } from "bevy-react";
//   import { Health, Heal, Score } from "./bevy";
//   const score = useResource(Score);
//   const health = useComponent(Health, player);
//   trigger(Heal, { entity: player, amount: 10 });
//
// Register the types in Rust with `register_react_resource` and its siblings,
// then run `npm run bevy:generate` to (re)create src/bevy.ts.

export function App() {
  const [count, setCount] = useState(0);

  return (
    <node style={appStyle}>
      <text style={titleStyle}>Hello from bevy-react</text>
      <button
        style={btnStyle}
        hoverStyle={btnHover}
        pressStyle={btnPress}
        onClick={() => setCount((c) => c + 1)}
      >
        <text style={btnTextStyle}>{`Clicked ${count} times`}</text>
      </button>
    </node>
  );
}

const appStyle: BevyStyle = {
  width: "100%",
  height: "100%",
  flexDirection: "column",
  justifyContent: "center",
  alignItems: "center",
  gap: 16,
  padding: 24,
  backgroundColor: "#1e1e2e",
};

const titleStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 28,
  fontWeight: "bold",
};

const btnStyle: BevyStyle = {
  padding: { horizontal: 18, vertical: 10 },
  borderRadius: 8,
  backgroundColor: "#313244",
  justifyContent: "center",
  alignItems: "center",
};

const btnHover: BevyStyle = {
  backgroundColor: "#89b4fa",
};

const btnPress: BevyStyle = {
  backgroundColor: "#5a7fd6",
};

const btnTextStyle: BevyStyle = {
  color: "#cdd6f4",
  fontSize: 16,
  fontWeight: "bold",
};
