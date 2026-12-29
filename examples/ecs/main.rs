use bevy::prelude::*;
use bevy_react::prelude::*;

fn main() {
    let mut args = std::env::args().skip(1);
    // `npm run bevy:generate -w ecs`.
    if args.next().as_deref() == Some("--export-bindings") {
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
    app.add_plugins(DefaultPlugins)
        .add_plugins(ecs::react(ecs::bundle(), None))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(Camera2d);
        });
    ecs::model(&mut app);
    app.run();
}
