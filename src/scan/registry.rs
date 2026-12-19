//! Installed programs, as listed in "Settings › Apps" (registry Uninstall keys).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

use super::{Builder, env_path};
use crate::model::{Category, Item};
use crate::size;

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL_WOW: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

/// Folders that are far too broad to be one app's install location.
fn blocked_roots() -> HashSet<String> {
    let mut v = vec![];
    for var in [
        "SystemDrive", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData",
        "USERPROFILE", "LOCALAPPDATA", "APPDATA", "SystemRoot", "CommonProgramFiles",
        "CommonProgramFiles(x86)",
    ] {
        if let Some(p) = env_path(var) {
            v.push(p);
        }
    }
    if let Some(l) = env_path("LOCALAPPDATA") {
        v.push(l.join("Programs"));
        v.push(l.join("Microsoft"));
    }
    if let Some(r) = env_path("APPDATA") {
        v.push(r.join("Microsoft"));
    }
    if let Some(pf) = env_path("ProgramFiles") {
        v.push(pf.join("WindowsApps"));
        v.push(pf.join("Microsoft"));
    }
    v.iter().map(|p| size::key(p)).collect()
}

fn usable(p: &Path, blocked: &HashSet<String>, strict: bool) -> bool {
    let k = size::key(p);
    if k.len() <= 3 || blocked.contains(&k) || !p.is_dir() {
        return false;
    }
    if let Some(win) = env_path("SystemRoot") {
        if k.starts_with(&size::key(&win)) {
            return false;
        }
    }
    // Paths derived from the uninstaller/icon may point at installer caches.
    if strict && (k.contains("package cache") || k.contains("\\installer") || k.contains("\\temp")) {
        return false;
    }
    true
}

/// "C:\App\app.exe",0  →  C:\App
fn dir_of_command(cmd: &str) -> Option<PathBuf> {
    let cmd = cmd.trim();
    let exe = if let Some(rest) = cmd.strip_prefix('"') {
        rest.split('"').next()?.to_string()
    } else {
        let lower = cmd.to_lowercase();
        let end = lower.find(".exe").map(|i| i + 4).unwrap_or(cmd.len());
        cmd[..end].split(',').next()?.to_string()
    };
    if exe.to_lowercase().contains("msiexec") {
        return None;
    }
    Path::new(exe.trim()).parent().map(Path::to_path_buf)
}

fn clean_dir(s: &str) -> Option<PathBuf> {
    let s = s.trim().trim_matches('"').trim();
    if s.is_empty() {
        return None;
    }
    Some(PathBuf::from(s))
}

pub fn collect(b: &mut Builder) {
    let blocked = blocked_roots();
    let sources = [
        (RegKey::predef(HKEY_LOCAL_MACHINE), UNINSTALL, "all users"),
        (RegKey::predef(HKEY_LOCAL_MACHINE), UNINSTALL_WOW, "all users, 32-bit"),
        (RegKey::predef(HKEY_CURRENT_USER), UNINSTALL, "just you"),
    ];
    let mut seen = HashSet::new();

    for (hive, path, scope) in sources {
        let Ok(root) = hive.open_subkey(path) else { continue };
        for sub in root.enum_keys().flatten() {
            let Ok(k) = root.open_subkey(&sub) else { continue };
            let name: String = k.get_value("DisplayName").unwrap_or_default();
            let name = name.trim().to_string();
            if name.is_empty() {
                continue;
            }
            let system: u32 = k.get_value("SystemComponent").unwrap_or(0);
            if system == 1 || k.get_value::<String, _>("ParentKeyName").is_ok() {
                continue;
            }
            let release: String = k.get_value("ReleaseType").unwrap_or_default();
            if ["update", "hotfix", "security"].iter().any(|r| release.to_lowercase().contains(r)) {
                continue;
            }
            let version: String = k.get_value("DisplayVersion").unwrap_or_default();
            if !seen.insert((name.to_lowercase(), version.clone())) {
                continue;
            }
            let publisher: String = k.get_value("Publisher").unwrap_or_default();
            let est: Option<u32> = k.get_value("EstimatedSize").ok();
            let date: String = k.get_value("InstallDate").unwrap_or_default();

            let loc: String = k.get_value("InstallLocation").unwrap_or_default();
            let icon: String = k.get_value("DisplayIcon").unwrap_or_default();
            let uninst: String = k.get_value("UninstallString").unwrap_or_default();
            let location = clean_dir(&loc)
                .filter(|p| usable(p, &blocked, false))
                .or_else(|| dir_of_command(&icon).filter(|p| usable(p, &blocked, true)))
                .or_else(|| dir_of_command(&uninst).filter(|p| usable(p, &blocked, true)));

            let mut notes = vec![];
            if date.len() == 8 {
                notes.push(format!("Installed on {}-{}-{}", &date[0..4], &date[4..6], &date[6..8]));
            }
            if location.is_none() {
                notes.push("The installer didn't record its folder, so the size shown is the one it reported to Windows.".into());
            }
            notes.push("Uninstall from Settings › Apps › Installed apps.".into());

            b.add(Item {
                name,
                category: Category::Program,
                identity: format!("Installed program ({scope})"),
                publisher: publisher.trim().to_string(),
                version,
                path: location,
                reported_size: est.filter(|&e| e > 0).map(|e| e as u64 * 1024),
                notes,
                ..Default::default()
            });
        }
    }
}
