//! The menu's sound, synthesized in code at startup — no audio files: seven
//! UI blips React plays ([`PlaySfx`], see `ui/src/sound.ts`) and a low looping
//! drone, under the volumes in [`Settings`].
//!
//! Every sound renders (`synth.rs`) into a buffer of samples held by a
//! [`Synth`] asset, which bevy_audio plays like a decoded file (a custom
//! `Decodable`, so no codec feature is needed).

mod synth;

use std::sync::Arc;
use std::time::Duration;

use bevy::audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source};
use bevy::prelude::*;
use bevy_react::ReactEcsAppExt;

use crate::settings::Settings;
use synth::{RATE, SFX, drone};

/// A sound restarted within this many seconds of itself is dropped: a quick
/// sweep over a list would otherwise stack its `hover`s into a buzz.
const RETRIGGER: f64 = 0.04;
/// Seconds the drone takes to fade in at startup.
const FADE_IN: f32 = 4.0;

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.add_audio_source::<Synth>()
            .add_systems(Startup, synthesize)
            .add_systems(Update, drone_level);
    }
}

/// A UI sound.
#[derive(Reflect, Clone, Copy, PartialEq, Debug)]
pub enum Sfx {
    Hover,
    Click,
    Back,
    Tab,
    Error,
    Confirm,
    Boot,
}

#[derive(Event, Reflect)]
struct PlaySfx(Sfx);

/// The sound's bindings (shared with the `--export-bindings` path).
pub fn register_bindings(app: &mut App) {
    app.register_react_event::<PlaySfx>().add_observer(play);
}

/// The UI sounds: which, its sound, when it last started (the retrigger guard).
#[derive(Resource)]
struct Bank(Vec<(Sfx, Handle<Synth>, f64)>);

/// The looping drone's player.
#[derive(Component)]
struct Drone;

/// Render every sound and start the drone.
fn synthesize(mut commands: Commands, mut synths: ResMut<Assets<Synth>>) {
    let bank = SFX
        .iter()
        .map(|&(name, render)| (name, synths.add(Synth::new(1, render())), f64::NEG_INFINITY))
        .collect();
    commands.insert_resource(Bank(bank));
    commands.spawn((
        AudioPlayer(synths.add(Synth::new(2, drone()))),
        // Silent until `drone_level` fades it in.
        PlaybackSettings::LOOP.with_volume(bevy::audio::Volume::SILENT),
        Drone,
    ));
}

fn play(
    ev: On<PlaySfx>,
    mut bank: ResMut<Bank>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    mut commands: Commands,
) {
    let Some((_, sound, last)) = bank.0.iter_mut().find(|(sfx, ..)| *sfx == ev.0) else {
        return;
    };
    let now = time.elapsed_secs_f64();
    if now - *last < RETRIGGER {
        return;
    }
    *last = now;
    // ponytail: without an audio device bevy never plays (nor despawns) these;
    // a session's worth of inert entities, no per-frame cost.
    commands.spawn((
        AudioPlayer(sound.clone()),
        PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(
            settings.master * settings.sfx / 1e4,
        )),
    ));
}

/// The drone follows master × music live, faded in over the first seconds.
/// Compare-before-write, so a settled drone is never touched.
fn drone_level(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    mut drone: Query<&mut AudioSink, With<Drone>>,
) {
    let level = settings.master * settings.music / 1e4 * (time.elapsed_secs() / FADE_IN).min(1.0);
    for mut sink in &mut drone {
        if sink.volume().to_linear() != level {
            sink.set_volume(bevy::audio::Volume::Linear(level));
        }
    }
}

/// A synthesized sound: interleaved samples at [`RATE`], played from memory.
#[derive(Asset, TypePath, Clone)]
struct Synth {
    channels: ChannelCount,
    samples: Arc<[f32]>,
}

impl Synth {
    fn new(channels: u16, samples: Vec<f32>) -> Self {
        Self {
            channels: ChannelCount::new(channels).unwrap(),
            samples: samples.into(),
        }
    }
}

impl Decodable for Synth {
    type Decoder = Playhead;

    fn decoder(&self) -> Playhead {
        Playhead(self.clone(), 0)
    }
}

/// A [`Synth`] playing: the sound and its next sample.
struct Playhead(Synth, usize);

impl Iterator for Playhead {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sample = self.0.samples.get(self.1).copied();
        self.1 += 1;
        sample
    }
}

impl Source for Playhead {
    /// One span: the whole buffer, then `Some(0)` once played out.
    fn current_span_len(&self) -> Option<usize> {
        let len = self.0.samples.len();
        Some(if self.1 < len { len } else { 0 })
    }

    fn channels(&self) -> ChannelCount {
        self.0.channels
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
