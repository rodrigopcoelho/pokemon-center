//! Pokémon Center — backend library.
//!
//! See ARCHITECTURE.md for the module map and the safety model.

pub mod achievements;
pub mod app;
pub mod artwork;
pub mod commands;
pub mod database;
pub mod emulator;
pub mod error;
pub mod library;
pub mod pokemon;
pub mod saves;
pub mod time;
pub mod transfer;
pub mod vault;

use tauri::Manager;

use app::state::AppState;

fn init_logging(state: &AppState) {
    let verbose = state.settings().advanced.verbose_logs;
    let file = fern::log_file(state.paths.logs.join("pokemon-center.log"));
    let mut dispatch = fern::Dispatch::new()
        .format(|out, message, record| {
            out.finish(format_args!(
                "{} {:<5} {}: {}",
                crate::time::now_rfc3339(),
                record.level(),
                record.target(),
                message
            ))
        })
        .level(if verbose {
            log::LevelFilter::Debug
        } else {
            log::LevelFilter::Info
        })
        .level_for("reqwest", log::LevelFilter::Warn)
        .level_for("hyper", log::LevelFilter::Warn)
        .level_for("tao", log::LevelFilter::Warn)
        .chain(std::io::stderr());
    if let Ok(f) = file {
        dispatch = dispatch.chain(f);
    }
    let _ = dispatch.apply();
}

/// True when running inside Steam's Game Mode / gamescope session.
fn in_game_mode() -> bool {
    std::env::var_os("SteamGamepadUI").is_some()
        || std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_CURRENT_DESKTOP")
            .map(|d| d.eq_ignore_ascii_case("gamescope"))
            .unwrap_or(false)
}

/// Rotate the log when it grows past 2 MB.
fn rotate_log(state: &AppState) {
    let log = state.paths.logs.join("pokemon-center.log");
    if std::fs::metadata(&log)
        .map(|m| m.len() > 2_000_000)
        .unwrap_or(false)
    {
        let _ = std::fs::rename(&log, state.paths.logs.join("pokemon-center.old.log"));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state = match AppState::init() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Pokémon Center could not start: {e}");
            std::process::exit(1);
        }
    };
    rotate_log(&state);
    init_logging(&state);
    log::info!(
        "Pokémon Center {} starting; data at {}",
        env!("CARGO_PKG_VERSION"),
        state.paths.root.display()
    );

    // Resolve any transfer interrupted by a crash or power loss *before* the UI can act.
    match transfer::transaction::recover(&state.db(), &state.paths.vault_transfers) {
        Ok(notices) => {
            for n in notices {
                log::warn!("{n}");
                state.notice(n);
            }
        }
        Err(e) => {
            log::error!("transfer recovery failed: {e}");
            state.notice(format!("Transfer recovery could not run: {}", e.message));
        }
    }
    if let Err(e) = vault::boxes::ensure_default(&state.db()) {
        log::error!("vault init failed: {e}");
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .register_asynchronous_uri_scheme_protocol("pcart", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                responder.respond(artwork::handle(app, request).await);
            });
        })
        .setup(|app| {
            let handle = app.handle().clone();
            // Steam Game Mode (gamescope): start fullscreen for a native console feel.
            if in_game_mode() {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.set_fullscreen(true);
                }
            }
            // Initial library scan off the UI thread.
            std::thread::spawn({
                let handle = handle.clone();
                move || {
                    let state = handle.state::<AppState>();
                    match commands::library::run_scan(&state) {
                        Ok(r) => {
                            let _ = tauri::Emitter::emit(&handle, "library-changed", r);
                        }
                        Err(e) => log::error!("initial scan failed: {e}"),
                    }
                }
            });
            match library::watcher::start(handle) {
                Ok(w) => {
                    app.manage(w);
                }
                Err(e) => log::warn!("file watching unavailable ({e}); use Rescan in the library"),
            }
            Ok(())
        })
        .invoke_handler(command_handlers!())
        .run(tauri::generate_context!())
        .expect("error while running Pokémon Center");
}
