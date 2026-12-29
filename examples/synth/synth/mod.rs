//! The patch, audible. Whenever what the patch is made of changes (its
//! modules, their knobs, the wires, the transport, but never where a module
//! is), this module resolves it into a running
//! order and hands it to the audio thread, where [`engine`] plays it one
//! sample at a time. The audio thread picks up the latest patch at the top
//! of each block without ever waiting for the main thread, and tells it
//! where its transport is: the sound is the clock the step lights and the
//! wires' pulses show ([`Playhead`]).

mod drums;
mod effects;
mod engine;
mod voices;

use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source};
// `std`'s panics on the web.
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy_react::ReactEcsAppExt;
use bevy_react::animations::{AnimationSet, SharedId, SharedValues};

use crate::graph::{Leaving, Module, Transport, Wire};
use engine::{Engine, INS, Kind, OUTS, Params, Patch, RATE, SLOTS, Spec};

/// Drive this shared value of the UI's from the sound: its step lights read
/// it.
#[derive(Event, Reflect, Clone, Debug)]
pub struct DriveLights {
    pub value: u32,
}

/// Frames rendered per block: the audio thread checks for a new patch this
/// often (about 5 ms).
const BLOCK: usize = 256;

/// The latest patch and how many have been posted.
type Mailbox = Mutex<(u64, Arc<Patch>)>;

#[derive(Resource)]
struct Post(Arc<Mailbox>);

/// Where the audio thread's transport was when the device last asked for
/// sound, and how long that sound waits to be heard.
#[derive(Clone, Copy)]
struct Rendered {
    steps: f64,
    playing: bool,
    bpm: f32,
    at: Instant,
    /// The device's period: it asks for the next one as it starts playing
    /// the last, so what it gets now plays a period later.
    lag: f64,
}

/// The audio thread writes it on each request, never waiting.
#[derive(Resource, Clone, Default)]
struct Heard(Arc<Mutex<Option<Rendered>>>);

/// The transport as the screen shows it — the UI's step lights and the
/// wires' pulses: where the sound is, or with no sound (`--shoot`) a clock of
/// its own.
#[derive(Resource, Default)]
pub struct Playhead {
    /// Eighth notes into the two-bar loop.
    pub steps: f32,
    playing: bool,
    bpm: f32,
    lights: Option<SharedId>,
}

pub struct SynthPlugin {
    /// Off for `--shoot`: captures stay silent.
    pub audible: bool,
}

impl Plugin for SynthPlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        let mailbox = Arc::new(Mailbox::default());
        let heard = Heard::default();
        app.add_audio_source::<Live>()
            .insert_resource(Post(mailbox.clone()))
            .insert_resource(heard.clone())
            .init_resource::<Playhead>()
            .add_observer(drive_lights)
            .add_systems(PostUpdate, post.run_if(patch_changed))
            .add_systems(
                Update,
                show_transport
                    .after(AnimationSet::Tick)
                    .before(AnimationSet::Apply),
            );
        if self.audible {
            app.add_systems(
                Startup,
                move |mut commands: Commands, mut live: ResMut<Assets<Live>>| {
                    let live = live.add(Live(mailbox.clone(), heard.clone()));
                    commands.spawn(AudioPlayer(live));
                },
            );
        }
    }
}

pub fn register_bindings(app: &mut App) {
    app.register_react_event::<DriveLights>();
}

fn drive_lights(drive: On<DriveLights>, mut playhead: ResMut<Playhead>) {
    playhead.lights = Some(drive.value);
}

/// What changes the sound: a knob, a card on its way out, a wire.
type PatchChange = Or<(Changed<Module>, Added<Leaving>, Changed<Wire>)>;

fn patch_changed(
    changed: Query<(), PatchChange>,
    modules: RemovedComponents<Module>,
    wires: RemovedComponents<Wire>,
    transport: Res<Transport>,
) -> bool {
    !changed.is_empty() || !modules.is_empty() || !wires.is_empty() || transport.is_changed()
}

