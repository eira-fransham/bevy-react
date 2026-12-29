//! The objectives, the logs he finds, and the save station's records.

use bevy::prelude::*;

use super::bench::{Circuit, Gear};
use super::items::Pack;
use super::{Bought, Gun, InHand, Locator, Suit};
use crate::doors::Door;
use crate::layout::Destination;
use crate::sound::{Cue, Play};

/// Which step of the story he is at, and where it leads. It follows from the
/// first thing he hasn't done yet, in whatever order he gets to them.
#[derive(Resource, Reflect, Clone, Copy, PartialEq, Debug)]
pub struct Objective {
    pub step: u32,
    pub to: Destination,
}

impl Default for Objective {
    fn default() -> Self {
        Self {
            step: 0,
            to: Destination::Store,
        }
    }
}

pub(super) fn follow_story(
    bought: Res<Bought>,
    door: Res<Door>,
    gear: Query<(&Gear, &Circuit)>,
    mut objective: ResMut<Objective>,
) {
    let upgraded = || {
        gear.iter()
            .any(|(gear, circuit)| *gear == Gear::Cutter && circuit.upgraded())
    };
    let (step, to) = if !bought.0 {
        (0, Destination::Store)
    } else if !upgraded() {
        (1, Destination::Bench)
    } else if *door == Door::Locked {
        (2, Destination::Bulkhead)
    } else {
        (3, Destination::Elevator)
    };
    objective.set_if_neq(Objective { step, to });
}

/// A log found on the deck.
#[derive(Component, Reflect, Clone, PartialEq, Debug)]
pub struct Log {
    pub title: String,
    pub from: String,
    /// Audio logs play a garbled transmission; the text is its transcript.
    pub audio: bool,
    pub text: String,
    pub read: bool,
}

#[derive(EntityEvent, Reflect, Clone, Debug)]
pub struct ReadLog(pub Entity);

/// The story the showroom hints at. Eurydice Station mines ice on a gas
/// giant's moon for Halden Ice & Ore; something stopped the shift change on
/// Concourse C. All names and text here are our own.
const LOGS: [(&str, &str, bool, &str); 5] = [
    (
        "SHIFT ROSTER 7-C",
        "Concourse C Supervisor",
        false,
        "Night crew short four again. Petrov and the Wan sisters reported to medical with the headaches, \
         Abara never clocked in. Ice output down 30% on the week. If Halden asks, it's the drills.",
    ),
    (
        "WORK ORDER 2291",
        "Facilities",
        false,
        "Bulkhead C-D lock rejecting every badge since 02:14. Manual override sits behind the panel \
         left of the frame: three tumblers, rotary. Do NOT force it while the panel is live.",
    ),
    (
        "STORE LEDGER",
        "Concourse C Store",
        false,
        "Every medpack in the district sold in six hours. Air canisters gone by noon. \
         Nobody bought ammunition. Nobody needed to, yet.",
    ),
    (
        "MESSAGE FROM DECK 3",
        "Dr. Ines Varga",
        true,
        "Okafor, if this reaches you — don't trust the elevator logs. The refinery isn't empty. \
         We sealed ourselves in the control room. Bring cutter cells. Bring all of them.",
    ),
    (
        "HALDEN PRIORITY",
        "Halden Ice & Ore",
        true,
        "Engineer T. Okafor: your contract obliges you to restore Concourse D access. \
         Station quarantine is a precaution. Production resumes at the next shift.",
    ),
];

pub(super) fn spawn_logs(mut commands: Commands) {
    commands.spawn_batch(LOGS.map(|(title, from, audio, text)| Log {
        title: title.into(),
        from: from.into(),
        audio,
        text: text.into(),
        read: false,
    }));
}

pub(super) fn read_log(read: On<ReadLog>, mut logs: Query<&mut Log>) {
    if let Ok(mut log) = logs.get_mut(read.0)
        && !log.read
    {
        log.read = true;
    }
}

/// A record at the save station.
#[derive(Component, Reflect, Clone, PartialEq, Debug)]
pub struct Save {
    pub id: u32,
    /// Station time, "04:12:33".
    pub time: String,
    /// The [`Objective::step`] he was at.
    pub step: u32,
}

/// What a [`Save`] brings back. The room itself doesn't rewind: where he
/// stands, the doors and the elevator stay as they are.
#[derive(Component)]
pub(super) struct Record {
    suit: Suit,
    pack: Pack,
    hand: InHand,
    locator: Locator,
    bought: Bought,
    gear: Vec<(Entity, Circuit, Option<Gun>)>,
    read: Vec<Entity>,
}

/// Write a record, at this station time.
#[derive(Event, Reflect, Clone, Debug)]
pub struct SaveGame(pub String);

#[derive(EntityEvent, Reflect, Clone, Debug)]
pub struct LoadGame(pub Entity);

#[expect(clippy::too_many_arguments, reason = "a record copies the whole game")]
pub(super) fn save(
    save: On<SaveGame>,
    suit: Res<Suit>,
    pack: Res<Pack>,
    hand: Res<InHand>,
    locator: Res<Locator>,
    bought: Res<Bought>,
    objective: Res<Objective>,
    gear: Query<(Entity, &Circuit, Option<&Gun>)>,
    logs: Query<(Entity, &Log)>,
    saves: Query<&Save>,
    mut commands: Commands,
) {
    commands.spawn((
        Save {
            id: saves.iter().map(|save| save.id).max().unwrap_or(0) + 1,
            time: save.0.clone(),
            step: objective.step,
        },
        Record {
            suit: suit.clone(),
            pack: pack.clone(),
            hand: *hand,
            locator: *locator,
            bought: *bought,
            gear: gear
                .iter()
                .map(|(e, circuit, gun)| (e, circuit.clone(), gun.cloned()))
                .collect(),
            read: logs
                .iter()
                .filter(|(_, l)| l.read)
                .map(|(e, _)| e)
                .collect(),
        },
    ));
    commands.trigger(Play(Cue::Save));
}

#[expect(clippy::too_many_arguments, reason = "a record holds the whole game")]
pub(super) fn load(
    load: On<LoadGame>,
    records: Query<&Record>,
    mut suit: ResMut<Suit>,
    mut pack: ResMut<Pack>,
    mut hand: ResMut<InHand>,
    mut locator: ResMut<Locator>,
    mut bought: ResMut<Bought>,
    mut gear: Query<(&mut Circuit, Option<&mut Gun>)>,
    mut logs: Query<(Entity, &mut Log)>,
    mut commands: Commands,
) {
    let Ok(record) = records.get(load.0) else {
        return;
    };
    if suit.vacuum != record.suit.vacuum {
        commands.trigger(Play(if record.suit.vacuum {
            Cue::HoloOpen
        } else {
            Cue::HoloClose
        }));
    }
    suit.set_if_neq(record.suit.clone());
    pack.set_if_neq(record.pack.clone());
    hand.set_if_neq(record.hand);
    locator.set_if_neq(record.locator);
    *bought = record.bought;
    for (entity, circuit, gun) in &record.gear {
        let Ok((mut c, g)) = gear.get_mut(*entity) else {
            continue;
        };
        c.set_if_neq(circuit.clone());
        if let (Some(mut g), Some(gun)) = (g, gun) {
            g.set_if_neq(gun.clone());
        }
    }
    for (entity, mut log) in &mut logs {
        let read = record.read.contains(&entity);
        if log.read != read {
            log.read = read;
        }
    }
    commands.trigger(Play(Cue::Save));
}
