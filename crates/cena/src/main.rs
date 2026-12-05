// Hides the console on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod composite;
mod docking;
mod gizmo;
mod grid;
mod light;
mod pack;
mod par;
mod scene;
mod update;

use std::path::Path;

use eframe::egui;

/// eframe app id: names the settings folder and the window class.
pub const APP_ID: &str = "cena";

/// `cena compose <pack dir> <out.png> [--no-object-shadows]`: composes the pack's original
/// scene without opening the window. Used to check the composite against the art pipeline's,
/// pixel for pixel.
fn compose_cli(args: &[String]) -> Result<(), String> {
    let (Some(dir), Some(output)) = (args.first(), args.get(1)) else {
        return Err("usage: cena compose <pack dir> <out.png> [--no-object-shadows]".into());
    };
    let t = std::time::Instant::now();
    let pk = pack::load(Path::new(dir))?;
    let load_ms = t.elapsed().as_secs_f64() * 1000.0;
    let lib = scene::Library {
        root: Path::new(dir)
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf(),
        packs: vec![pk],
        errors: Vec::new(),
    };
    let items = lib.original_scene(0);
    let object_shadows = !args.iter().any(|a| a == "--no-object-shadows");
    let (m, _) = scene::compose(&lib, &items, composite::Options { object_shadows });
    scene::save_png(Path::new(output), m.w, m.h, &m.color, 1)?;
    println!(
        "COMPOSED {output} {} x {} items {} corner ({}, {}) shadowed px {} load {load_ms:.0} ms compose {:.1} ms",
        m.w,
        m.h,
        items.len(),
        m.gx0,
        m.gy0,
        m.in_shadow.iter().filter(|&&s| s).count(),
        m.ms
    );
    Ok(())
}

const LIGHT_USAGE: &str = "usage: cena light <pack dir> <out.png> [preset] [--sun-angle DEG --sun-height DEG] \
[--lit GAIN] [--point x,y,z] [--with Pack:sprite:x,y,z] [--anim FRAMES] [--bench RUNS]";

