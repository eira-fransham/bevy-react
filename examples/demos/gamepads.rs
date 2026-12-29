//! The gamepad page: Bevy's own gamepad messages, and an event that rumbles.

use std::time::Duration;

use bevy::input::gamepad::{
    GamepadAxisChangedEvent, GamepadButtonChangedEvent, GamepadRumbleIntensity,
    GamepadRumbleRequest,
};
use bevy::prelude::*;
use bevy_react::prelude::*;

/// On every gamepad, for the UI to find them by. `Gamepad` itself can't cross:
/// its fields are maps.
#[derive(Component, Reflect, Default)]
struct Controller;

/// Rumbles a gamepad.
#[derive(EntityEvent, Reflect)]
struct Rumble {
    entity: Entity,
    seconds: f32,
    /// `0..1`.
    strong: f32,
    /// `0..1`.
    weak: f32,
}

/// Shared by the live app and the `--export-bindings` exporter.
pub fn register_bindings(app: &mut App) {
    app.register_required_components::<Gamepad, Controller>();
    app.register_react_component::<Controller>()
        .register_react_component::<Name>()
        .register_react_message::<GamepadButtonChangedEvent>()
        .register_react_message::<GamepadAxisChangedEvent>()
        .register_react_event::<Rumble>()
        .add_observer(rumble);
}

fn rumble(rumble: On<Rumble>, mut requests: MessageWriter<GamepadRumbleRequest>) {
    requests.write(GamepadRumbleRequest::Add {
        gamepad: rumble.entity,
        duration: Duration::from_secs_f32(rumble.seconds),
        intensity: GamepadRumbleIntensity {
            strong_motor: rumble.strong,
            weak_motor: rumble.weak,
        },
    });
}
