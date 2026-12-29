//! The frame rate, for the layers stress test's readout.

use std::time::Duration;

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use bevy::time::common_conditions::on_timer;
use bevy_react::ReactEcsAppExt;

pub struct FpsPlugin;

impl Plugin for FpsPlugin {
    fn build(&self, app: &mut App) {
        register_bindings(app);
        app.add_plugins(FrameTimeDiagnosticsPlugin::default())
            .add_systems(
                Update,
                measure_fps.run_if(on_timer(Duration::from_millis(250))),
            );
    }
}

/// Register this module's React bindings (shared with `--export-bindings`).
pub fn register_bindings(app: &mut App) {
    app.init_resource::<Fps>().register_react_resource::<Fps>();
}

/// Frames per second, smoothed, once there is a measurement.
#[derive(Resource, Reflect, Default)]
struct Fps(Option<f64>);

fn measure_fps(diagnostics: Res<DiagnosticsStore>, mut fps: ResMut<Fps>) {
    fps.0 = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed());
}
