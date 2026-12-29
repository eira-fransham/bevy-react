//! The gallery's entry points: the app, `--export-bindings` and `--shoot`. The
//! app itself is in `lib.rs`.

#[cfg(not(target_arch = "wasm32"))]
use bevy::prelude::*;
use demos::run;
#[cfg(not(target_arch = "wasm32"))]
use demos::screenshot;
#[cfg(not(target_arch = "wasm32"))]
use demos::{build_app, register_react_bindings, window};

/// Web entry. `wasm-bindgen --target web` wires this as the module's start, so the
/// loader's `await init()` builds and starts the Bevy app — installing
/// `globalThis.__bevyHost` (in `ReactUiPlugin::build`) before the page then loads
/// `vendor.js` + `app.js` (see `examples/demos/ui/index.html`).
#[cfg(target_arch = "wasm32")]
fn main() {
    run();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use bevy::window::WindowResolution;
    use bevy_react::ReactAppExt;

    // `cargo run -p bevy-react --example demos -- --export-bindings <path>` writes the TypeScript
    // bindings instead of running the app, keeping `ui/src/bevy.ts` in sync
    // with the Rust types. It needs only the registrations, so
    // it skips DefaultPlugins/ReactUiPlugin (no window, no JS runtime).
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--export-bindings") {
        let path = args
            .next()
            .expect("--export-bindings requires an output path");
        let mut app = App::new();
        register_react_bindings(&mut app);
        app.export_react_typescript(&path)
            .expect("failed to write TypeScript bindings");
        println!("wrote React bindings to {path}");
        return;
    }

    // `--shoot <demo-label> <out.png> [settle-secs] [--size WxH] [--from <label>]
    // [--scale F] [--record SECS [--input "<secs> move X Y|press|release"]…]`
    // navigates the gallery to a demo, lets it settle, captures the Bevy framebuffer
    // to a PNG, and exits (see `screenshot`). A fixed window size + no hot reload
    // keep the shot deterministic; `--size` (default 1280x832) picks the logical
    // resolution — the way to look at the app at phone sizes without a phone;
    // `--from` shows another demo first, to exercise the transition; `--record`
    // writes a frame sequence instead of one PNG, driving a scripted pointer.
    let shoot = parse_shoot_args(std::env::args().skip(1));

    let Some(cfg) = shoot else {
        run();
        return;
    };

    let mut window = window();
    window.resolution = WindowResolution::new(cfg.size.0, cfg.size.1);
    let mut app = build_app(window, /* hot_reload */ false);
    screenshot::add_screenshot_mode(&mut app, cfg);
    app.run();
}

/// Parse `--shoot <label> <out.png> [settle-secs] [--size WxH] [--from <label>]
/// [--scale F] [--record SECS] [--input STEP]…`;
/// `None` when the first argument isn't `--shoot`. The `--` options may sit
/// anywhere after `--shoot`.
/// Anything unrecognized panics rather than being absorbed: a mistyped
/// `--size=…` silently producing a desktop-sized shot would defeat the point.
#[cfg(not(target_arch = "wasm32"))]
fn parse_shoot_args(mut args: impl Iterator<Item = String>) -> Option<screenshot::ShootConfig> {
    if args.next().as_deref() != Some("--shoot") {
        return None;
    }
    let mut positional: Vec<String> = Vec::new();
    let mut size = screenshot::DEFAULT_SIZE;
    let mut from = None;
    let mut scale = 1.0;
    let mut record = None;
    let mut steps = Vec::new();
    let number = |s: Option<String>, flag: &str| -> f32 {
        let s = s.unwrap_or_else(|| panic!("{flag} requires a number"));
        s.parse()
            .unwrap_or_else(|_| panic!("{flag} expects a number, got {s:?}"))
    };
    while let Some(arg) = args.next() {
        if arg == "--scale" {
            scale = number(args.next(), "--scale");
        } else if arg == "--record" {
            record = Some(number(args.next(), "--record"));
        } else if arg == "--input" {
            let spec = args.next().expect("--input requires a step");
            steps.push(screenshot::PointerStep::parse(&spec).unwrap_or_else(|| {
                panic!("--input expects \"<secs> move <x> <y> [glide-secs]|press|release\", got {spec:?}")
            }));
        } else if arg == "--size" {
            let spec = args.next().expect("--size requires a WxH value");
            size = parse_size(&spec)
                .unwrap_or_else(|| panic!("--size expects WxH (e.g. 390x844), got {spec:?}"));
        } else if arg == "--from" {
            from = Some(args.next().expect("--from requires a <demo-label>"));
        } else if arg.starts_with("--") {
            panic!(
                "unknown --shoot option {arg:?} (expected --size/--from/--scale/--record/--input)"
            );
        } else {
            positional.push(arg);
        }
    }
    let mut positional = positional.into_iter();
    let label = positional.next().expect("--shoot requires a <demo-label>");
    let out = positional
        .next()
        .expect("--shoot requires an <out.png> path")
        .into();
    let settle_secs = positional.next().map_or(3.0, |s| {
        s.parse()
            .unwrap_or_else(|_| panic!("--shoot settle-secs must be a number, got {s:?}"))
    });
    if let Some(extra) = positional.next() {
        panic!("unexpected --shoot argument {extra:?}");
    }
    Some(screenshot::ShootConfig {
        label,
        out,
        settle_secs,
        size,
        from,
        scale,
        record,
        steps,
    })
}

