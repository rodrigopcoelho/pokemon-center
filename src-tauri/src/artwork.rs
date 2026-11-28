//! `pcart://` URI scheme: serves artwork from the local cache in
//! `Documents/Pokemon Center/Artwork`, downloading on first use when
//! automatic metadata retrieval is enabled.
//!
//! Routes (percent-encoded by the frontend):
//! * `sprite/<dex>[/shiny]` — small in-game style sprite (PokeAPI sprites)
//! * `art/<dex>[/shiny]`    — official artwork (PokeAPI sprites)
//! * `game/<game-id>`       — box art (user image, cache, or libretro-thumbnails)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Manager, Runtime};

use crate::app::state::AppState;
use crate::database::repository as repo;
use crate::error::{AppError, Result};
use crate::library::{catalog, metadata};

const SPRITES: &str = "https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/pokemon";

/// Recently failed downloads (offline, 404…). Avoids hammering the network for
/// every sprite on every render; entries expire after 10 minutes. Bounded.
fn recently_failed() -> &'static Mutex<HashMap<String, Instant>> {
    static M: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}
const RETRY_AFTER: Duration = Duration::from_secs(600);

fn failed_recently(key: &str) -> bool {
    let mut m = recently_failed().lock().unwrap_or_else(|p| p.into_inner());
    match m.get(key) {
        Some(t) if t.elapsed() < RETRY_AFTER => true,
        Some(_) => {
            m.remove(key);
            false
        }
        None => false,
    }
}

fn mark_failed(key: &str) {
    let mut m = recently_failed().lock().unwrap_or_else(|p| p.into_inner());
    if m.len() >= 4096 {
        m.clear();
    }
    m.insert(key.to_string(), Instant::now());
}

fn content_type(p: &std::path::Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()) {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "image/png",
    }
}

fn respond(status: StatusCode, ctype: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("Content-Type", ctype)
        .header("Cache-Control", "max-age=86400")
        .header("Access-Control-Allow-Origin", "*")
        .body(body)
        .unwrap()
}

async fn download_png(state: &AppState, url: &str, dest: &Path) -> Result<()> {
    if !state.settings().general.auto_metadata {
        return Err(AppError::not_found(
            "Automatic metadata retrieval is disabled",
        ));
    }
    let bytes = state
        .http
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err(AppError::invalid("not a PNG"));
    }
    crate::saves::atomic::atomic_write(dest, &bytes)
}

async fn resolve(state: &AppState, route: &str) -> Result<PathBuf> {
    if failed_recently(route) {
        return Err(AppError::not_found("recently unavailable"));
    }
    let r = resolve_uncached(state, route).await;
    if let Err(e) = &r {
        if e.code == "network" || e.code == "not_found" {
            mark_failed(route);
        }
    }
    r
}

async fn resolve_uncached(state: &AppState, route: &str) -> Result<PathBuf> {
    let parts: Vec<&str> = route.trim_matches('/').split('/').collect();
    match parts.as_slice() {
        [kind @ ("sprite" | "art"), dex, rest @ ..] => {
            let dex: u16 = dex
                .parse()
                .map_err(|_| AppError::invalid("bad dex number"))?;
            if dex == 0 || dex > crate::pokemon::data::NATIONAL_DEX_MAX {
                return Err(AppError::invalid("bad dex number"));
            }
            let shiny = rest.first() == Some(&"shiny");
            let sub = if *kind == "sprite" {
                "sprites"
            } else {
                "official"
            };
            let dest = state
                .paths
                .artwork_pokemon
                .join(sub)
                .join(format!("{dex}{}.png", if shiny { "-shiny" } else { "" }));
            if !dest.is_file() {
                let url = match (*kind, shiny) {
                    ("sprite", false) => format!("{SPRITES}/{dex}.png"),
                    ("sprite", true) => format!("{SPRITES}/shiny/{dex}.png"),
                    (_, false) => format!("{SPRITES}/other/official-artwork/{dex}.png"),
                    (_, true) => format!("{SPRITES}/other/official-artwork/shiny/{dex}.png"),
                };
                download_png(state, &url, &dest).await?;
            }
            Ok(dest)
        }
        ["game", id] => {
            let game = repo::get_game(&state.db(), id)?;
            if let Some(p) = metadata::user_cover(&state.paths, &game) {
                return Ok(p);
            }
            if game.hack.is_some() {
                return Err(AppError::not_found(
                    "ROM hacks use generated covers unless you add your own",
                ));
            }
            let entry = game
                .catalog_key
                .as_deref()
                .and_then(catalog::by_key)
                .ok_or_else(|| AppError::not_found("unidentified game"))?;
            let cached =
                metadata::cached_cover_path(&state.paths, entry.key, game.region.as_deref());
            if cached.is_file() {
                return Ok(cached);
            }
            if !state.settings().general.auto_metadata {
                return Err(AppError::not_found(
                    "Automatic metadata retrieval is disabled",
                ));
            }
            metadata::fetch_cover(
                &state.http,
                &state.paths,
                game.platform,
                entry,
                game.region.as_deref(),
            )
            .await
        }
        _ => Err(AppError::not_found("unknown artwork route")),
    }
}

pub async fn handle<R: Runtime>(app: AppHandle<R>, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let raw = request.uri().path().to_string();
    let route = urlencoding::decode(&raw)
        .map(|c| c.into_owned())
        .unwrap_or(raw);
    let state = app.state::<AppState>();
    match resolve(&state, &route).await {
        Ok(path) => match tokio::fs::read(&path).await {
            Ok(bytes) => respond(StatusCode::OK, content_type(&path), bytes),
            Err(_) => respond(StatusCode::NOT_FOUND, "text/plain", b"not found".to_vec()),
        },
        Err(e) => {
            log::debug!("artwork {route}: {}", e.message);
            respond(StatusCode::NOT_FOUND, "text/plain", e.message.into_bytes())
        }
    }
}
