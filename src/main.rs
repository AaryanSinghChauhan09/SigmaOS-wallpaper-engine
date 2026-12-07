//! sigmaos-wallpaper-engine — SigmaOS wallpaper manager CLI
#![forbid(unsafe_code)]
//! Backed by `sigmaos_wallpaper_engine::WallpaperManager`.
//! State persists as JSON under `$XDG_STATE_HOME/sigmaos/wallpaper-engine.json`.

use serde::{Deserialize, Serialize};
use sigmaos_wallpaper_engine::{MonitorBackground, WallpaperManager};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::exit;

#[derive(Serialize, Deserialize, Default)]
struct State {
    backgrounds: Vec<MonitorBackground>,
    slideshow_enabled: bool,
    slideshow_interval_secs: u64,
}

fn state_path() -> PathBuf {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let mut p = env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"));
            p.push(".local/state");
            p
        });
    base.join("sigmaos/wallpaper-engine.json")
}

fn load() -> WallpaperManager {
    if let Ok(text) = fs::read_to_string(state_path()) {
        if let Ok(s) = serde_json::from_str::<State>(&text) {
            return WallpaperManager::restore(
                s.backgrounds,
                s.slideshow_enabled,
                s.slideshow_interval_secs,
            );
        }
    }
    WallpaperManager::new()
}

fn save(mgr: &WallpaperManager) -> Result<(), String> {
    let path = state_path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let (backgrounds, slideshow_enabled, slideshow_interval_secs) = mgr.snapshot();
    let s = State {
        backgrounds,
        slideshow_enabled,
        slideshow_interval_secs,
    };
    let text = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn usage() -> ! {
    eprintln!("usage: sigmaos-wallpaper-engine <command> [args]");
    eprintln!("commands:");
    eprintln!("  set <output> <image-path>              set a monitor background");
    eprintln!("  get <output>                           show background for an output");
    eprintln!("  remove <output>                        remove a background");
    eprintln!("  list                                   list configured outputs");
    eprintln!("  blur <output> <radius>                 set blur radius (0-255)");
    eprintln!("  dim <output> <opacity>                 set dim opacity (0.0-1.0)");
    eprintln!("  slideshow <interval-secs>              enable slideshow");
    eprintln!("  slideshow-off                          disable slideshow");
    eprintln!("  status                                 slideshow state + outputs");
    exit(2);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    let mut mgr = load();
    let result: Result<(), String> = (|| {
        match args[0].as_str() {
            "set" => {
                if args.len() != 3 {
                    return Err("usage: sigmaos-wallpaper-engine set <output> <image-path>".into());
                }
                mgr.set_background(&args[1], &args[2]);
                save(&mgr)?;
                println!("set background for {}", args[1]);
            }
            "get" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-wallpaper-engine get <output>".into());
                }
                match mgr.get_background(&args[1]) {
                    Some(bg) => println!(
                        "{}: {} (source={:?} transition={:?} {}ms blur={} dim={})",
                        bg.output_name,
                        bg.image_path,
                        bg.source,
                        bg.transition,
                        bg.transition_duration_ms,
                        bg.blur_radius,
                        bg.dim_opacity
                    ),
                    None => return Err(format!("no background for output '{}'", args[1])),
                }
            }
            "remove" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-wallpaper-engine remove <output>".into());
                }
                if mgr.remove_background(&args[1]) {
                    save(&mgr)?;
                    println!("removed background for {}", args[1]);
                } else {
                    return Err(format!("no background for output '{}'", args[1]));
                }
            }
            "list" => {
                for o in mgr.list_outputs() {
                    println!("{}", o);
                }
                if mgr.list_outputs().is_empty() {
                    println!("(no outputs configured)");
                }
            }
            "blur" => {
                if args.len() != 3 {
                    return Err("usage: sigmaos-wallpaper-engine blur <output> <radius>".into());
                }
                let radius: u8 = args[2].parse().map_err(|_| "invalid radius".to_string())?;
                if mgr.set_blur(&args[1], radius) {
                    save(&mgr)?;
                    println!("blur={} for {}", radius, args[1]);
                } else {
                    return Err(format!("no background for output '{}'", args[1]));
                }
            }
            "dim" => {
                if args.len() != 3 {
                    return Err("usage: sigmaos-wallpaper-engine dim <output> <opacity>".into());
                }
                let opacity: f32 = args[2].parse().map_err(|_| "invalid opacity".to_string())?;
                if mgr.set_dim(&args[1], opacity) {
                    save(&mgr)?;
                    println!("dim={} for {}", opacity, args[1]);
                } else {
                    return Err(format!("no background for output '{}'", args[1]));
                }
            }
            "slideshow" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-wallpaper-engine slideshow <interval-secs>".into());
                }
                let secs: u64 = args[1]
                    .parse()
                    .map_err(|_| "invalid interval".to_string())?;
                mgr.enable_slideshow(secs);
                save(&mgr)?;
                println!("slideshow enabled: {}s", secs);
            }
            "slideshow-off" => {
                mgr.disable_slideshow();
                save(&mgr)?;
                println!("slideshow disabled");
            }
            "status" => {
                println!("outputs: {}", mgr.list_outputs().len());
                println!(
                    "slideshow: {}",
                    if mgr.is_slideshow_active() {
                        format!("{}s", mgr.slideshow_interval())
                    } else {
                        "off".into()
                    }
                );
                println!("state: {}", state_path().display());
            }
            other => return Err(format!("unknown command: {other}")),
        }
        Ok(())
    })();
    match result {
        Ok(()) => {}
        Err(e) => {
            eprintln!("sigmaos-wallpaper-engine: {e}");
            if e.starts_with("unknown command") {
                usage();
            }
            exit(1);
        }
    }
}