/// Hand the patch to the audio thread.
fn post(
    modules: Query<(Entity, &Module), Without<Leaving>>,
    wires: Query<&Wire>,
    transport: Res<Transport>,
    post: Res<Post>,
    mut playhead: ResMut<Playhead>,
) {
    // The screen's own clock restarts with the sound's (on play and on a
    // new tempo); it shows only while nothing is heard.
    if transport.playing && (!playhead.playing || transport.bpm != playhead.bpm) {
        playhead.steps = 0.0;
    }
    playhead.playing = transport.playing;
    playhead.bpm = transport.bpm;
    let modules: Vec<_> = modules.iter().map(|(id, module)| (id, *module)).collect();
    let wires: Vec<_> = wires.iter().copied().collect();
    let patch = Arc::new(resolve(&modules, &wires, &transport));
    let mut mailbox = post.0.lock().unwrap();
    *mailbox = (mailbox.0 + 1, patch);
}

/// Where the sound is, in eighth notes into the two-bar loop: the rendered
/// transport aged to now, less the wait to be heard (a restart shows its
/// downbeat until it is).
fn heard_steps(r: &Rendered, now: Instant) -> f32 {
    let mut steps = r.steps;
    if r.playing {
        let age = now.saturating_duration_since(r.at).as_secs_f64() - r.lag;
        steps = (steps + age * r.bpm as f64 / 30.0).max(0.0);
    }
    (steps % 16.0) as f32
}

/// Every frame, before the animations apply: the step lights and the
/// wires' pulses show where the sound is — or, while no audio thread
/// renders (`--shoot`, no device), a clock of their own.
fn show_transport(
    time: Res<Time>,
    heard: Res<Heard>,
    mut playhead: ResMut<Playhead>,
    mut values: ResMut<SharedValues>,
) {
    let now = Instant::now();
    let rendered = heard.0.lock().ok().and_then(|r| *r);
    let t = &mut *playhead;
    match rendered.filter(|r| now.saturating_duration_since(r.at) < Duration::from_millis(500)) {
        Some(r) => t.steps = heard_steps(&r, now),
        None if t.playing => {
            t.steps = (t.steps + time.delta_secs() * t.bpm.max(1.0) / 30.0) % 16.0;
        }
        None => {}
    }
    if let Some(id) = t.lights
        && values.get(id) != Some(t.steps)
    {
        values.set(id, t.steps);
    }
}

/// The patch as the engine runs it: knobs in slots, wires as indexes,
/// modules upstream first. What is left of a feedback loop runs in any
/// order and reads its sources' previous sample.
fn resolve(modules: &[(Entity, Module)], wires: &[Wire], transport: &Transport) -> Patch {
    let index: HashMap<Entity, usize> = modules
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, i))
        .collect();
    let mut inputs = vec![[None; INS]; modules.len()];
    let mut wiring = Vec::new();
    for Wire { from, to, .. } in wires {
        let (Some(&source), Some(&target)) = (index.get(&from.module), index.get(&to.module))
        else {
            continue;
        };
        let port = from.port as usize;
        if let Some(slot) = inputs[target].get_mut(to.port as usize)
            && port < OUTS
        {
            *slot = Some((source, port));
            wiring.push((from.module, port, to.module, to.port));
        }
    }
    wiring.sort();
    let mut hasher = DefaultHasher::new();
    wiring.hash(&mut hasher);

    // Kahn's algorithm over "feeds".
    let n = modules.len();
    let mut waiting: Vec<usize> = inputs
        .iter()
        .map(|ins| ins.iter().flatten().count())
        .collect();
    let mut ready: VecDeque<usize> = (0..n).filter(|&i| waiting[i] == 0).collect();
    let mut order = Vec::with_capacity(n);
    let mut placed = vec![false; n];
    while order.len() < n {
        // Stuck in a feedback loop: cut it where the most inputs are ready.
        let next = ready.pop_front().or_else(|| {
            (0..n)
                .filter(|&i| !placed[i])
                .max_by_key(|&i| (inputs[i].iter().flatten().count() - waiting[i], n - i))
        });
        let Some(i) = next else { break };
        if placed[i] {
            continue;
        }
        placed[i] = true;
        order.push(i);
        for (j, ins) in inputs.iter().enumerate() {
            for _ in ins.iter().flatten().filter(|(from, _)| *from == i) {
                waiting[j] -= 1;
                if waiting[j] == 0 && !placed[j] {
                    ready.push_back(j);
                }
            }
        }
    }

    let mut rank = vec![0; n];
    for (r, &i) in order.iter().enumerate() {
        rank[i] = r;
    }
    let modules = order
        .iter()
        .map(|&i| {
            let (id, module) = &modules[i];
            let (kind, params) = module.slots();
            Spec {
                id: *id,
                kind,
                params,
                inputs: inputs[i].map(|src| src.map(|(from, port)| (rank[from], port))),
            }
        })
        .collect();
    Patch {
        modules,
        playing: transport.playing,
        bpm: transport.bpm,
        wiring: hasher.finish(),
    }
}

