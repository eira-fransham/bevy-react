//! Example consumer of the `bevy_react` library: one Bevy app whose UI is a React
//! app (see `ui/`), overlaid on a live 3D scene. A left-nav switches between the
//! demos; React shows the page's 3D scene with `trigger(SelectScene, …)` (the
//! ambient backdrop alone for `none`; a switch dips through it — see
//! `scene.rs`). Each scene is its own plugin:
//!
//!   * Ambient       — the permanent full-screen shader backdrop (a dark studio
//!     lit by two gel lights) behind every scene.
//!   * Space cubes   — glowing cubes orbiting and tumbling in space (the
//!     backdrop-filter demo's scene).
//!   * Cubes         — as many spinning cubes as the `CubeCount` resource says,
//!     which React shows and changes.
//!   * Bouncing ball — a ball whose position, velocity and bounces React reads
//!     from its components; each hit also paints an expanding ripple on the wall.
//!   * Crowded cubes — UI badges anchored to ~100 wandering 3D cubes on a plane.
//!
//! Pure-UI demos (Animations, Events, …) declare no scene and select `none`,
//! landing on Ambient.
//!
//! Run with:
//!
//!   npm install && npm run build -w demos   # build the React bundle
//!   cargo run -p bevy-react --example demos
//!
//! For hot reload, run `npm run watch -w demos` in another terminal and edit
//! the files under `ui/src/`.

mod camera;
mod clipboard;
mod cube;
mod filters;
mod gamepads;
mod page;
mod scene;
mod scenes;
mod sparkle;
mod spotlight;
mod units;
// Framebuffer capture (`--shoot`) drives Bevy's `Screenshot` + `save_to_disk`, both
// native-only; the whole module is excluded on web.
#[cfg(not(target_arch = "wasm32"))]
pub mod screenshot;

use std::path::PathBuf;

use bevy::prelude::*;
use bevy_react::UiSize;
use bevy_react::prelude::*;

use camera::CameraPlugin;
use scenes::ambient::AmbientScenePlugin;
use scenes::bouncing_ball::BouncingBallScenePlugin;
use scenes::crowded_cubes::CrowdedCubesScenePlugin;
use scenes::cubes::CubesScenePlugin;
use scenes::monitor::MonitorScenePlugin;
use scenes::named_pins::NamedPinsScenePlugin;
use scenes::space_cubes::SpaceCubesScenePlugin;

/// Generate a small plaid texture CPU-side and register it as `"checker"` in
/// [`bevy_react::RenderTargets`] — the app-owned **static** texture a
/// `backgroundImage` `{ texture }` source (or a `<portal>`) can display.
/// Painted once at startup; nothing ever renders into it.
fn register_host_textures(
    mut targets: ResMut<bevy_react::RenderTargets>,
    mut images: ResMut<Assets<Image>>,
) {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    const SIZE: u32 = 64;
    const CELL: u32 = 8;
    // A Lumen plaid (`ui/src/theme.ts`): two graphite checker tones + a cyan
    // grid line per band.
    const DARK: [u8; 4] = [0x11, 0x12, 0x18, 0xff];
    const LIGHT: [u8; 4] = [0x2a, 0x2d, 0x38, 0xff];
    const ACCENT: [u8; 4] = [0x5c, 0xd9, 0xff, 0xff];

    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = if x.is_multiple_of(CELL * 2) || y.is_multiple_of(CELL * 2) {
                ACCENT
            } else if ((x / CELL) + (y / CELL)).is_multiple_of(2) {
                DARK
            } else {
                LIGHT
            };
            data.extend_from_slice(&px);
        }
    }
    let image = Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let handle = images.add(image);
    targets.register("checker", handle);
}

/// The primary window descriptor, shared by every entry point.
pub fn window() -> Window {
    Window {
        title: "bevy-react · demos".to_string(),
        ..default()
    }
}

