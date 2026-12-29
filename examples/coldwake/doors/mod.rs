//! The far wall's machinery: the bulkhead (locked until the hack opens it),
//! the elevator (called to a floor from its panel) and the hack panel's
//! sparks when a lock attempt fails. Beyond the bulkhead runs a dark
//! corridor stub, behind the elevator doors a lit car — opening either
//! shows something.

use bevy::prelude::*;
use bevy_react::ReactEcsAppExt;

use crate::holo::{GlitchHolo, Surface};
use crate::layout::{BULKHEAD, BULKHEAD_SIZE, ELEVATOR, ELEVATOR_SIZE, HACK_PANEL, ROOM_MIN};
use crate::sound::{Cue, Play};
use crate::station::kit::{Build, Kit, PaintMaterial, glow};
use crate::station::{Burst, BurstKind, Flash, Flicker, Noise};

mod build;

/// The way to Concourse D.
#[derive(Resource, Reflect, Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Door {
    #[default]
    Locked,
    Unlocked,
    Open,
}

/// The freight elevator: where the car is, and where it was called to.
#[derive(Resource, Reflect, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lift {
    pub floor: u32,
    pub target: Option<u32>,
}

/// The bulkhead's lock was hacked open; open the door.
#[derive(Event, Reflect, Clone, Debug)]
pub struct UnlockDoor;

/// Call the elevator to a floor.
#[derive(Event, Reflect, Clone, Debug)]
pub struct CallElevator(pub u32);

/// A lock attempt failed; the panel shocks.
#[derive(Event, Reflect, Clone, Debug)]
pub struct HackShock;

/// The bulkhead's halves part this far (each), sliding into the wall.
const BULKHEAD_TRAVEL: f32 = 1.32;
/// The lock clunks, then the halves slide.
const BULKHEAD_CLUNK: f32 = 0.45;
const BULKHEAD_SLIDE: f32 = 1.6;
const ELEVATOR_TRAVEL: f32 = 1.0;
const ELEVATOR_DOORS: f32 = 1.0;
const ELEVATOR_RIDE: f32 = 2.5;
/// The door slabs sit inside the wall's thickness, so an open half
/// vanishes into it.
const DOOR_Z: f32 = ROOM_MIN.z - 0.12;

/// A sliding door half: its closed x and which way it opens.
#[derive(Component)]
struct Half {
    closed: f32,
    dir: f32,
    elevator: bool,
}

/// The bulkhead's state (shots and stasis fly through it once it's open).
#[derive(Resource)]
pub struct Bulkhead {
    /// Seconds since the unlock (`None` = still locked).
    since: Option<f32>,
    lock: Handle<StandardMaterial>,
}

impl Bulkhead {
    /// Whether the halves have parted enough to shoot through.
    pub fn is_open(&self) -> bool {
        self.since
            .is_some_and(|s| s > BULKHEAD_CLUNK + BULKHEAD_SLIDE * 0.6)
    }
}

#[derive(Resource)]
struct Elevator {
    phase: Phase,
    /// 0 = closed, 1 = open.
    doors: f32,
    car_light: Handle<StandardMaterial>,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Closing(u32),
    Riding(u32, f32),
    Opening(u32),
}

const CAR_LIGHT: LinearRgba = LinearRgba::rgb(2.4, 2.6, 2.6);

pub struct DoorsPlugin;

impl Plugin for DoorsPlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.init_resource::<Door>()
            .insert_resource(Lift {
                floor: 2,
                target: None,
            })
            .add_systems(Startup, build::build)
            .add_systems(Update, (open_bulkhead, run_elevator, slide_halves).chain())
            .add_observer(on_unlock)
            .add_observer(on_call)
            .add_observer(on_shock);
    }
}

pub fn register_bindings(app: &mut App) {
    app.register_react_resource::<Door>()
        .register_react_resource::<Lift>()
        .register_react_event::<UnlockDoor>()
        .register_react_event::<CallElevator>()
        .register_react_event::<HackShock>();
}

fn on_unlock(
    _: On<UnlockDoor>,
    mut door: ResMut<Door>,
    mut bulkhead: ResMut<Bulkhead>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    if *door != Door::Locked {
        return;
    }
    *door = Door::Unlocked;
    commands.trigger(Play(Cue::Unlock));
    bulkhead.since = Some(0.0);
    if let Some(mut m) = materials.get_mut(&bulkhead.lock) {
        m.emissive = LinearRgba::rgb(0.3, 5.0, 1.2);
    }
}

fn on_call(
    call: On<CallElevator>,
    mut lift: ResMut<Lift>,
    mut elevator: ResMut<Elevator>,
    mut noise: MessageWriter<Noise>,
    mut glitch: MessageWriter<GlitchHolo>,
    mut commands: Commands,
) {
    if lift.target.is_some() || lift.floor == call.0 {
        commands.trigger(Play(Cue::Deny));
        glitch.write(GlitchHolo(Surface::Elevator));
        return;
    }
    lift.target = Some(call.0);
    elevator.phase = Phase::Closing(call.0);
    commands.trigger(Play(Cue::Select));
    noise.write(Noise("elevatorDoors", ELEVATOR + Vec3::Y * 1.4));
}