impl Module {
    /// Its kind and its knobs, in the order the engine reads them.
    fn slots(self) -> (Kind, Params) {
        fn first<const N: usize>(kind: Kind, knobs: [f32; N]) -> (Kind, Params) {
            let mut slots = [0.0; SLOTS];
            slots[..N].copy_from_slice(&knobs);
            (kind, slots)
        }
        match self {
            Self::Clock { div, swing } => first(Kind::Clock, [div as f32, swing]),
            Self::Sequencer { steps, mask } => {
                let mut slots = [mask as f32; SLOTS];
                slots[..steps.len()].copy_from_slice(&steps);
                (Kind::Sequencer, slots)
            }
            Self::Beat { lanes } => first(Kind::Beat, lanes.map(|lane| lane as f32)),
            Self::Oscillator {
                wave,
                tune,
                level,
                detune,
            } => first(Kind::Oscillator, [wave as f32, tune, level, detune]),
            Self::Noise { color, level } => first(Kind::Noise, [color as f32, level]),
            Self::Lfo { shape, rate, depth } => first(Kind::Lfo, [shape as f32, rate, depth]),
            Self::Drum {
                voice,
                tune,
                decay,
                level,
            } => first(Kind::Drum, [voice as f32, tune, decay, level]),
            Self::Envelope {
                attack,
                decay,
                sustain,
                release,
            } => first(Kind::Envelope, [attack, decay, sustain, release]),
            Self::Filter {
                mode,
                cutoff,
                res,
                sweep,
            } => first(Kind::Filter, [mode as f32, cutoff, res, sweep]),
            Self::Vca { gain, curve } => first(Kind::Vca, [gain, curve as f32]),
            Self::Glide { time } => first(Kind::Glide, [time]),
            Self::Mixer { levels } => first(Kind::Mixer, levels),
            Self::Delay {
                time,
                feedback,
                mix,
                sync,
            } => first(Kind::Delay, [time, feedback, mix, sync as u8 as f32]),
            Self::Reverb { size, damp, mix } => first(Kind::Reverb, [size, damp, mix]),
            Self::Output { volume } => first(Kind::Output, [volume]),
        }
    }
}

/// The synth as bevy_audio plays it: a never-ending source fed by the
/// mailbox.
#[derive(Asset, TypePath, Clone)]
struct Live(Arc<Mailbox>, Heard);

impl Decodable for Live {
    type Decoder = Voice;

    fn decoder(&self) -> Voice {
        Voice {
            mailbox: self.0.clone(),
            heard: self.1.clone(),
            asked: Instant::now(),
            rendered: Instant::now(),
            seen: 0,
            engine: Engine::default(),
            block: vec![0.0; BLOCK * 2],
            at: BLOCK * 2,
        }
    }
}

struct Voice {
    mailbox: Arc<Mailbox>,
    heard: Heard,
    /// When the device last asked for sound, and when a block was last
    /// rendered.
    asked: Instant,
    rendered: Instant,
    /// The last patch taken from the mailbox.
    seen: u64,
    engine: Engine,
    block: Vec<f32>,
    at: usize,
}

