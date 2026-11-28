//! Box art retrieval from the libretro-thumbnails project (GitHub mirror).
//!
//! Only the No-Intro title is sent. Images are cached under
//! `Artwork/Games/cache/`; a user image at `Artwork/Games/<game-id>.png|jpg`
//! (or `<catalog-key>.png|jpg`) always wins.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::catalog::CatalogEntry;
use super::game::{Game, Platform};
use crate::app::paths::Paths;
use crate::error::{AppError, Result};

fn repo(platform: Platform) -> Option<&'static str> {
    Some(match platform {
        Platform::GameBoy => "Nintendo_-_Game_Boy",
        Platform::GameBoyColor => "Nintendo_-_Game_Boy_Color",
        Platform::GameBoyAdvance => "Nintendo_-_Game_Boy_Advance",
        Platform::NintendoDs => "Nintendo_-_Nintendo_DS",
        Platform::Nintendo3ds => "Nintendo_-_Nintendo_3DS",
        _ => return None,
    })
}

/// A user-provided cover, if any.
pub fn user_cover(paths: &Paths, game: &Game) -> Option<PathBuf> {
    let mut names = vec![game.id.clone()];
    if let Some(k) = &game.catalog_key {
        names.push(k.clone());
    }
    for n in names {
        for ext in ["png", "jpg", "jpeg", "webp"] {
            let p = paths.artwork_games.join(format!("{n}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn cached_cover_path(paths: &Paths, key: &str, region: Option<&str>) -> PathBuf {
    let r = region
        .unwrap_or("any")
        .to_lowercase()
        .replace([' ', ','], "");
    paths
        .artwork_games
        .join("cache")
        .join(format!("{key}-{r}.png"))
}

#[derive(Serialize, Deserialize)]
struct Listing {
    fetched_at: i64,
    names: Vec<String>,
}

#[derive(Deserialize)]
struct Tree {
    tree: Vec<TreeEntry>,
}
#[derive(Deserialize)]
struct TreeEntry {
    path: String,
    sha: String,
}

async fn listing(http: &reqwest::Client, paths: &Paths, platform: Platform) -> Result<Vec<String>> {
    let repo = repo(platform)
        .ok_or_else(|| AppError::unsupported("No box art source for this platform"))?;
    let cache = paths.metadata.join(format!("thumbnails-{repo}.json"));
    let now = crate::time::unix_now();
    if let Ok(bytes) = std::fs::read(&cache) {
        if let Ok(l) = serde_json::from_slice::<Listing>(&bytes) {
            if now - l.fetched_at < 30 * 86400 {
                return Ok(l.names);
            }
        }
    }
    let root: Tree = http
        .get(format!(
            "https://api.github.com/repos/libretro-thumbnails/{repo}/git/trees/master"
        ))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let sha = root
        .tree
        .into_iter()
        .find(|t| t.path == "Named_Boxarts")
        .map(|t| t.sha)
        .ok_or_else(|| AppError::not_found("Named_Boxarts not found"))?;
    let sub: Tree = http
        .get(format!(
            "https://api.github.com/repos/libretro-thumbnails/{repo}/git/trees/{sha}"
        ))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    // Keep only Pokémon titles to keep the cache small.
    let names: Vec<String> = sub
        .tree
        .into_iter()
        .map(|t| t.path)
        .filter(|p| {
            let l = p.to_lowercase();
            l.starts_with("pokemon") || l.starts_with("pocket monsters")
        })
        .collect();
    let _ = crate::saves::atomic::atomic_write(
        &cache,
        &serde_json::to_vec(&Listing {
            fetched_at: now,
            names: names.clone(),
        })?,
    );
    Ok(names)
}

/// Choose the best box art name for a catalog entry, preferring the game's region.
pub fn best_name(names: &[String], entry: &CatalogEntry, region: Option<&str>) -> Option<String> {
    if entry.thumb_prefix.is_empty() {
        return None;
    }
    let prefix = format!("{} (", entry.thumb_prefix);
    let region = region.unwrap_or("USA");
    names
        .iter()
        .filter(|n| n.starts_with(&prefix))
        .filter(|n| {
            !["(Alternate)", "(Demo)", "(Kiosk)", "[", "(Beta)", "(Proto)"]
                .iter()
                .any(|bad| n.contains(bad))
        })
        .min_by_key(|n| {
            let score = if n.contains(&format!("({region})")) || n.contains(&format!("({region},"))
            {
                0
            } else if n.contains("USA") {
                1
            } else if n.contains("Europe") || n.contains("World") {
                2
            } else {
                3
            };
            (score, n.len())
        })
        .cloned()
}

/// Download (or return cached) box art for a catalog entry.
pub async fn fetch_cover(
    http: &reqwest::Client,
    paths: &Paths,
    platform: Platform,
    entry: &CatalogEntry,
    region: Option<&str>,
) -> Result<PathBuf> {
    let dest = cached_cover_path(paths, entry.key, region);
    if dest.is_file() {
        return Ok(dest);
    }
    let names = listing(http, paths, platform).await?;
    let name = best_name(&names, entry, region)
        .ok_or_else(|| AppError::not_found("No box art available"))?;
    let repo = repo(platform).unwrap();
    let url = format!(
        "https://raw.githubusercontent.com/libretro-thumbnails/{repo}/master/Named_Boxarts/{}",
        urlencoding::encode(&name)
    );
    let bytes = http
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err(AppError::invalid("Downloaded box art is not a PNG"));
    }
    crate::saves::atomic::atomic_write(&dest, &bytes)?;
    Ok(dest)
}

pub fn is_image(p: &Path) -> bool {
    matches!(
        p.extension().and_then(|e| e.to_str()),
        Some("png" | "jpg" | "jpeg" | "webp")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::catalog::by_key;

    #[test]
    fn picks_region_and_skips_variants() {
        let names: Vec<String> = [
            "Pokemon - Emerald Version (USA, Europe) (Alternate).png",
            "Pokemon - Emerald Version (USA, Europe).png",
            "Pokemon - Emerald Version (Japan).png",
            "Pokemon - Black Version 2 (USA, Europe) (NDSi Enhanced).png",
            "Pokemon - Black Version (USA, Europe) (NDSi Enhanced).png",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            best_name(&names, by_key("emerald").unwrap(), Some("USA")).unwrap(),
            "Pokemon - Emerald Version (USA, Europe).png"
        );
        assert_eq!(
            best_name(&names, by_key("emerald").unwrap(), Some("Japan")).unwrap(),
            "Pokemon - Emerald Version (Japan).png"
        );
        assert_eq!(
            best_name(&names, by_key("black").unwrap(), None).unwrap(),
            "Pokemon - Black Version (USA, Europe) (NDSi Enhanced).png"
        );
    }
}
