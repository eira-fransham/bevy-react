# React reads the ECS

An inventory whose bags and items are entities. The React components read them
from the `World` with hooks, and send Bevy's own events back. See
[Reading the ECS](../../docs/guide/communication/ecs.md).

```sh
npm run build -w ecs
cargo run -p ecs
```

Click an item to move it, or a bag's name to rename the bag.

## Benchmark

```sh
npm run build:prod -w ecs
cargo run --release -p ecs -- --bench
```

It clicks 1,000 items, one after another, among 8 bags and 50 items, without a
window. A click is timed from the start of `Update` until React's commits are
applied, summed over the frames it takes until the item has moved. An idle
frame's time is what Bevy waits for React.

|                       | Click, median | Click, 95% | Frames until drawn | Idle, median |
| --------------------- | ------------- | ---------- | ------------------ | ------------ |
| V8                    | 0.160 ms      | 0.201 ms   | 1                  | 0.026 ms     |
| V8, copied state      | 0.286 ms      | 0.333 ms   | 2                  | 0.025 ms     |
| QuickJS               | 0.790 ms      | 0.851 ms   | 1                  | 0.026 ms     |
| QuickJS, copied state | 1.154 ms      | 1.220 ms   | 2                  | 0.025 ms     |

"Copied state" is the same UI without the hooks: a `#[react_event]` carries the
whole inventory whenever it changes, and a click sends a `#[react_message]`.

Each is the middle one of three runs, on an Apple M5 Pro with macOS 27.2, Bevy
0.20, `--release` and the production bundle, 2026-12-29.
