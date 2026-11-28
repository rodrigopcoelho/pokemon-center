//! Filesystem monitoring of `Games/` (and `Saves/` for collection refreshes).
//! Events are debounced; a rescan runs in the background and the UI is told
//! via the `library-changed` / `saves-changed` events.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tauri::{AppHandle, Emitter, Manager};

use crate::app::state::AppState;

pub struct LibraryWatcher {
    _watcher: RecommendedWatcher,
}

fn relevant_rom(p: &Path) -> bool {
    super::rom::rom_platform_for(p).is_some()
}

fn relevant_save(p: &Path) -> bool {
    matches!(
        p.extension().and_then(|e| e.to_str()),
        Some("srm" | "sav" | "dsv")
    )
}

pub fn start(app: AppHandle) -> notify::Result<LibraryWatcher> {
    let state = app.state::<AppState>();
    let games = state.paths.games.clone();
    let saves = state.paths.saves.clone();
    let (tx, rx) = mpsc::channel::<(bool, bool)>();
    let games_root = games.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        if matches!(ev.kind, EventKind::Access(_)) {
            return;
        }
        let rom = ev
            .paths
            .iter()
            .any(|p| p.starts_with(&games_root) && (relevant_rom(p) || p.extension().is_none()));
        let save = ev
            .paths
            .iter()
            .any(|p| relevant_save(p) && !p.to_string_lossy().contains(".tmp-"));
        if rom || save {
            let _ = tx.send((rom, save));
        }
    })?;
    watcher.watch(&games, RecursiveMode::Recursive)?;
    watcher.watch(&saves, RecursiveMode::Recursive)?;

    std::thread::spawn(move || loop {
        let Ok(first) = rx.recv() else { return };
        let (mut rom, mut save) = first;
        // Debounce: wait until events stop for 1.5 s (large ROM copies emit many events).
        while let Ok((r, s)) = rx.recv_timeout(Duration::from_millis(1500)) {
            rom |= r;
            save |= s;
        }
        let state = app.state::<AppState>();
        if rom && state.settings().general.auto_detect_roms {
            match crate::commands::library::run_scan(&state) {
                Ok(report) => {
                    let _ = app.emit("library-changed", report);
                }
                Err(e) => log::warn!("background scan failed: {e}"),
            }
        }
        if save {
            let _ = app.emit("saves-changed", ());
        }
    });
    Ok(LibraryWatcher { _watcher: watcher })
}