impl Iterator for Voice {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.at == self.block.len() {
            // Never wait for the main thread: if it holds the lock, the
            // new patch is taken a block later.
            let posted = self.mailbox.try_lock().ok().and_then(|mailbox| {
                (mailbox.0 != self.seen).then(|| (mailbox.0, mailbox.1.clone()))
            });
            if let Some((seen, patch)) = posted {
                self.seen = seen;
                self.engine.post(patch);
            }
            // The device pulls a period at a time, a burst of blocks: one
            // after a pause starts its next request.
            let now = Instant::now();
            if now - self.rendered > Duration::from_millis(2) {
                let lag = (now - self.asked).as_secs_f64().min(0.2);
                self.asked = now;
                if let Ok(mut heard) = self.heard.0.try_lock() {
                    let (steps, playing, bpm) = self.engine.transport();
                    *heard = Some(Rendered {
                        steps,
                        playing,
                        bpm,
                        at: now,
                        lag,
                    });
                }
            }
            self.engine.render(&mut self.block);
            self.rendered = Instant::now();
            self.at = 0;
        }
        self.at += 1;
        Some(self.block[self.at - 1])
    }
}

impl Source for Voice {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{Signal, Socket};

    fn wire(from: Entity, to: Entity, port: u32) -> Wire {
        let socket = |module, output, port| Socket {
            module,
            output,
            port,
        };
        Wire {
            from: socket(from, true, 0),
            to: socket(to, false, port),
            signal: Signal::Audio,
        }
    }

    /// Sources run before what they feed, whatever order the modules come
    /// in, and a feedback loop still places every module once.
    #[test]
    fn upstream_runs_first() {
        let mut world = World::new();
        let [out, mix, dly, osc] = [(); 4].map(|()| world.spawn_empty().id());
        let patch = resolve(
            &[
                (out, Module::Output { volume: 1.0 }),
                (mix, Module::Mixer { levels: [1.0; 4] }),
                (
                    dly,
                    Module::Delay {
                        time: 0.5,
                        feedback: 0.5,
                        mix: 0.5,
                        sync: false,
                    },
                ),
                (
                    osc,
                    Module::Oscillator {
                        wave: 0,
                        tune: 0.5,
                        level: 1.0,
                        detune: 0.0,
                    },
                ),
            ],
            &[
                wire(osc, mix, 0),
                wire(dly, mix, 1),
                wire(mix, dly, 0),
                wire(mix, out, 0),
            ],
            &Transport {
                playing: true,
                bpm: 120.0,
            },
        );
        assert_eq!(patch.modules.len(), 4);
        let at = |id| patch.modules.iter().position(|m| m.id == id).unwrap();
        assert!(at(osc) < at(mix) && at(mix) < at(out));
        // The output's input points at the mixer's new place.
        assert_eq!(patch.modules[at(out)].inputs[0], Some((at(mix), 0)));
    }

    /// The lights show where the sound is heard: the device's period after
    /// it took the sound, a restart's downbeat until the restart is heard,
    /// a paused transport where it stopped.
    #[test]
    fn the_lights_show_what_is_heard() {
        let at = Instant::now();
        let r = Rendered {
            steps: 15.5,
            playing: true,
            bpm: 120.0,
            at,
            lag: 0.05,
        };
        // Four eighths a second: 15.5 + 0.25 × 4, round the loop.
        let later = heard_steps(&r, at + Duration::from_millis(300));
        assert!((later - 0.5).abs() < 1e-3, "{later}");
        let restarted = Rendered { steps: 0.01, ..r };
        assert_eq!(heard_steps(&restarted, at), 0.0);
        let paused = Rendered {
            steps: 37.5,
            playing: false,
            ..r
        };
        assert_eq!(heard_steps(&paused, at + Duration::from_secs(1)), 5.5);
    }

    /// The audio thread tells the screen where its transport is when the
    /// device comes back for more, and how long it was away.
    #[test]
    fn a_request_reports_the_transport() {
        let patch = Patch {
            playing: true,
            bpm: 120.0,
            ..Patch::default()
        };
        let mailbox = Arc::new(Mailbox::new((1, Arc::new(patch))));
        let heard = Heard::default();
        let mut voice = Live(mailbox, heard.clone()).decoder();
        // A period's burst of blocks, a pause, the next request.
        voice.by_ref().take(BLOCK * 2 * 8).for_each(drop);
        assert!(heard.0.lock().unwrap().is_none());
        std::thread::sleep(Duration::from_millis(10));
        voice.next();
        let r = heard.0.lock().unwrap().unwrap();
        assert!(
            r.playing && r.steps > 0.0 && r.lag >= 0.01,
            "{} {}",
            r.steps,
            r.lag
        );
    }
}
