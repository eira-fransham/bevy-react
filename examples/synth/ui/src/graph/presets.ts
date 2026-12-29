import type { Load, Module } from "../bevy";
import { type Kind, KINDS, type Of } from "./catalog";
import { type Box, arrange, cardBox } from "./model";

/** The patches the top bar loads, each with its tempo. They are laid out
 *  as Arrange would (so L moves nothing); cards pop in left to right, and
 *  Bevy plugs the wires in a moment later, so they grow out of cards that
 *  are already there. */

/** A module by name, with the knobs that differ from the catalog's. */
type Spec = {
  [K in Kind]: [name: string, kind: K, knobs?: Partial<Omit<Of<K>, "kind">>];
}[Kind];

export type Preset = {
  name: string;
  /** One line for the menu. */
  blurb: string;
  bpm: number;
  patch: Load;
  /** What the cards cover. */
  boxes: Box[];
};

/** A sequencer step's height for scale degree `n` (0 the root, 5 an octave
 *  up, 10 two): the sequencer snaps heights to minor pentatonic. */
const deg = (...ns: Of<"sequencer">["steps"]) =>
  ns.map((n) => n / 10) as unknown as Of<"sequencer">["steps"];

/** An oscillator's `tune` for `semis` from A2 (-12..12). */
const tune = (semis: number) => (semis + 12) / 24;

/** A beat lane from a bar drawn as `x` and `.`, sixteenths left to right. */
const lane = (bar: string) =>
  [...bar.replace(/ /g, "")].reduce(
    (m, c, i) => (c === "x" ? m | (1 << i) : m),
    0,
  );

/** `"a.0>b.1"`: module `a`'s output 0 into module `b`'s input 1. */
function preset(
  name: string,
  blurb: string,
  bpm: number,
  specs: Spec[],
  cables: string[],
): Preset {
  const modules = specs.map(([name, kind, knobs]) => ({
    name,
    module: { ...KINDS[kind].start, ...knobs } as Module,
  }));
  const wires = cables.map((cable) => {
    const [from, to] = cable.split(">").map((end) => {
      const [name, port] = end.split(".");
      return [modules.findIndex((m) => m.name === name), +port] as const;
    });
    const { outputs } = KINDS[modules[from[0]].module.kind];
    return { from, to, signal: outputs[from[1]].signal };
  });
  const places = arrange(
    // Arrange keeps the sources in this order.
    modules.map((m, i) => ({ id: i, kind: m.module.kind, y: i })),
    wires.map((w) => ({ from: w.from[0], to: w.to[0] })),
  );
  const right = Math.max(1, ...[...places.values()].map(([x]) => x));
  const placed = modules.map((m, i) => {
    const at = places.get(i)!;
    const entrance = 60 + (at[0] / right) * 420 + (i % 2) * 40;
    return { ...m, at, entrance };
  });
  return {
    name,
    blurb,
    bpm,
    patch: { modules: placed, wires },
    boxes: placed.map((m) => cardBox(m.module.kind, m.at)),
  };
}

