#[cfg(not(target_arch = "wasm32"))]
mod bench;

use bevy::prelude::*;
use bevy_react::prelude::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let command = args.next();
    #[cfg(not(target_arch = "wasm32"))]
    if command.as_deref() == Some("--bench") {
        bench::run();
        return;
    }
    // `npm run bevy:generate -w ecs`.
    if command.as_deref() == Some("--export-bindings") {
        let path = args
            .next()
            .expect("--export-bindings requires an output path");
        let mut app = App::new();
        ecs::register_types(&mut app);
        app.export_react_typescript(&path)
            .expect("failed to write TypeScript bindings");
        println!("wrote React bindings to {path}");
        return;
    }

    let mut app = App::new();
    let window = Window {
        title: "bevy-react · ecs".into(),
        // The web build's canvas fills the page (`ui/index.html`).
        fit_canvas_to_parent: true,
        ..default()
    };
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(window),
        ..default()
    }))
    .add_plugins(ReactUiPlugin::new(ecs::bundle()))
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn(Camera2d);
    });
    ecs::model(&mut app);
    app.run();
}
