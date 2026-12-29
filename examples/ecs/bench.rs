//! `cargo run --release -p ecs -- --bench`: how long a click takes to become
//! commits, and what React costs a frame in which nothing happens.

use std::time::{Duration, Instant};

use bevy::app::RunFixedMainLoop;
use bevy::prelude::*;
use bevy_react::prelude::*;
use bevy_react::{JsEngine, ReactApplySet, ReactSyncStats};
use ecs::{Items, bundle, click, headless, node};

const WARM_UP: usize = 100;
const FRAMES: usize = 1000;

/// The frame's part from the start of `Update` until React's commits are
/// applied.
#[derive(Resource)]
struct Timer {
    started: Instant,
    took: Duration,
}

pub fn run() {
    println!("{FRAMES} clicks, then {FRAMES} idle frames, in ms\n");
    println!(
        "| Engine | Click, median | Click, 95% | Click, longest | Frames until drawn | Idle, median | Idle, 95% |"
    );
    println!("| --- | --- | --- | --- | --- | --- | --- |");
    for &engine in JsEngine::COMPILED {
        measure(engine);
    }
}

fn measure(engine: JsEngine) {
    let react = ReactUiPlugin::new(bundle())
        .engine(engine)
        .hot_reload(false);
    let mut app = headless(react);
    app.insert_resource(Timer {
        started: Instant::now(),
        took: Duration::ZERO,
    })
    // Right before `Update`.
    .add_systems(
        RunFixedMainLoop,
        (|mut timer: ResMut<Timer>| timer.started = Instant::now())
            .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
    )
    .add_systems(
        Update,
        (|mut timer: ResMut<Timer>| timer.took = timer.started.elapsed()).after(ReactApplySet),
    );
    app.update();
    while node(&mut app, "status").is_none() {
        app.update();
    }

    let mut all = app.world_mut().query::<&Items>();
    let items: Vec<_> = all
        .iter(app.world())
        .flat_map(|items| items.iter())
        .collect();
    let mut clicks = Vec::new();
    let mut frames = 0;
    for i in 0..WARM_UP + FRAMES {
        let name = format!("item {}", items[i % items.len()].to_bits());
        let element = node(&mut app, &name).unwrap();
        let left = |app: &App| app.world().get::<Node>(element).unwrap().left;
        let before = left(&app);
        click(&mut app, &name);
        let (mut took, mut needed) = (Duration::ZERO, 0);
        while left(&app) == before {
            app.update();
            took += app.world().resource::<Timer>().took;
            needed += 1;
        }
        if i >= WARM_UP {
            clicks.push(took);
            frames = frames.max(needed);
        }
    }

    let mut idle = Vec::new();
    for i in 0..WARM_UP + FRAMES {
        app.update();
        if i >= WARM_UP {
            idle.push(app.world().resource::<ReactSyncStats>().waited);
        }
    }

    clicks.sort();
    idle.sort();
    println!(
        "| {engine:?} | {} | {} | {} | {frames} | {} | {} |",
        at(&clicks, 0.5),
        at(&clicks, 0.95),
        at(&clicks, 1.0),
        at(&idle, 0.5),
        at(&idle, 0.95),
    );
}

/// The time at `quantile` of `sorted`, in ms.
fn at(sorted: &[Duration], quantile: f64) -> String {
    let index = ((sorted.len() - 1) as f64 * quantile).round() as usize;
    format!("{:.3}", sorted[index].as_secs_f64() * 1000.0)
}