export const PRESETS: Preset[] = [
  preset(
    "Night Drive",
    "A detuned saw arpeggio, dotted echoes, a kick",
    112,
    [
      ["clk", "clock", { div: 1 }],
      ["lfo", "lfo", { shape: 0, rate: 0.2, depth: 0.3 }],
      ["seq", "sequencer", { steps: deg(0, 3, 5, 6, 5, 3, 7, 6), mask: 0xff }],
      [
        "beat",
        "beat",
        {
          lanes: [
            lane("x... x... x... x..."),
            0,
            lane("..x. ..x. ..x. ..x."),
            0,
          ],
        },
      ],
      [
        "osc",
        "oscillator",
        { wave: 1, tune: tune(0), level: 0.8, detune: 0.5 },
      ],
      [
        "env",
        "envelope",
        { attack: 0, decay: 0.3, sustain: 0.12, release: 0.25 },
      ],
      ["kick", "drum", { voice: 0, tune: 0.3, decay: 0.3, level: 0.9 }],
      ["hat", "drum", { voice: 3, tune: 0.55, decay: 0.15, level: 0.6 }],
      ["flt", "filter", { mode: 0, cutoff: 0.36, res: 0.45, sweep: 0.55 }],
      ["vca", "vca", { gain: 1, curve: 0 }],
      ["dly", "delay", { time: 0.4, feedback: 0.4, mix: 0.28, sync: true }],
      ["mix", "mixer", { levels: [0.85, 0.75, 0.5, 0] }],
      ["rev", "reverb", { size: 0.55, damp: 0.45, mix: 0.25 }],
      ["out", "output", { volume: 0.8 }],
    ],
    [
      "clk.0>seq.0",
      "clk.0>beat.0",
      "seq.0>osc.0",
      "seq.1>env.0",
      "osc.0>flt.0",
      "env.0>flt.1",
      "lfo.0>flt.2",
      "flt.0>vca.0",
      "env.0>vca.1",
      "vca.0>dly.0",
      "beat.0>kick.0",
      "beat.2>hat.0",
      "dly.0>mix.0",
      "kick.0>mix.1",
      "hat.0>mix.2",
      "mix.0>rev.0",
      "rev.0>out.0",
      "rev.1>out.1",
    ],
  ),
  preset(
    "Acid Line",
    "A squelching, sliding bassline over a kick and claps",
    126,
    [
      ["clk", "clock", { div: 2, swing: 0.15 }],
      ["lfo", "lfo", { shape: 0, rate: 0.22, depth: 0.35 }],
      ["seq", "sequencer", { steps: deg(0, 5, 0, 3, 0, 6, 5, 4), mask: 0xff }],
      [
        "beat",
        "beat",
        {
          lanes: [
            lane("x... x... x... x..."),
            lane(".... x... .... x..."),
            lane(".xxx .xxx .xxx .xxx"),
            lane("x.xx x.x. xx.x x.xx"),
          ],
        },
      ],
      ["glide", "glide", { time: 0.22 }],
      ["kick", "drum", { voice: 0, tune: 0.35, decay: 0.35, level: 0.9 }],
      ["clap", "drum", { voice: 2, tune: 0.4, decay: 0.3, level: 0.7 }],
      ["hat", "drum", { voice: 3, tune: 0.6, decay: 0.08, level: 0.4 }],
      [
        "env",
        "envelope",
        { attack: 0, decay: 0.32, sustain: 0, release: 0.12 },
      ],
      [
        "osc",
        "oscillator",
        { wave: 1, tune: tune(-12), level: 0.9, detune: 0 },
      ],
      ["flt", "filter", { mode: 0, cutoff: 0.26, res: 0.82, sweep: 0.62 }],
      ["vca", "vca", { gain: 1, curve: 0 }],
      ["mix", "mixer", { levels: [0.8, 0.8, 0.5, 0.3] }],
      ["rev", "reverb", { size: 0.35, damp: 0.5, mix: 0.15 }],
      ["out", "output", { volume: 0.7 }],
    ],
    [
      "clk.0>seq.0",
      "clk.0>beat.0",
      "seq.0>glide.0",
      "glide.0>osc.0",
      "beat.0>kick.0",
      "beat.1>clap.0",
      "beat.2>hat.0",
      "beat.3>env.0",
      "osc.0>flt.0",
      "env.0>flt.1",
      "lfo.0>flt.2",
      "flt.0>vca.0",
      "env.0>vca.1",
      "vca.0>mix.0",
      "kick.0>mix.1",
      "clap.0>mix.2",
      "hat.0>mix.3",
      "mix.0>rev.0",
      "rev.0>out.0",
      "rev.1>out.1",
    ],
  ),
  preset(
    "Boom Bap",
    "A swung beat and a round bass, a small room",
    88,
    [
      ["clk", "clock", { div: 2, swing: 0.55 }],
      ["seq", "sequencer", { steps: deg(0, 0, 3, 3, 2, 2, 4, 3), mask: 0xff }],
      [
        "beat",
        "beat",
        {
          lanes: [
            lane("x... ...x ..x. ...."),
            lane(".... x... .... x..."),
            lane("x.x. x.x. x.x. x.x."),
            lane("x..x ...x ..x. ..x."),
          ],
        },
      ],
      [
        "osc",
        "oscillator",
        { wave: 1, tune: tune(-12), level: 1, detune: 0.1 },
      ],
      [
        "env",
        "envelope",
        { attack: 0.05, decay: 0.4, sustain: 0.3, release: 0.2 },
      ],
      ["kick", "drum", { voice: 0, tune: 0.28, decay: 0.45, level: 0.95 }],
      ["snare", "drum", { voice: 1, tune: 0.45, decay: 0.35, level: 0.75 }],
      ["hat", "drum", { voice: 3, tune: 0.45, decay: 0.1, level: 0.45 }],
      ["flt", "filter", { mode: 0, cutoff: 0.3, res: 0.25, sweep: 0.35 }],
      ["vca", "vca", { gain: 1, curve: 0 }],
      ["mix", "mixer", { levels: [0.85, 0.65, 0.35, 0.7] }],
      ["rev", "reverb", { size: 0.3, damp: 0.6, mix: 0.18 }],
      ["out", "output", { volume: 0.8 }],
    ],
    [
      "clk.0>seq.0",
      "clk.0>beat.0",
      "seq.0>osc.0",
      "beat.3>env.0",
      "beat.0>kick.0",
      "beat.1>snare.0",
      "beat.2>hat.0",
      "osc.0>flt.0",
      "env.0>flt.1",
      "flt.0>vca.0",
      "env.0>vca.1",
      "kick.0>mix.0",
      "snare.0>mix.1",
      "hat.0>mix.2",
      "vca.0>mix.3",
      "mix.0>rev.0",
      "rev.0>out.0",
      "rev.1>out.1",
    ],
  ),
  preset(
    "Dub Chords",
    "Minor sevenths in a long echo, a kick, a little hiss",
    118,
    [
      ["clk", "clock", { div: 1, swing: 0.2 }],
      ["seq", "sequencer", { steps: deg(5, 5, 5, 5, 7, 7, 7, 7), mask: 0xff }],
      ["lfo", "lfo", { shape: 0, rate: 0.2, depth: 0.45 }],
      [
        "beat",
        "beat",
        {
          lanes: [
            lane("x... x... x... x..."),
            0,
            lane("..x. ..x. ..x. ..x."),
            lane("..x. .... ..x. ...."),
          ],
        },
      ],
      [
        "root",
        "oscillator",
        { wave: 1, tune: tune(-12), level: 1, detune: 0.15 },
      ],
      [
        "sev",
        "oscillator",
        { wave: 1, tune: tune(-2), level: 0.85, detune: 0.15 },
      ],
      [
        "third",
        "oscillator",
        { wave: 1, tune: tune(3), level: 0.85, detune: 0.15 },
      ],
      [
        "env",
        "envelope",
        { attack: 0.02, decay: 0.4, sustain: 0, release: 0.3 },
      ],
      ["kick", "drum", { voice: 0, tune: 0.25, decay: 0.45, level: 0.75 }],
      ["hat", "drum", { voice: 3, tune: 0.4, decay: 0.35, level: 0.4 }],
      ["hiss", "noise", { color: 1, level: 0.3 }],
      ["keys", "mixer", { levels: [1, 0.9, 0.9, 0] }],
      ["flt", "filter", { mode: 0, cutoff: 0.45, res: 0.35, sweep: 0.35 }],
      ["vca", "vca", { gain: 1, curve: 0 }],
      ["dly", "delay", { time: 0.4, feedback: 0.62, mix: 0.45, sync: true }],
      ["mix", "mixer", { levels: [1, 0.7, 0.5, 0.05] }],
      ["rev", "reverb", { size: 0.85, damp: 0.55, mix: 0.35 }],
      ["out", "output", { volume: 0.8 }],
    ],
    [
      "clk.0>seq.0",
      "clk.0>beat.0",
      "seq.0>root.0",
      "seq.0>sev.0",
      "seq.0>third.0",
      "root.0>keys.0",
      "sev.0>keys.1",
      "third.0>keys.2",
      "keys.0>flt.0",
      "beat.3>env.0",
      "env.0>flt.1",
      "lfo.0>flt.2",
      "flt.0>vca.0",
      "env.0>vca.1",
      "vca.0>dly.0",
      "beat.0>kick.0",
      "beat.2>hat.0",
      "dly.0>mix.0",
      "kick.0>mix.1",
      "hat.0>mix.2",
      "hiss.0>mix.3",
      "mix.0>rev.0",
      "rev.0>out.0",
      "rev.1>out.1",
    ],
  ),
  preset(
    "Jungle",
    "A chopped break at 172 and a rolling reese bass",
    172,
    [
      ["clk", "clock", { div: 2 }],
      ["lfo", "lfo", { shape: 0, rate: 0.35, depth: 0.5 }],
      ["seq", "sequencer", { steps: deg(0, 0, 0, 0, 0, 0, 4, 3), mask: 0xff }],
      [
        "beat",
        "beat",
        {
          lanes: [
            lane("x.x. .... ..x. ...."),
            lane(".... x... .... x..."),
            lane(".... ...x .x.. ...x"),
            lane("x... .... ..x. ...."),
          ],
        },
      ],
      [
        "osc",
        "oscillator",
        { wave: 1, tune: tune(-12), level: 0.9, detune: 0.9 },
      ],
      [
        "env",
        "envelope",
        { attack: 0, decay: 0.5, sustain: 0.7, release: 0.55 },
      ],
      ["kick", "drum", { voice: 0, tune: 0.35, decay: 0.3, level: 0.9 }],
      ["snare", "drum", { voice: 1, tune: 0.55, decay: 0.35, level: 0.8 }],
      ["ghost", "drum", { voice: 1, tune: 0.6, decay: 0.15, level: 0.35 }],
      ["hat", "drum", { voice: 3, tune: 0.7, decay: 0.12, level: 0.4 }],
      ["flt", "filter", { mode: 0, cutoff: 0.33, res: 0.3, sweep: 0.3 }],
      ["vca", "vca", { gain: 1, curve: 0 }],
      ["drums", "mixer", { levels: [0.8, 0.8, 0.6, 0.5] }],
      ["mix", "mixer", { levels: [1, 0.72, 0, 0] }],
      ["rev", "reverb", { size: 0.4, damp: 0.5, mix: 0.15 }],
      ["out", "output", { volume: 0.88 }],
    ],
    [
      "clk.0>seq.0",
      "clk.0>beat.0",
      "seq.0>osc.0",
      "beat.3>env.0",
      "osc.0>flt.0",
      "env.0>flt.1",
      "lfo.0>flt.2",
      "flt.0>vca.0",
      "env.0>vca.1",
      "beat.0>kick.0",
      "beat.1>snare.0",
      "beat.2>ghost.0",
      "seq.1>hat.0",
      "kick.0>drums.0",
      "snare.0>drums.1",
      "ghost.0>drums.2",
      "hat.0>drums.3",
      "drums.0>mix.0",
      "vca.0>mix.1",
      "mix.0>rev.0",
      "rev.0>out.0",
      "rev.1>out.1",
    ],
  ),
  preset(
    "Half Time",
    "Sliding 808s, wandering hats, a clap on three, a dark bell",
    140,
    [
      ["clk", "clock", { div: 2 }],
      ["seq", "sequencer", { steps: deg(0, 0, 0, 0, 0, 0, 2, 3), mask: 0xff }],
      [
        "melody",
        "sequencer",
        { steps: deg(10, 9, 9, 8, 7, 8, 8, 6), mask: 0xff },
      ],
      [
        "beat",
        "beat",
        {
          lanes: [
            lane("x... ...x ..x. ...."),
            lane(".... .... x... ...."),
            lane("x.x. x.xx x.x. xxxx"),
            lane("x..x ..x. x..x ..x."),
          ],
        },
      ],
      ["wander", "lfo", { shape: 3, rate: 0.75, depth: 0.12 }],
      ["glide", "glide", { time: 0.35 }],
      ["sub", "oscillator", { wave: 2, tune: tune(-12), level: 1, detune: 0 }],
      [
        "senv",
        "envelope",
        { attack: 0, decay: 0.8, sustain: 0, release: 0.55 },
      ],
      [
        "bell",
        "oscillator",
        { wave: 3, tune: tune(12), level: 0.8, detune: 0 },
      ],
      ["benv", "envelope", { attack: 0, decay: 0.4, sustain: 0, release: 0.4 }],
      ["clap", "drum", { voice: 2, tune: 0.45, decay: 0.45, level: 0.8 }],
      ["hat", "drum", { voice: 3, tune: 0.65, decay: 0.06, level: 0.6 }],
      ["flt", "filter", { mode: 0, cutoff: 0.28, res: 0.2, sweep: 0.4 }],
      ["svca", "vca", { gain: 1, curve: 0 }],
      ["bvca", "vca", { gain: 1, curve: 1 }],
      ["dly", "delay", { time: 0.8, feedback: 0.4, mix: 0.3, sync: true }],
      ["mix", "mixer", { levels: [0.9, 0.75, 0.55, 0.85] }],
      ["rev", "reverb", { size: 0.6, damp: 0.5, mix: 0.25 }],
      ["out", "output", { volume: 0.75 }],
    ],
    [
      "clk.0>seq.0",
      "clk.0>melody.0",
      "clk.0>beat.0",
      "seq.0>glide.0",
      "glide.0>sub.0",
      "beat.0>senv.0",
      "sub.0>flt.0",
      "senv.0>flt.1",
      "flt.0>svca.0",
      "senv.0>svca.1",
      "melody.0>bell.0",
      "beat.3>benv.0",
      "bell.0>bvca.0",
      "benv.0>bvca.1",
      "bvca.0>dly.0",
      "beat.1>clap.0",
      "beat.2>hat.0",
      "wander.0>hat.1",
      "svca.0>mix.0",
      "clap.0>mix.1",
      "hat.0>mix.2",
      "dly.0>mix.3",
      "mix.0>rev.0",
      "rev.0>out.0",
      "rev.1>out.1",
    ],
  ),
  preset(
    "Arcade",
    "An 8-bit loop: a square lead, a triangle bass",
    150,
    [
      ["clk", "clock", { div: 1 }],
      ["vib", "lfo", { shape: 0, rate: 0.78, depth: 0.12 }],
      [
        "lead",
        "sequencer",
        { steps: deg(5, 6, 8, 10, 9, 8, 7, 8), mask: 0xff },
      ],
      ["bass", "sequencer", { steps: deg(0, 5, 0, 5, 3, 8, 4, 9), mask: 0xff }],
      [
        "beat",
        "beat",
        {
          lanes: [
            lane("x... ..x. x... ...."),
            lane(".... x... .... x..."),
            lane("x.x. x.x. x.x. x.x."),
            0,
          ],
        },
      ],
      ["sq", "oscillator", { wave: 2, tune: tune(12), level: 0.9, detune: 0 }],
      [
        "env",
        "envelope",
        { attack: 0, decay: 0.35, sustain: 0.6, release: 0.1 },
      ],
      ["tri", "oscillator", { wave: 3, tune: tune(-12), level: 1, detune: 0 }],
      ["kick", "drum", { voice: 0, tune: 0.55, decay: 0.2, level: 0.8 }],
      ["snare", "drum", { voice: 1, tune: 0.7, decay: 0.3, level: 0.9 }],
      ["hat", "drum", { voice: 3, tune: 0.75, decay: 0.08, level: 0.6 }],
      ["vca", "vca", { gain: 1, curve: 0 }],
      ["dly", "delay", { time: 0.2, feedback: 0.25, mix: 0.22, sync: true }],
      ["drums", "mixer", { levels: [0.8, 1, 0.7, 0] }],
      ["mix", "mixer", { levels: [0.75, 0.45, 0.9, 0] }],
      ["out", "output", { volume: 0.8 }],
    ],
    [
      "clk.0>lead.0",
      "clk.0>bass.0",
      "clk.0>beat.0",
      "lead.0>sq.0",
      "vib.0>sq.1",
      "lead.1>env.0",
      "sq.0>vca.0",
      "env.0>vca.1",
      "vca.0>dly.0",
      "bass.0>tri.0",
      "beat.0>kick.0",
      "beat.1>snare.0",
      "beat.2>hat.0",
      "kick.0>drums.0",
      "snare.0>drums.1",
      "hat.0>drums.2",
      "dly.0>mix.0",
      "tri.0>mix.1",
      "drums.0>mix.2",
      "mix.0>out.0",
    ],
  ),
  preset(
    "Electro",
    "A tuned 808 kick playing the bassline, claps, robot stabs",
    126,
    [
      ["clk", "clock", { div: 2, swing: 0.1 }],
      ["bass", "sequencer", { steps: deg(0, 0, 0, 5, 0, 3, 0, 4), mask: 0xff }],
      [
        "riff",
        "sequencer",
        { steps: deg(5, 8, 5, 10, 9, 5, 7, 5), mask: 0xff },
      ],
      [
        "beat",
        "beat",
        {
          lanes: [
            lane("x... ..x. ..x. .x.."),
            lane(".... x... .... x..."),
            lane("x.x. x.xx x.x. x.xx"),
            lane("..x. ..x. .x.. x..."),
          ],
        },
      ],
      // TUNE 0.3675 is 55 Hz: the bassline's A.
      ["kick", "drum", { voice: 0, tune: 0.3675, decay: 0.7, level: 0.95 }],
      ["clap", "drum", { voice: 2, tune: 0.5, decay: 0.4, level: 0.75 }],
      ["hat", "drum", { voice: 3, tune: 0.6, decay: 0.07, level: 0.45 }],
      ["osc", "oscillator", { wave: 1, tune: tune(0), level: 1, detune: 0.3 }],
      ["env", "envelope", { attack: 0, decay: 0.3, sustain: 0, release: 0.15 }],
      ["flt", "filter", { mode: 0, cutoff: 0.48, res: 0.6, sweep: 0.5 }],
      ["vca", "vca", { gain: 1, curve: 0 }],
      ["dly", "delay", { time: 0.4, feedback: 0.35, mix: 0.25, sync: true }],
      ["mix", "mixer", { levels: [0.5, 0.75, 0.55, 1] }],
      ["rev", "reverb", { size: 0.35, damp: 0.5, mix: 0.15 }],
      ["out", "output", { volume: 0.75 }],
    ],
    [
      "clk.0>bass.0",
      "clk.0>riff.0",
      "clk.0>beat.0",
      "beat.0>kick.0",
      "bass.0>kick.1",
      "beat.1>clap.0",
      "beat.2>hat.0",
      "riff.0>osc.0",
      "beat.3>env.0",
      "osc.0>flt.0",
      "env.0>flt.1",
      "flt.0>vca.0",
      "env.0>vca.1",
      "vca.0>dly.0",
      "kick.0>mix.0",
      "clap.0>mix.1",
      "hat.0>mix.2",
      "dly.0>mix.3",
      "mix.0>rev.0",
      "rev.0>out.0",
      "rev.1>out.1",
    ],
  ),
  preset(
    "Music Box",
    "Plucked triangles, echoes and a large plate",
    96,
    [
      ["clk", "clock", { div: 1 }],
      [
        "seq",
        "sequencer",
        { steps: deg(5, 7, 9, 10, 9, 7, 8, 6), mask: 0b10110111 },
      ],
      ["lfo", "lfo", { shape: 0, rate: 0.8, depth: 0.06 }],
      ["osc", "oscillator", { wave: 3, tune: tune(3), level: 1, detune: 0 }],
      [
        "env",
        "envelope",
        { attack: 0, decay: 0.38, sustain: 0, release: 0.35 },
      ],
      ["vca", "vca", { gain: 1, curve: 1 }],
      ["dly", "delay", { time: 0.8, feedback: 0.45, mix: 0.32, sync: true }],
      ["rev", "reverb", { size: 0.82, damp: 0.25, mix: 0.45 }],
      ["out", "output", { volume: 1 }],
    ],
    [
      "clk.0>seq.0",
      "seq.0>osc.0",
      "lfo.0>osc.1",
      "seq.1>env.0",
      "osc.0>vca.0",
      "env.0>vca.1",
      "vca.0>dly.0",
      "dly.0>rev.0",
      "rev.0>out.0",
      "rev.1>out.1",
    ],
  ),
  preset(
    "Tide",
    "A drone in fifths, swelling under a slow sweep",
    64,
    [
      ["lfo", "lfo", { shape: 0, rate: 0.1, depth: 0.75 }],
      ["drift", "lfo", { shape: 1, rate: 0.3, depth: 0.12 }],
      [
        "osa",
        "oscillator",
        { wave: 1, tune: tune(-7), level: 0.8, detune: 0.5 },
      ],
      [
        "osb",
        "oscillator",
        { wave: 1, tune: tune(0), level: 0.6, detune: 0.4 },
      ],
      ["nse", "noise", { color: 2, level: 0.35 }],
      ["mix", "mixer", { levels: [0.7, 0.55, 0.35, 0] }],
      ["flt", "filter", { mode: 0, cutoff: 0.4, res: 0.42, sweep: 0 }],
      ["dly", "delay", { time: 1, feedback: 0.5, mix: 0.3, sync: true }],
      ["rev", "reverb", { size: 0.95, damp: 0.3, mix: 0.6 }],
      ["out", "output", { volume: 0.7 }],
    ],
    [
      "drift.0>osb.1",
      "osa.0>mix.0",
      "osb.0>mix.1",
      "nse.0>mix.2",
      "mix.0>flt.0",
      "lfo.0>flt.2",
      "flt.0>dly.0",
      "dly.0>rev.0",
      "rev.0>out.0",
      "rev.1>out.1",
    ],
  ),
  preset("Empty", "Start from nothing", 112, [], []),
];