fn on_shock(
    _: On<HackShock>,
    mut bursts: MessageWriter<Burst>,
    mut flashes: MessageWriter<Flash>,
    mut flicker: MessageWriter<Flicker>,
    mut glitch: MessageWriter<GlitchHolo>,
    mut commands: Commands,
) {
    commands.trigger(Play(Cue::Shock));
    glitch.write(GlitchHolo(Surface::Hack));
    let at = HACK_PANEL + Vec3::new(0.05, 1.32, 0.18);
    bursts.write(Burst {
        at,
        dir: Vec3::new(0.2, 0.4, 1.0),
        kind: BurstKind::Sparks,
    });
    flashes.write(Flash {
        at: at + Vec3::Z * 0.3,
        color: LinearRgba::rgb(1.0, 0.7, 0.4),
        intensity: 400_000.0,
        secs: 0.25,
    });
    flicker.write(Flicker {
        near: at,
        secs: 0.6,
    });
}

/// The bulkhead's run after the unlock: the clunk and a breath of steam
/// from the seam, then the slide.
fn open_bulkhead(
    time: Res<Time>,
    mut door: ResMut<Door>,
    mut bulkhead: ResMut<Bulkhead>,
    mut bursts: MessageWriter<Burst>,
    mut noise: MessageWriter<Noise>,
) {
    let Some(since) = bulkhead.since else {
        return;
    };
    let now = since + time.delta_secs();
    bulkhead.since = Some(now);
    if since < BULKHEAD_CLUNK * 0.6 && now >= BULKHEAD_CLUNK * 0.6 {
        for y in [0.4, 3.0] {
            bursts.write(Burst {
                at: BULKHEAD + Vec3::new(0.0, y, -0.05),
                dir: Vec3::Z,
                kind: BurstKind::Steam,
            });
        }
        noise.write(Noise("bulkheadOpen", BULKHEAD + Vec3::Y * 1.6));
    }
    if now >= BULKHEAD_CLUNK + BULKHEAD_SLIDE {
        door.set_if_neq(Door::Open);
    }
}

/// Close the doors, ride, open — one call at a time.
fn run_elevator(
    time: Res<Time>,
    mut lift: ResMut<Lift>,
    mut elevator: ResMut<Elevator>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut noise: MessageWriter<Noise>,
) {
    let dt = time.delta_secs();
    let step = dt / ELEVATOR_DOORS;
    let mut light = None;
    match elevator.phase {
        Phase::Idle => {}
        Phase::Closing(floor) => {
            elevator.doors = (elevator.doors - step).max(0.0);
            if elevator.doors == 0.0 {
                elevator.phase = Phase::Riding(floor, 0.0);
                noise.write(Noise("elevatorMove", ELEVATOR + Vec3::Y * 1.4));
            }
        }
        Phase::Riding(floor, t) => {
            let t = t + dt;
            // The car's light dims and stutters while it moves.
            let k = 0.35 + 0.25 * (t * 23.0).sin().abs();
            light = Some(CAR_LIGHT * k);
            if t >= ELEVATOR_RIDE {
                elevator.phase = Phase::Opening(floor);
                light = Some(CAR_LIGHT);
                noise.write(Noise("elevatorArrive", ELEVATOR + Vec3::Y * 1.4));
            } else {
                elevator.phase = Phase::Riding(floor, t);
            }
        }
        Phase::Opening(floor) => {
            elevator.doors = (elevator.doors + step).min(1.0);
            if elevator.doors == 1.0 {
                elevator.phase = Phase::Idle;
                *lift = Lift {
                    floor,
                    target: None,
                };
            }
        }
    }
    if let Some(light) = light
        && let Some(mut m) = materials.get_mut(&elevator.car_light)
    {
        m.emissive = light;
    }
}

/// Place every door half from its door's state.
fn slide_halves(
    bulkhead: Res<Bulkhead>,
    elevator: Res<Elevator>,
    mut halves: Query<(&Half, &mut Transform)>,
) {
    let ease = |k: f32| k * k * (3.0 - 2.0 * k);
    let bulk = bulkhead.since.map_or(0.0, |s| {
        ((s - BULKHEAD_CLUNK) / BULKHEAD_SLIDE).clamp(0.0, 1.0)
    });
    for (half, mut t) in &mut halves {
        let (k, travel) = if half.elevator {
            (elevator.doors, ELEVATOR_TRAVEL)
        } else {
            (bulk, BULKHEAD_TRAVEL)
        };
        let x = half.closed + half.dir * travel * ease(k);
        if t.translation.x != x {
            t.translation.x = x;
        }
    }
}