/// `cena light <pack dir> <out.png> ...` (see [`LIGHT_USAGE`]): lights the pack's original
/// scene without opening the window.
fn light_cli(args: &[String]) -> Result<(), String> {
    let (Some(dir), Some(output)) = (args.first(), args.get(1)) else {
        return Err(LIGHT_USAGE.into());
    };
    let pk = pack::load(Path::new(dir))?;
    let root = Path::new(dir).parent().unwrap_or(Path::new(".")).to_path_buf();
    let mut lib = scene::Library {
        root: root.clone(),
        packs: vec![pk],
        errors: Vec::new(),
    };
    let mut items = lib.original_scene(0);
    // --with <Pack>:<sprite>:x,y,z adds an item from another pack of the same library (the candle, for example)
    let mut k = 2;
    while k < args.len() {
        if args[k] == "--with" {
            let v = args.get(k + 1).ok_or("--with <Pack>:<sprite>:x,y,z")?;
            let p: Vec<&str> = v.splitn(3, ':').collect();
            if p.len() != 3 {
                return Err("--with <Pack>:<sprite>:x,y,z".into());
            }
            if lib.pack(p[0]).is_none() {
                lib.packs.push(pack::load(&root.join(p[0]))?);
            }
            let xyz: Vec<i32> = p[2].split(',').filter_map(|x| x.parse().ok()).collect();
            if xyz.len() != 3 {
                return Err("--with: position x,y,z in grid steps".into());
            }
            items.push(scene::Item::fresh(p[0], p[1], [xyz[0], xyz[1], xyz[2]]));
        }
        k += 1;
    }
    let (m, _) = scene::compose(
        &lib,
        &items,
        composite::Options {
            object_shadows: true,
        },
    );
    let mut il = light::Lighting::default();
    let mut bench = 0usize;
    let mut frames = 0usize;
    let mut i = 2;
    while i < args.len() {
        let a = args[i].as_str();
        let num = |k: usize| -> Result<f32, String> {
            args.get(k)
                .and_then(|v| v.parse().ok())
                .ok_or(format!("{a}: missing number"))
        };
        match a {
            "--with" | "--shadow-mask" => i += 2,
            "--anim" => {
                frames = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(12);
                i += 2;
            }
            "--bench" => {
                bench = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(20);
                i += 2;
            }
            "--sun-angle" | "--sun-height" => {
                let v = num(i + 1)?;
                let default = light::default_direction(&lib.packs[0].camera, lib.packs[0].light);
                let mut d = il.direction.unwrap_or(default);
                d[if a == "--sun-angle" { 0 } else { 1 }] = v;
                il.direction = Some(d);
                i += 2;
            }
            "--lit" => {
                il.emissive_gain = num(i + 1)?;
                i += 2;
            }
            "--point" => {
                let v: Vec<f64> = args
                    .get(i + 1)
                    .map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect())
                    .unwrap_or_default();
                if v.len() != 3 {
                    return Err("--point x,y,z".into());
                }
                il.lights.push(light::PointLight {
                    pos: [v[0], v[1], v[2]],
                    ..Default::default()
                });
                i += 2;
            }
            p => {
                let preset = light::Preset::from_key(p).ok_or(format!("unknown preset: {p}"))?;
                il.apply(preset);
                i += 1;
            }
        }
    }
    if frames > 0 {
        // The animation frames (the candle), one PNG per frame: <out>_00.png, _01.png...
        let base = output.trim_end_matches(".png");
        for q in 0..frames {
            let t = q as f64 / 10.0;
            let (eff, _, _) = scene::effective_items(&lib, &items, t);
            let (mq, _) = scene::compose(&lib, &eff, composite::Options { object_shadows: true });
            let mut c = light::Cache::default();
            let r = light::illuminate(&lib, &eff, &mq, &il, 1, &mut c);
            scene::save_png(Path::new(&format!("{base}_{q:02}.png")), mq.w, mq.h, &r.color, 1)?;
        }
        println!("ANIMATED {base}_NN.png {frames} frames");
        if bench > 0 {
            // Like the app while the animation plays: each frame is one composition (its serial), the light caches are
            // shared, and the app keeps every frame it has already seen.
            let mut cache = light::Cache::default();
            let frame_items: Vec<Vec<scene::Item>> = (0..frames)
                .map(|q| scene::effective_items(&lib, &items, q as f64 / 10.0).0)
                .collect();
            // first loop: nothing computed yet
            let (mut composed, mut lit) = (0.0, 0.0);
            let mut comps = Vec::new();
            for (q, eff) in frame_items.iter().enumerate() {
                let c0 = std::time::Instant::now();
                let (mq, _) = scene::compose(&lib, eff, composite::Options { object_shadows: true });
                let c1 = std::time::Instant::now();
                let r = light::illuminate(&lib, eff, &mq, &il, 1000 + q as u64, &mut cache);
                composed += (c1 - c0).as_secs_f64() * 1000.0;
                lit += c1.elapsed().as_secs_f64() * 1000.0;
                // same pixels as a fresh computation of this frame
                let mut fresh_cache = light::Cache::default();
                let fresh = light::illuminate(&lib, eff, &mq, &il, 1, &mut fresh_cache);
                let diff = fresh.color.iter().zip(&r.color).filter(|(a, b)| a != b).count();
                if diff > 0 {
                    println!("BENCH_ANIM frame {q}: {diff} px differ from a fresh computation");
                }
                comps.push(mq);
            }
            let f = frames as f64;
            println!(
                "BENCH_ANIM first loop per frame · compose {:.1} ms · light {:.1} ms · total {:.1} ms",
                composed / f,
                lit / f,
                (composed + lit) / f
            );
            // a lighting control being dragged while it plays: compositions and shadows come from the caches
            let t = std::time::Instant::now();
            let mut il2 = il.clone();
            for k in 0..runs_for(bench, frames) {
                let q = k % frames;
                il2.emissive_gain = il.emissive_gain * (1.0 + 0.01 * (k % 7) as f32);
                let mq = comps[q].clone();
                let _ = light::illuminate(&lib, &frame_items[q], &mq, &il2, 1000 + q as u64, &mut cache);
            }
            let dragging = t.elapsed().as_secs_f64() * 1000.0 / runs_for(bench, frames) as f64;
            println!("BENCH_ANIM changing the light while it plays · {dragging:.1} ms per frame");
        }
        return Ok(());
    }
    let mut cache = light::Cache::default();
    let r = light::illuminate(&lib, &items, &m, &il, 1, &mut cache);
    if bench > 0 {
        // The first call includes the cast shadow; the next ones reuse the cache
        // (as in the app when only intensity, color or a point light changes).
        let t = std::time::Instant::now();
        for _ in 0..bench {
            let _ = light::illuminate(&lib, &items, &m, &il, 1, &mut cache);
        }
        let cached = t.elapsed().as_secs_f64() * 1000.0 / bench as f64;
        let t = std::time::Instant::now();
        for k in 0..bench {
            let mut c = light::Cache::default();
            let _ = light::illuminate(&lib, &items, &m, &il, 2 + k as u64, &mut c);
        }
        let full = t.elapsed().as_secs_f64() * 1000.0 / bench as f64;
        let t = std::time::Instant::now();
        for _ in 0..bench {
            let _ = scene::compose(&lib, &items, composite::Options { object_shadows: true });
        }
        let composed = t.elapsed().as_secs_f64() * 1000.0 / bench as f64;
        println!(
            "BENCH {} px · compose {composed:.1} ms · full light {full:.1} ms · light with cached shadow {cached:.1} ms",
            m.w * m.h
        );
    }
    scene::save_png(Path::new(output), m.w, m.h, &r.color, 1)?;
    if let Some(k) = args.iter().position(|a| a == "--shadow-mask")
        && let Some(f) = args.get(k + 1)
    {
        // the cast-shadow mask over the image: shadow in red
        let mask: Vec<[u8; 4]> = r
            .color
            .iter()
            .zip(&r.shadow)
            .map(|(c, &s)| if s { [230, 40, 40, 255] } else { *c })
            .collect();
        scene::save_png(Path::new(f), m.w, m.h, &mask, 1)?;
    }
    let changed = r.color.iter().zip(&m.color).filter(|(a, b)| a != b).count();
    println!(
        "LIT {output} {} x {} changed px {changed} shadowed px {} light {:.1} ms",
        m.w,
        m.h,
        r.shadow.iter().filter(|&&s| s).count(),
        r.ms
    );
    Ok(())
}

