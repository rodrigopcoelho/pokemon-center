//! RetroArch detection. Nothing is assumed: every candidate is probed, and the
//! user can always override the executable and core directory.
//!
//! SteamOS notes:
//! * Flatpak (`org.libretro.RetroArch`, Discover / EmuDeck) is the most common.
//! * Steam's RetroArch (app 1118310) may live in any Steam library, including
//!   the SD card, so `libraryfolders.vdf` is parsed.
//! * The root filesystem is read-only, so a system package is rare but possible.

use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::app::config::EmulatorConfig;

pub const FLATPAK_ID: &str = "org.libretro.RetroArch";

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum InstallKind {
    Flatpak,
    Steam,
    System,
    AppBundle,
    Custom,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroArchInstall {
    pub kind: InstallKind,
    pub label: String,
    /// Program to execute.
    pub program: String,
    /// Arguments placed before RetroArch's own arguments (e.g. `run org.libretro.RetroArch`).
    pub prefix_args: Vec<String>,
    pub cores_dir: Option<String>,
    /// Identifier persisted in emulator-config.json to select this install.
    pub selector: String,
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

fn exists(p: &Path) -> bool {
    p.exists()
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

fn flatpak_install() -> Option<RetroArchInstall> {
    let h = home();
    let installed = [
        PathBuf::from("/var/lib/flatpak/app").join(FLATPAK_ID),
        h.join(".local/share/flatpak/app").join(FLATPAK_ID),
    ]
    .iter()
    .any(|p| exists(p));
    if !installed || which("flatpak").is_none() {
        return None;
    }
    Some(RetroArchInstall {
        kind: InstallKind::Flatpak,
        label: "RetroArch (Flatpak)".into(),
        program: "flatpak".into(),
        prefix_args: vec!["run".into(), FLATPAK_ID.into()],
        cores_dir: Some(
            h.join(".var/app")
                .join(FLATPAK_ID)
                .join("config/retroarch/cores")
                .to_string_lossy()
                .into(),
        ),
        selector: format!("flatpak:{FLATPAK_ID}"),
    })
}

/// Steam library roots from `libraryfolders.vdf`.
fn steam_libraries() -> Vec<PathBuf> {
    let h = home();
    let roots = [
        h.join(".local/share/Steam"),
        h.join(".steam/steam"),
        h.join("Library/Application Support/Steam"),
    ];
    let mut libs: Vec<PathBuf> = Vec::new();
    for root in roots.iter().filter(|r| r.exists()) {
        libs.push(root.clone());
        if let Ok(vdf) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            for line in vdf.lines() {
                let l = line.trim();
                if let Some(rest) = l.strip_prefix("\"path\"") {
                    let p = rest.trim().trim_matches('"').replace("\\\\", "\\");
                    libs.push(PathBuf::from(p));
                }
            }
        }
    }
    libs.sort();
    libs.dedup();
    libs
}

fn steam_installs() -> Vec<RetroArchInstall> {
    steam_libraries()
        .into_iter()
        .filter_map(|lib| {
            let dir = lib.join("steamapps/common/RetroArch");
            let exe = [
                "retroarch",
                "retroarch.sh",
                "RetroArch.app/Contents/MacOS/RetroArch",
            ]
            .iter()
            .map(|n| dir.join(n))
            .find(|p| p.is_file())?;
            Some(RetroArchInstall {
                kind: InstallKind::Steam,
                label: format!("RetroArch (Steam, {})", lib.display()),
                program: exe.to_string_lossy().into(),
                prefix_args: vec![],
                cores_dir: Some(dir.join("cores").to_string_lossy().into()),
                selector: exe.to_string_lossy().into(),
            })
        })
        .collect()
}

fn system_installs() -> Vec<RetroArchInstall> {
    let mut out = Vec::new();
    if let Some(exe) = which("retroarch") {
        let h = home();
        let cores = [
            h.join(".config/retroarch/cores"),
            PathBuf::from("/usr/lib/libretro"),
            PathBuf::from("/usr/lib/x86_64-linux-gnu/libretro"),
            PathBuf::from("/usr/lib64/libretro"),
        ]
        .into_iter()
        .find(|p| p.is_dir());
        out.push(RetroArchInstall {
            kind: InstallKind::System,
            label: format!("RetroArch ({})", exe.display()),
            program: exe.to_string_lossy().into(),
            prefix_args: vec![],
            cores_dir: cores.map(|c| c.to_string_lossy().into()),
            selector: exe.to_string_lossy().into(),
        });
    }
    let mac = PathBuf::from("/Applications/RetroArch.app/Contents/MacOS/RetroArch");
    if mac.is_file() {
        out.push(RetroArchInstall {
            kind: InstallKind::AppBundle,
            label: "RetroArch (Applications)".into(),
            program: mac.to_string_lossy().into(),
            prefix_args: vec![],
            cores_dir: Some(
                home()
                    .join("Library/Application Support/RetroArch/cores")
                    .to_string_lossy()
                    .into(),
            ),
            selector: mac.to_string_lossy().into(),
        });
    }
    out
}

fn custom_install(path: &str) -> Option<RetroArchInstall> {
    if let Some(id) = path.strip_prefix("flatpak:") {
        return Some(RetroArchInstall {
            kind: InstallKind::Flatpak,
            label: format!("RetroArch (Flatpak {id})"),
            program: "flatpak".into(),
            prefix_args: vec!["run".into(), id.into()],
            cores_dir: Some(
                home()
                    .join(".var/app")
                    .join(id)
                    .join("config/retroarch/cores")
                    .to_string_lossy()
                    .into(),
            ),
            selector: path.into(),
        });
    }
    let p = PathBuf::from(path);
    if !p.is_file() {
        return None;
    }
    let cores = p.parent().map(|d| d.join("cores")).filter(|c| c.is_dir());
    Some(RetroArchInstall {
        kind: InstallKind::Custom,
        label: format!("RetroArch ({})", p.display()),
        program: path.into(),
        prefix_args: vec![],
        cores_dir: cores.map(|c| c.to_string_lossy().into()),
        selector: path.into(),
    })
}

/// All installs found on this machine (custom first if configured).
pub fn detect_all(cfg: &EmulatorConfig) -> Vec<RetroArchInstall> {
    let mut all = Vec::new();
    if let Some(c) = cfg.retroarch_path.as_deref().and_then(custom_install) {
        all.push(c);
    }
    all.extend(flatpak_install());
    all.extend(steam_installs());
    all.extend(system_installs());
    let mut seen = std::collections::HashSet::new();
    all.retain(|i| seen.insert(i.selector.clone()));
    all
}

/// The install to use: the configured one, else the first detected.
pub fn resolve(cfg: &EmulatorConfig) -> Option<RetroArchInstall> {
    let mut install = match cfg.retroarch_path.as_deref() {
        Some(p) => {
            custom_install(p).or_else(|| detect_all(cfg).into_iter().find(|i| i.selector == p))
        }
        None => detect_all(cfg).into_iter().next(),
    }?;
    if let Some(dir) = &cfg.cores_dir {
        install.cores_dir = Some(dir.clone());
    }
    Some(install)
}

/// Is any RetroArch process running? (Linux: /proc; macOS: pgrep.)
pub fn any_retroarch_running() -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(rd) = std::fs::read_dir("/proc") {
            for e in rd.flatten() {
                if let Ok(comm) = std::fs::read_to_string(e.path().join("comm")) {
                    if comm.trim().eq_ignore_ascii_case("retroarch") {
                        return true;
                    }
                }
            }
        }
        false
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::process::Command::new("pgrep")
            .args(["-i", "-x", "retroarch"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}

/// Human guidance when RetroArch cannot be found.
pub fn install_guidance() -> Vec<String> {
    vec![
        "On Steam Deck, open Discover in Desktop Mode, search for \"RetroArch\" and install it (Flatpak).".into(),
        "Alternatively install RetroArch from Steam (it is free) — Pokémon Center scans every Steam library, including SD cards.".into(),
        "If RetroArch lives elsewhere (AppImage, custom build), set its path in Settings → Emulators.".into(),
    ]
}
