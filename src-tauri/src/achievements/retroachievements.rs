//! RetroAchievements Web API client (https://api-docs.retroachievements.org).
//!
//! Authentication uses the user's own Web API key (`y`), sent only to
//! retroachievements.org over HTTPS. Responses are cached in the database to
//! respect the service's rate limits.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::app::config::RetroAchievementsSettings;
use crate::app::paths::Paths;
use crate::database::repository::now;
use crate::error::{AppError, Result};
use crate::library::game::{Game, Platform};

const API: &str = "https://retroachievements.org/API";

pub fn console_id(p: Platform) -> Option<u32> {
    Some(match p {
        Platform::GameBoy => 4,
        Platform::GameBoyAdvance => 5,
        Platform::GameBoyColor => 6,
        Platform::NintendoDs => 18,
        Platform::Nintendo3ds => 62,
        _ => return None,
    })
}

fn creds(s: &RetroAchievementsSettings) -> Result<(&str, &str)> {
    if s.username.trim().is_empty() || s.api_key.trim().is_empty() {
        return Err(AppError::new(
            "ra_not_configured",
            "Add your RetroAchievements username and Web API key in Settings.",
        ));
    }
    Ok((s.username.trim(), s.api_key.trim()))
}

async fn get_json(
    http: &reqwest::Client,
    endpoint: &str,
    query: &[(&str, String)],
) -> Result<Value> {
    let resp = http
        .get(format!("{API}/{endpoint}"))
        .query(query)
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(AppError::new(
            "ra_auth",
            "RetroAchievements rejected the credentials. Check your username and Web API key.",
        ));
    }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(AppError::new(
            "ra_rate_limited",
            "RetroAchievements is rate limiting requests. Try again in a minute.",
        ));
    }
    let resp = resp.error_for_status()?;
    Ok(resp.json().await?)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaProfile {
    pub user: String,
    pub user_pic: Option<String>,
    pub member_since: Option<String>,
    pub total_points: i64,
    pub rich_presence: Option<String>,
}