/// The window icon (the same art as the executable's `.ico`).
fn window_icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/cena.png"))
        .expect("embedded icon decodes")
        .to_rgba8();
    egui::IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}

/// Benchmark runs: at least one full animation loop.
fn runs_for(bench: usize, frames: usize) -> usize {
    bench.max(frames)
}

fn main() -> eframe::Result {
    // `velopack::app` logs an error on every start outside the installer; that is expected.
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,velopack::app=off"),
    )
    .init();
    // The installer starts the app to run its hooks; those calls end here.
    update::handle_installer_hooks();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match args.first().map(String::as_str) {
        Some("light") => Some(light_cli(&args[1..])),
        Some("compose") => Some(compose_cli(&args[1..])),
        _ => None,
    };
    if let Some(result) = cli {
        if let Err(e) = result {
            eprintln!("ERROR {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let capture = std::env::var_os("CENA_CAPTURE").is_some();
    let capture_store = capture
        .then(|| std::env::temp_dir().join(format!("cena-capture-{}.ron", std::process::id())));
    if !capture {
        // A version downloaded by the last run installs now (restarting with these args).
        update::apply_downloaded(&args);
    }
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Cena")
            .with_app_id(APP_ID)
            // No system frame: the top bar is the title bar (kit::window_*).
            .with_decorations(false)
            .with_inner_size(app::DEFAULT_SIZE)
            .with_min_inner_size(app::MIN_SIZE)
            .with_icon(window_icon()),
        // Capture mode switches screens and themes by itself: don't store its geometry.
        persist_window: !capture,
        // ...and it keeps a throwaway store of its own: it neither starts from the user's saved UI state (scroll
        // positions, open sections) nor writes over it.
        persistence_path: capture_store.clone(),
        ..Default::default()
    };
    let result = eframe::run_native(
        APP_ID,
        options,
        Box::new(|cc| Ok(Box::new(app::CenaApp::new(cc)))),
    );
    if let Some(store) = capture_store {
        let _ = std::fs::remove_file(store);
    }
    // "Restart to update" closed the window: install and start the new version.
    update::finish();
    result
}
