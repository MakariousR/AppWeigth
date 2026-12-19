//! Windows itself, swap/hibernation files, temp folders, recycle bin and the user's own folders.

use std::path::PathBuf;

use super::{Builder, env_path};
use crate::model::{Category, Item};

fn sys(b: &mut Builder, name: &str, what: &str, path: PathBuf, notes: &[&str]) {
    if path.exists() && !b.is_claimed(&path) {
        b.add(Item {
            name: name.into(),
            category: Category::System,
            identity: what.into(),
            path: Some(path),
            notes: notes.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        });
    }
}

pub fn collect(b: &mut Builder) {
    let drive = env_path("SystemDrive")
        .map(|d| PathBuf::from(format!("{}\\", d.display())))
        .unwrap_or_else(|| PathBuf::from("C:\\"));
    let win = env_path("SystemRoot").unwrap_or_else(|| drive.join("Windows"));

    sys(b, "Windows component store (WinSxS)", "Copies of Windows components kept for updates and repairs. Many files are hard links, so the real size is smaller than shown", win.join("WinSxS"),
        &["Shrink it safely with Disk Cleanup › Clean up system files, or `Dism /Online /Cleanup-Image /StartComponentCleanup`. Never delete it manually."]);
    sys(b, "Windows Update downloads", "Update files already downloaded by Windows Update", win.join("SoftwareDistribution").join("Download"),
        &["Disk Cleanup › 'Windows Update Cleanup' removes these."]);
    sys(b, "Windows Installer cache", "Copies of .msi installers needed to repair or uninstall programs", win.join("Installer"),
        &["Do not delete manually: programs may become impossible to uninstall."]);
    sys(b, "Windows temp files", "Temporary files created by Windows and services", win.join("Temp"),
        &["Safe to clean with Settings › System › Storage › Temporary files."]);
    sys(b, "Windows", "Windows operating system files", win.clone(), &[]);
    if let Some(t) = env_path("TEMP") {
        sys(b, "Your temp files", "Temporary files created by apps you use", t,
            &["Safe to clean with Settings › System › Storage › Temporary files."]);
    }
    sys(b, "Recycle Bin", "Files you deleted that are still in the Recycle Bin", drive.join("$Recycle.Bin"),
        &["Empty the Recycle Bin to free this space."]);
    sys(b, "Windows.old (previous Windows)", "Backup of your previous Windows installation", drive.join("Windows.old"),
        &["Removed automatically after ~10 days, or with Disk Cleanup › 'Previous Windows installation(s)'."]);
    sys(b, "Memory dumps", "Crash dumps written after a blue screen", win.join("Minidump"), &["Safe to delete."]);

    // Special files at the drive root.
    let specials = [
        ("pagefile.sys", "Page file (virtual memory)", "Windows uses it as extra memory. Its size is managed in System › Advanced › Performance › Virtual memory."),
        ("hiberfil.sys", "Hibernation file", "Holds RAM contents for hibernation / Fast Startup. `powercfg /h off` removes it (disables hibernation)."),
        ("swapfile.sys", "Swap file (Store apps)", "Used by Windows to suspend Store apps."),
        ("DumpStack.log", "Boot crash log", ""),
    ];
    if let Ok(rd) = std::fs::read_dir(&drive) {
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().to_lowercase();
            if let Some((file, what, note)) = specials.iter().find(|(f, _, _)| f.eq_ignore_ascii_case(&fname)) {
                if let Ok(md) = e.metadata() {
                    b.add(Item {
                        name: format!("{what} ({file})"),
                        category: Category::System,
                        identity: what.to_string(),
                        path: Some(e.path()),
                        preset_size: Some(md.len()),
                        notes: if note.is_empty() { vec![] } else { vec![note.to_string()] },
                        ..Default::default()
                    });
                }
            }
        }
    }
}

pub fn collect_user_folders(b: &mut Builder) {
    let Some(home) = env_path("USERPROFILE") else { return };
    let folders = [
        ("Downloads", "Files you downloaded"),
        ("Desktop", "Files on your desktop"),
        ("Documents", "Your documents"),
        ("Pictures", "Your pictures"),
        ("Videos", "Your videos"),
        ("Music", "Your music"),
    ];
    for (name, what) in folders {
        let p = home.join(name);
        if p.is_dir() && !b.is_claimed(&p) {
            b.add(Item {
                name: name.into(),
                category: Category::UserFiles,
                identity: what.into(),
                path: Some(p),
                ..Default::default()
            });
        }
    }
    if let Some(od) = env_path("OneDrive") {
        if od.is_dir() && !b.is_claimed(&od) {
            b.add(Item {
                name: "OneDrive".into(),
                category: Category::UserFiles,
                identity: "Your OneDrive folder. Only files kept on this device count; online-only files take no space".into(),
                path: Some(od),
                ..Default::default()
            });
        }
    }
    // Other accounts, Public and Default profiles.
    if let Some(users) = home.parent() {
        if let Ok(rd) = std::fs::read_dir(users) {
            for e in rd.flatten() {
                let Ok(md) = e.metadata() else { continue };
                let p = e.path();
                if !md.is_dir() || md.file_type().is_symlink() || p == home || b.is_claimed(&p) {
                    continue;
                }
                let name = e.file_name().to_string_lossy().to_string();
                let what = match name.to_lowercase().as_str() {
                    "public" => "Files shared between all accounts on this PC".to_string(),
                    "default" => "Template copied when a new user account is created".to_string(),
                    _ => format!("Files of the user account \"{name}\" (needs administrator to measure fully)"),
                };
                b.add(Item {
                    name: format!("User: {name}"),
                    category: Category::UserFiles,
                    identity: what,
                    path: Some(p),
                    ..Default::default()
                });
            }
        }
    }

    b.add(Item {
        name: "Other files in your user folder".into(),
        category: Category::UserFiles,
        identity: format!("Everything else in {} that isn't listed separately", home.display()),
        path: Some(home),
        ..Default::default()
    });
}
