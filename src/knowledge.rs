//! Built-in knowledge used to explain what a folder is, plus exe-based identification.

use std::path::{Path, PathBuf};

use crate::winapi;

pub struct Known {
    pub desc: &'static str,
    /// Normalized fragment of the owning app's name ("" = no specific app).
    pub app_hint: &'static str,
}

/// Lowercase alphanumeric only, used for fuzzy name matching.
pub fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Well-known folder names found in AppData, ProgramData and Program Files.
pub fn folder(name: &str) -> Option<Known> {
    let n = name.to_lowercase();
    let (desc, app_hint) = match n.as_str() {
        "microsoft" => ("Microsoft apps and Windows features (Edge, Office, Teams, OneDrive, Defender…)", ""),
        "google" => ("Google apps, mainly Chrome (browser profiles and cache)", "googlechrome"),
        "mozilla" => ("Firefox / Thunderbird profiles and cache", "firefox"),
        "bravesoftware" => ("Brave browser profiles and cache", "brave"),
        "opera software" => ("Opera browser profiles and cache", "opera"),
        "vivaldi" => ("Vivaldi browser profiles and cache", "vivaldi"),
        "code" => ("VS Code settings, workspace storage and caches", "visualstudiocode"),
        "cursor" => ("Cursor editor settings and caches", "cursor"),
        "windsurf" => ("Windsurf editor settings and caches", "windsurf"),
        "discord" => ("Discord app and its cache", "discord"),
        "slack" => ("Slack app and its cache", "slack"),
        "spotify" => ("Spotify app and offline music cache", "spotify"),
        "zoom" => ("Zoom meetings app files", "zoom"),
        "whatsapp" => ("WhatsApp data and media", "whatsapp"),
        "telegram desktop" => ("Telegram data and downloaded media", "telegram"),
        "postman" => ("Postman API client", "postman"),
        "githubdesktop" | "github desktop" => ("GitHub Desktop app", "githubdesktop"),
        "steam" => ("Steam client data", "steam"),
        "epicgameslauncher" | "epic" => ("Epic Games Launcher data and cache", "epicgames"),
        "nvidia" | "nvidia corporation" => ("NVIDIA drivers, GeForce software and shader caches", "nvidia"),
        "amd" => ("AMD driver data and shader caches", "amd"),
        "intel" => ("Intel driver and tool data", ""),
        "adobe" => ("Adobe apps data and caches", "adobe"),
        "obs-studio" => ("OBS Studio settings, logs and recordings cache", "obs"),
        "jetbrains" => ("JetBrains IDE caches, indexes and logs", "jetbrains"),
        "unity" => ("Unity editor caches", "unity"),
        "electron" => ("Electron framework caches", ""),
        "notepad++" => ("Notepad++ settings and backups", "notepad"),
        "teams" | "microsoft teams" => ("Microsoft Teams data and cache", "teams"),
        "d3dscache" => ("DirectX shader cache. Safe to delete; Windows rebuilds it", ""),
        "crashdumps" => ("Crash dumps written when apps crash. Safe to delete", ""),
        "squirreltemp" => ("Temporary files left by app updaters (Squirrel). Safe to delete", ""),
        "packages" => ("Data of Microsoft Store apps not matched to a listed app", ""),
        "programs" => ("Programs installed just for your user", ""),
        "temp" => ("Temporary files, mostly safe to delete", ""),
        "connecteddevicesplatform" => ("Windows connected-devices / timeline data", ""),
        "comms" => ("Windows Mail & Calendar data", ""),
        "virtualstore" => ("Old programs' redirected files (UAC virtualization)", ""),
        "common files" => ("Shared components used by several programs", ""),
        "windows defender" | "windows defender advanced threat protection" => ("Part of Windows: Microsoft Defender antivirus", ""),
        "windows nt" | "windows mail" | "windows media player" | "windows photo viewer"
        | "windows portable devices" | "windows sidebar" | "windowspowershell" | "windows security"
        | "internet explorer" | "modifiablewindowsapps" | "uninstall information"
        | "microsoft update health tools" | "windows multimedia platform" | "reference assemblies"
        | "msbuild" | "windows kits" => ("Part of Windows or its developer components", ""),
        "usoshared" | "usoprivate" | "regid.1991-06.com.microsoft" | "ssh" | "softwaredistribution"
        | "packagemanagement" | "windowsholographicdevices" => ("Windows internal data", ""),
        _ => return None,
    };
    Some(Known { desc, app_hint })
}

const BAD_EXE: [&str; 12] = [
    "unins", "uninstall", "update", "setup", "crash", "helper", "elevat", "installer", "report",
    "squirrel", "notification", "vc_redist",
];

/// Largest "main looking" .exe within a few levels of `dir`.
fn find_main_exe(dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(u64, PathBuf)> = None;
    let mut budget = 4000usize;
    let mut stack = vec![(dir.to_path_buf(), 0u32)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            if budget == 0 {
                return best.map(|b| b.1);
            }
            budget -= 1;
            let Ok(md) = e.metadata() else { continue };
            if md.file_type().is_symlink() {
                continue;
            }
            if md.is_dir() {
                if depth < 3 {
                    stack.push((e.path(), depth + 1));
                }
            } else {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if name.ends_with(".exe") && !BAD_EXE.iter().any(|b| name.contains(b)) {
                    // Prefer shallow executables: penalize depth.
                    let score = md.len() >> depth;
                    if best.as_ref().is_none_or(|(s, _)| score > *s) {
                        best = Some((score, e.path()));
                    }
                }
            }
        }
    }
    best.map(|b| b.1)
}

/// Try to tell what a folder is by reading the version info of the program inside it.
/// Returns (identity text, company).
pub fn identify_folder(dir: &Path) -> Option<(String, String)> {
    let exe = find_main_exe(dir)?;
    let info = winapi::exe_info(&exe)?;
    let what = if !info.description.is_empty() {
        info.description.clone()
    } else if !info.product.is_empty() {
        info.product.clone()
    } else {
        return None;
    };
    let file = exe.file_name()?.to_string_lossy().to_string();
    let product = if !info.product.is_empty() && info.product != what {
        format!(" — part of {}", info.product)
    } else {
        String::new()
    };
    Some((format!("Contains the program \"{what}\" ({file}){product}"), info.company))
}