/// `"390x844"` → `(390, 844)`; `None` on anything else (zero sizes included).
#[cfg(not(target_arch = "wasm32"))]
fn parse_size(spec: &str) -> Option<(u32, u32)> {
    let (w, h) = spec.split_once(['x', 'X'])?;
    let (w, h) = (w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn parse(list: &[&str]) -> Option<screenshot::ShootConfig> {
        parse_shoot_args(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn shoot_args() {
        let d = screenshot::DEFAULT_SIZE;
        // `--size`/`--from` go anywhere after `--shoot`; settle defaults to 3s.
        for (list, settle, size, from) in [
            (&["--shoot", "Home", "o.png"][..], 3.0, d, None),
            (
                &["--shoot", "--size", "390x844", "Home", "o.png", "1.5"],
                1.5,
                (390, 844),
                None,
            ),
            (
                &["--shoot", "Home", "o.png", "--size", "844X390"],
                3.0,
                (844, 390),
                None,
            ),
            (
                &["--shoot", "Home", "o.png", "--from", "<surface>"],
                3.0,
                d,
                Some("<surface>"),
            ),
        ] {
            let cfg = parse(list).unwrap();
            let got = (cfg.label.as_str(), cfg.out, cfg.settle_secs, cfg.size);
            assert_eq!(got, ("Home", "o.png".into(), settle, size), "{list:?}");
            assert_eq!(cfg.from.as_deref(), from, "{list:?}");
        }
        // `--record`/`--scale`/`--input` (repeatable) for frame-sequence captures.
        let cfg = parse(&[
            "--shoot",
            "Home",
            "dir",
            "--record",
            "2",
            "--scale",
            "1.5",
            "--input",
            "0.5 move 10 20",
            "--input",
            "1 press",
            "--input",
            "2 move 0 0 3",
        ])
        .unwrap();
        assert_eq!(
            (cfg.record, cfg.scale, cfg.steps.len()),
            (Some(2.0), 1.5, 3)
        );
        assert!(
            matches!(cfg.steps[0].action, screenshot::StepAction::Move { to, secs } if to == Vec2::new(10.0, 20.0) && secs == 0.225)
        );
        assert!(matches!(cfg.steps[1].action, screenshot::StepAction::Press));
        assert!(
            matches!(cfg.steps[2].action, screenshot::StepAction::Move { secs, .. } if secs == 3.0)
        );
        assert!(parse(&[]).is_none());
        assert!(parse(&["--export-bindings", "x.ts"]).is_none());
        for (list, expected) in [
            (
                &["--shoot", "Home", "o.png", "--size=390x844"][..],
                "unknown --shoot option",
            ),
            (
                &["--shoot", "Home", "o.png", "soon"],
                "settle-secs must be a number",
            ),
            (
                &["--shoot", "Home", "o.png", "2", "extra"],
                "unexpected --shoot argument",
            ),
            (
                &["--shoot", "Home", "o.png", "--input", "1 click"],
                "--input expects",
            ),
        ] {
            let err = std::panic::catch_unwind(|| drop(parse(list))).unwrap_err();
            let msg = err.downcast_ref::<String>().unwrap();
            assert!(msg.contains(expected), "{list:?}: {msg}");
        }
        assert_eq!(parse_size("360x640"), Some((360, 640)));
        for bad in ["0x640", "360", "ax640"] {
            assert_eq!(parse_size(bad), None, "{bad}");
        }
    }
}