/// Build the demos `App`: DefaultPlugins (+ the React UI layer), the scene state,
/// the shared 3D camera, and every demo scene plugin. Shared by the native run,
/// the `--shoot` path, and the web entry.
pub fn build_app(window: Window, hot_reload: bool) -> App {
    // The bundle is built under this package (`ui/dist`), so anchor it at the
    // manifest dir rather than the default `ui/dist/app.js` (cwd-relative). Unused
    // on web (the page loads the bundle itself).
    let bundle = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ui/dist/app.js");

    // Our `CameraPlugin` (added below) provides the 3D camera that also renders the
    // UI. Inter is the app-wide default font (also registered by name, for
    // fallback lists); the rest are named families the UI selects per element
    // via `style={{ fontFamily: … }}` (Space Grotesk for display type,
    // JetBrains Mono for code — see `Fonts` in `ui/src/theme.ts`).
    let react_plugin = ReactUiPlugin::new(bundle)
        .hot_reload(hot_reload)
        .default_font("fonts/Inter-VariableFont_opsz,wght.ttf")
        .font("Inter", "fonts/Inter-VariableFont_opsz,wght.ttf")
        .font("Space Grotesk", "fonts/SpaceGrotesk-VariableFont_wght.ttf")
        .font(
            "JetBrains Mono",
            "fonts/JetBrainsMonoNL-VariableFont_wght.ttf",
        )
        .font("DancingScript", "fonts/DancingScript-VariableFont_wght.ttf")
        .cursor("hand", "cursor-hand.png", (0, 0));

    // On web, make the canvas track its parent (`<body>`, full-height via index.html)
    // so the view fills and follows the browser window. No-op on native.
    #[cfg(target_arch = "wasm32")]
    let window = Window {
        fit_canvas_to_parent: true,
        ..window
    };

    let window_plugin = WindowPlugin {
        primary_window: Some(window),
        ..default()
    };

    // Assets load from Bevy's default `assets/`: this crate's own folder on
    // native, the copy the web build serves next to the page on wasm.
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(window_plugin))
        // Every bevy-react plugin this build compiles in (all of them: the
        // `bevy-react` default features), with our configured bridge.
        .add_plugins(ReactPlugins.set(react_plugin))
        // The scene state + its dip; after DefaultPlugins (which brings StatesPlugin).
        .add_plugins(scene::ScenePlugin)
        // The shared 3D camera (auto-orbit + mouse-drag + wheel-zoom + per-scene reframe).
        .add_plugins(CameraPlugin)
        // The app-authored `<cube>` element (the "Custom elements" demo).
        .add_plugins(cube::CubePlugin)
        // The app-registered `sparkle` style (the "Custom styles" demo).
        .add_plugins(sparkle::SparklePlugin)
        // The app-registered `spotlight` style: the gallery chrome's cursor light.
        .add_plugins(spotlight::SpotlightPlugin)
        // Tab / Shift+Tab move the keyboard focus (the "Focus" demo). Bevy's
        // own plugin: bevy-react marks its UI roots as tab groups and leaves
        // the key to the app.
        .add_plugins(bevy::input_focus::tab_navigation::TabNavigationPlugin)
        .add_plugins((
            AmbientScenePlugin,
            CubesScenePlugin,
            BouncingBallScenePlugin,
            CrowdedCubesScenePlugin,
            MonitorScenePlugin,
            SpaceCubesScenePlugin,
            NamedPinsScenePlugin,
        ));
    // The devtools inspector (F12) needs no registration: `ReactUiPlugin`
    // auto-enables it in dev builds. Whether the panel is open persists in
    // `.bevy-react-devtools.json`, so it reopens where you left it.

    // A one-time host-generated texture the Background images demo displays
    // via `src: { texture: "checker" }` (the static-texture path — live
    // rendering belongs to `<portal>`).
    app.add_systems(Startup, register_host_textures);

    // Each scene's plugin registers its own bindings in `build` (as does
    // `ScenePlugin`); only the open page, the clipboard and the root font size
    // are left to register here.
    page::register_bindings(&mut app);
    clipboard::register_bindings(&mut app);
    gamepads::register_bindings(&mut app);
    units::register_bindings(&mut app);
    filters::register_bindings(&mut app);
    app
}

/// Build and run the app with the default window and hot reload enabled. The
/// shared normal-run path for both the native CLI and the web entry.
pub fn run() {
    build_app(window(), /* hot_reload */ true).run();
}

/// The gallery's state, without a window or the 3D scenes: for the tests, which
/// run the real UI over it. Three cubes stand in for the crowd.
#[cfg(not(target_arch = "wasm32"))]
pub fn headless() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
        .init_state::<scene::Scene>()
        .init_resource::<scene::SceneDip>();
    register_react_bindings(&mut app);
    let cubes = (0..3).map(|_| app.world_mut().spawn_empty().id()).collect();
    app.insert_resource(scenes::crowded_cubes::Cubes(cubes));
    // What `ReactUiPlugin` would add, with a window.
    bevy_react::ecs::register_builtin_types(&mut app);
    app.insert_resource(UiSize(Vec2::new(1280.0, 832.0)));
    app
}

/// Register every React binding across all demos, with the resources and the
/// observers behind them. Used by the `--export-bindings` exporter and the
/// headless tests, which don't add the demo plugins (so they can't register
/// their own bindings). The live app registers bindings via each
/// plugin's `build` instead. This must list the exact same set the plugins do,
/// so the generated TypeScript can never drift from the runtime.
#[cfg(not(target_arch = "wasm32"))]
pub fn register_react_bindings(app: &mut App) {
    // Feature elements type their JSX from here (`<svg>` and its shapes,
    // `<anchor>`, `<canvas>`, `<portal>`, `<surface>` — every compiled-in
    // `ReactPlugins` member).
    ReactPlugins::register_bindings(app);
    // The app's own `<cube>` element.
    cube::register_bindings(app);
    // The app's own `sparkle` and `spotlight` style properties.
    sparkle::register_bindings(app);
    spotlight::register_bindings(app);
    scene::register_bindings(app);
    page::register_bindings(app);
    filters::register_bindings(app);
    clipboard::register_bindings(app);
    gamepads::register_bindings(app);
    units::register_bindings(app);
    // `scenes::named_pins` is intentionally absent: it registers no bindings
    // (it reaches React entities via `ReactNodes`).
    scenes::ambient::register_bindings(app);
    scenes::cubes::register_bindings(app);
    scenes::bouncing_ball::register_bindings(app);
    scenes::crowded_cubes::register_bindings(app);
    scenes::monitor::register_bindings(app);
}