pub async fn test_connection(
    http: &reqwest::Client,
    s: &RetroAchievementsSettings,
) -> Result<RaProfile> {
    let (u, y) = creds(s)?;
    let v = get_json(
        http,
        "API_GetUserProfile.php",
        &[("u", u.into()), ("y", y.into())],
    )
    .await?;
    if v.get("User").is_none() {
        return Err(AppError::new(
            "ra_auth",
            "Could not read the profile. Check the username.",
        ));
    }
    Ok(RaProfile {
        user: v["User"].as_str().unwrap_or(u).to_string(),
        user_pic: v["UserPic"]
            .as_str()
            .map(|p| format!("https://media.retroachievements.org{p}")),
        member_since: v["MemberSince"].as_str().map(str::to_string),
        total_points: v["TotalPoints"].as_i64().unwrap_or(0),
        rich_presence: v["RichPresenceMsg"].as_str().map(str::to_string),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaListedGame {
    pub id: u32,
    pub title: String,
    pub hashes: Vec<String>,
}

/// The console's game list with ROM hashes (cached for 7 days).
async fn game_list(
    http: &reqwest::Client,
    paths: &Paths,
    s: &RetroAchievementsSettings,
    console: u32,
) -> Result<Vec<RaListedGame>> {
    let cache = paths.metadata.join(format!("ra-gamelist-{console}.json"));
    if let Ok(meta) = std::fs::metadata(&cache) {
        let fresh = meta
            .modified()
            .ok()
            .and_then(|m| m.elapsed().ok())
            .map(|e| e.as_secs() < 7 * 86400)
            .unwrap_or(false);
        if fresh {
            if let Ok(v) = serde_json::from_slice::<Vec<RaListedGame>>(&std::fs::read(&cache)?) {
                return Ok(v);
            }
        }
    }
    let (_, y) = creds(s)?;
    let v = get_json(
        http,
        "API_GetGameList.php",
        &[
            ("i", console.to_string()),
            ("h", "1".into()),
            ("f", "1".into()),
            ("y", y.into()),
        ],
    )
    .await?;
    let list: Vec<RaListedGame> = v
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|g| {
                    Some(RaListedGame {
                        id: g["ID"].as_u64()? as u32,
                        title: g["Title"].as_str()?.to_string(),
                        hashes: g["Hashes"]
                            .as_array()
                            .map(|h| {
                                h.iter()
                                    .filter_map(|x| x.as_str().map(|s| s.to_lowercase()))
                                    .collect()
                            })
                            .unwrap_or_default(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    crate::saves::atomic::atomic_write(&cache, &serde_json::to_vec(&list)?)?;
    Ok(list)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaMatch {
    pub game_id: u32,
    pub title: String,
    /// "hash" (exact ROM match) or "title" (best guess — verify).
    pub method: String,
}

pub fn match_in_list(list: &[RaListedGame], md5: Option<&str>, game: &Game) -> Option<RaMatch> {
    if let Some(m) = md5 {
        if let Some(g) = list.iter().find(|g| g.hashes.iter().any(|h| h == m)) {
            return Some(RaMatch {
                game_id: g.id,
                title: g.title.clone(),
                method: "hash".into(),
            });
        }
    }
    // Title fallback (e.g. NDS, whose RA hash is not a plain MD5).
    let key = crate::library::catalog::normalize(&game.title.replace("Pokémon", "Pokemon"));
    let words: Vec<&str> = key.split(' ').filter(|w| *w != "pokemon").collect();
    list.iter()
        .filter(|g| {
            let t = crate::library::catalog::normalize(&g.title);
            // RA lists hacks as "~Hack~ Pokémon …": only match them for hacks.
            let is_hack_title = t.contains("hack");
            let t = t.trim_start_matches("hack ").to_string();
            t.starts_with("pokemon")
                && is_hack_title == game.hack.is_some()
                && !["subset", "demo", "prototype", "homebrew", "test kit"]
                    .iter()
                    .any(|b| t.contains(b))
                && words.iter().all(|w| t.split(' ').any(|tw| tw == *w))
        })
        .min_by_key(|g| g.title.len())
        .map(|g| RaMatch {
            game_id: g.id,
            title: g.title.clone(),
            method: "title".into(),
        })
}

pub async fn identify(
    http: &reqwest::Client,
    paths: &Paths,
    s: &RetroAchievementsSettings,
    game: &Game,
) -> Result<Option<RaMatch>> {
    let Some(console) = console_id(game.platform) else {
        return Ok(None);
    };
    let list = game_list(http, paths, s, console).await?;
    Ok(match_in_list(&list, game.md5.as_deref(), game))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaAchievement {
    pub id: u64,
    pub title: String,
    pub description: String,
    pub points: i64,
    pub badge: String,
    pub display_order: i64,
    pub earned_at: Option<String>,
    pub earned_hardcore: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaGameProgress {
    pub game_id: u32,
    pub title: String,
    pub console: String,
    pub icon: Option<String>,
    pub total: u32,
    pub earned: u32,
    pub earned_hardcore: u32,
    pub completion: f32,
    pub points_total: i64,
    pub points_earned: i64,
    pub url: String,
    pub achievements: Vec<RaAchievement>,
    pub fetched_at: String,
    pub match_method: Option<String>,
}

fn parse_progress(v: &Value, game_id: u32) -> RaGameProgress {
    let mut achievements: Vec<RaAchievement> = v["Achievements"]
        .as_object()
        .map(|m| {
            m.values()
                .map(|a| {
                    let earned = a["DateEarned"]
                        .as_str()
                        .or_else(|| a["DateEarnedHardcore"].as_str());
                    RaAchievement {
                        id: a["ID"].as_u64().unwrap_or(0),
                        title: a["Title"].as_str().unwrap_or_default().to_string(),
                        description: a["Description"].as_str().unwrap_or_default().to_string(),
                        points: a["Points"].as_i64().unwrap_or(0),
                        badge: a["BadgeName"].as_str().unwrap_or_default().to_string(),
                        display_order: a["DisplayOrder"].as_i64().unwrap_or(0),
                        earned_at: earned.map(str::to_string),
                        earned_hardcore: a["DateEarnedHardcore"].as_str().is_some(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    achievements.sort_by_key(|a| (a.display_order, a.id));
    let total = achievements.len() as u32;
    let earned = achievements
        .iter()
        .filter(|a| a.earned_at.is_some())
        .count() as u32;
    RaGameProgress {
        game_id,
        title: v["Title"].as_str().unwrap_or_default().to_string(),
        console: v["ConsoleName"].as_str().unwrap_or_default().to_string(),
        icon: v["ImageIcon"]
            .as_str()
            .map(|p| format!("https://media.retroachievements.org{p}")),
        total,
        earned,
        earned_hardcore: achievements.iter().filter(|a| a.earned_hardcore).count() as u32,
        completion: if total == 0 {
            0.0
        } else {
            earned as f32 * 100.0 / total as f32
        },
        points_total: achievements.iter().map(|a| a.points).sum(),
        points_earned: achievements
            .iter()
            .filter(|a| a.earned_at.is_some())
            .map(|a| a.points)
            .sum(),
        url: format!("https://retroachievements.org/game/{game_id}"),
        achievements,
        fetched_at: now(),
        match_method: None,
    }
}

pub async fn fetch_progress(
    http: &reqwest::Client,
    s: &RetroAchievementsSettings,
    ra_game_id: u32,
) -> Result<RaGameProgress> {
    let (u, y) = creds(s)?;
    let v = get_json(
        http,
        "API_GetGameInfoAndUserProgress.php",
        &[
            ("g", ra_game_id.to_string()),
            ("u", u.into()),
            ("y", y.into()),
        ],
    )
    .await?;
    if v.get("Title").is_none() {
        return Err(AppError::not_found(format!(
            "RetroAchievements has no game with id {ra_game_id}"
        )));
    }
    Ok(parse_progress(&v, ra_game_id))
}

pub fn cached(
    conn: &Connection,
    game_id: &str,
    max_age_secs: i64,
) -> Result<Option<RaGameProgress>> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT fetched_at, json FROM ra_cache WHERE game_id=?1",
            [game_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(row.and_then(|(at, json)| {
        let age = crate::time::parse_rfc3339(&at)
            .map(|t| crate::time::unix_now() - t)
            .unwrap_or(i64::MAX);
        if age <= max_age_secs {
            serde_json::from_str(&json).ok()
        } else {
            None
        }
    }))
}

pub fn any_cached(conn: &Connection) -> Result<HashMap<String, RaGameProgress>> {
    let mut stmt = conn.prepare("SELECT game_id, json FROM ra_cache")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = HashMap::new();
    for r in rows {
        let (id, json) = r?;
        if let Ok(p) = serde_json::from_str(&json) {
            out.insert(id, p);
        }
    }
    Ok(out)
}

pub fn store(conn: &Connection, game_id: &str, p: &RaGameProgress) -> Result<()> {
    conn.execute(
        "INSERT INTO ra_cache (game_id, fetched_at, json) VALUES (?1, ?2, ?3)
         ON CONFLICT(game_id) DO UPDATE SET fetched_at=excluded.fetched_at, json=excluded.json",
        params![game_id, p.fetched_at, serde_json::to_string(p)?],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_payload() {
        let v: Value = serde_json::json!({
            "Title": "Pokemon Emerald Version", "ConsoleName": "Game Boy Advance", "ImageIcon": "/Images/1.png",
            "Achievements": {
                "1": {"ID": 1, "Title": "A", "Description": "d", "Points": 5, "BadgeName": "111", "DisplayOrder": 2, "DateEarned": "2024-01-01 10:00:00"},
                "2": {"ID": 2, "Title": "B", "Description": "d", "Points": 10, "BadgeName": "222", "DisplayOrder": 1}
            }
        });
        let p = parse_progress(&v, 42);
        assert_eq!(
            (p.total, p.earned, p.points_total, p.points_earned),
            (2, 1, 15, 5)
        );
        assert_eq!(p.achievements[0].title, "B");
        assert_eq!(p.completion, 50.0);
        assert_eq!(p.url, "https://retroachievements.org/game/42");
    }
}
