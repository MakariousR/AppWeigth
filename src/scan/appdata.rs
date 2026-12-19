//! AppData / ProgramData folders, unlisted program folders, and linking data to its app.

use std::path::PathBuf;

use super::{Builder, env_path};
use crate::knowledge::{self, norm};
use crate::model::{Category, Item};

/// Top-level folders of Program Files (and similar) that no installed program claims.
pub fn collect_program_folders(b: &mut Builder) {
    let mut roots: Vec<(PathBuf, &str)> = vec![];
    for var in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(p) = env_path(var) {
            if !roots.iter().any(|(r, _)| r == &p) {
                roots.push((p, "Program Files"));
            }
        }
    }
    if let Some(l) = env_path("LOCALAPPDATA") {
        roots.push((l.join("Programs"), "your per-user Programs folder"));
    }
    if let Some(d) = env_path("SystemDrive") {
        roots.push((PathBuf::from(format!("{}\\", d.display())), "the root of the drive"));
    }
    let skip_root = [
        "users", "program files", "program files (x86)", "programdata", "windows", "$recycle.bin",
        "system volume information", "recovery", "perflogs", "$winreagent", "documents and settings",
        "config.msi", "onedrivetemp", "windows.old", "$windows.~bt", "$windows.~ws", "$sysreset",
        "msocache",
    ];

    for (root, where_) in roots {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let Ok(md) = e.metadata() else { continue };
            if !md.is_dir() || md.file_type().is_symlink() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            if lower == "windowsapps" {
                continue;
            }
            if where_ == "the root of the drive" && (skip_root.contains(&lower.as_str()) || lower.starts_with('$')) {
                continue;
            }
            let p = e.path();
            if b.is_claimed(&p) {
                continue;
            }
            let inside = b.owners_inside(&p);
            let known = knowledge::folder(&name);
            let (identity, related, needs_identify) = if let Some(k) = &known {
                (k.desc.to_string(), String::new(), false)
            } else if !inside.is_empty() {
                let names: Vec<String> = inside.iter().take(3).map(|&i| b.items[i].name.clone()).collect();
                (
                    format!("Folder in {where_} holding files next to {}", names.join(", ")),
                    names.join(", "),
                    false,
                )
            } else {
                (String::new(), String::new(), true)
            };
            let mut notes = vec![];
            if needs_identify {
                notes.push(format!(
                    "This folder in {where_} isn't listed in Windows' installed apps. It may be a portable app, a leftover from an uninstalled program, or a component installed by another program."
                ));
            }
            b.add(Item {
                name,
                category: Category::Program,
                identity,
                related,
                path: Some(p),
                needs_identify,
                link_hint: known.map(|k| k.app_hint.to_string()).unwrap_or_default(),
                notes,
                ..Default::default()
            });
        }
    }
}

/// Top-level folders of AppData\Local, Roaming, LocalLow and ProgramData.
pub fn collect(b: &mut Builder) {
    let mut roots: Vec<(PathBuf, &str)> = vec![];
    if let Some(l) = env_path("LOCALAPPDATA") {
        roots.push((l.clone(), "AppData\\Local"));
        if let Some(parent) = l.parent() {
            roots.push((parent.join("LocalLow"), "AppData\\LocalLow"));
        }
    }
    if let Some(r) = env_path("APPDATA") {
        roots.push((r, "AppData\\Roaming"));
    }
    if let Some(pd) = env_path("ProgramData") {
        roots.push((pd, "ProgramData"));
    }

    for (root, label) in roots {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let Ok(md) = e.metadata() else { continue };
            if !md.is_dir() || md.file_type().is_symlink() {
                continue;
            }
            let p = e.path();
            if b.is_claimed(&p) {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if name.eq_ignore_ascii_case("Programs") && label == "AppData\\Local" {
                continue; // handled by collect_program_folders
            }
            let known = knowledge::folder(&name);
            let identity = known
                .as_ref()
                .map(|k| k.desc.to_string())
                .unwrap_or_else(|| format!("Settings, cache or data stored in {label}"));
            b.add(Item {
                name: format!("{name}  ({label})"),
                category: Category::AppData,
                identity,
                path: Some(p),
                needs_identify: known.is_none(),
                link_hint: known.map(|k| k.app_hint.to_string()).unwrap_or_default(),
                ..Default::default()
            });
        }
    }
}

/// Link data folders to the single installed app they belong to, when we can tell.
pub fn link(items: &mut [Item]) {
    // Candidate owners: registered programs and real Store apps.
    let apps: Vec<(usize, String, String)> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| {
            (it.category == Category::Program && !it.needs_identify && it.identity.starts_with("Installed program"))
                || (it.category == Category::StoreApp && !it.identity.starts_with("Shared runtime"))
        })
        .map(|(i, it)| (i, norm(&it.name), norm(&it.publisher)))
        .collect();

    let stop = ["packages", "programs", "temp", "microsoft", "windows", "common", "data", "cache"];

    for i in 0..items.len() {
        let it = &items[i];
        if it.category != Category::AppData && !(it.category == Category::Program && it.needs_identify) {
            continue;
        }
        let folder = it
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|f| norm(&f.to_string_lossy()))
            .unwrap_or_default();
        if folder.len() < 3 || stop.contains(&folder.as_str()) {
            continue;
        }

        let hint = it.link_hint.clone();
        let by_hint: Vec<usize> = if hint.is_empty() {
            vec![]
        } else {
            apps.iter().filter(|(_, n, _)| n.contains(&hint)).map(|(i, _, _)| *i).collect()
        };
        let by_name: Vec<usize> = apps
            .iter()
            .filter(|(_, n, _)| {
                n == &folder
                    || (folder.len() >= 4 && n.starts_with(&folder))
                    || (n.len() >= 4 && folder.starts_with(n.as_str()))
            })
            .map(|(i, _, _)| *i)
            .collect();
        let by_pub: Vec<usize> = apps
            .iter()
            .filter(|(_, _, p)| p.len() >= 4 && folder.len() >= 4 && p.starts_with(&folder))
            .map(|(i, _, _)| *i)
            .collect();

        let pick = [&by_hint, &by_name, &by_pub].into_iter().find(|v| !v.is_empty());
        let Some(cands) = pick else { continue };
        if cands.len() == 1 && cands[0] != i {
            let owner = cands[0];
            let owner_name = items[owner].name.clone();
            let it = &mut items[i];
            it.linked_to = Some(owner);
            if it.needs_identify {
                it.needs_identify = false;
                it.identity = if it.category == Category::AppData {
                    format!("Data, settings and cache of {owner_name}")
                } else {
                    format!("More files of {owner_name}")
                };
            }
            it.related = owner_name;
        } else {
            let names: Vec<String> = cands.iter().take(3).map(|&c| items[c].name.clone()).collect();
            let more = if cands.len() > 3 { format!(" and {} more", cands.len() - 3) } else { String::new() };
            items[i].related = format!("{}{more}", names.join(", "));
        }
    }
}
