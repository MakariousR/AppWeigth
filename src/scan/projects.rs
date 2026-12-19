//! Finds dependency / build folders inside your projects (node_modules, venvs, Rust target…).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use rayon::prelude::*;

use super::{Progress, measure_item};
use crate::model::{Category, Item};

struct Found {
    path: PathBuf,
    kind: &'static str,
    what: &'static str,
}

const SKIP: [&str; 10] = [
    ".git", "$recycle.bin", "system volume information", "windows", "appdata", "program files",
    "program files (x86)", "programdata", ".svn", ".hg",
];

fn has(dir: &Path, file: &str) -> bool {
    dir.join(file).exists()
}

fn has_ext(dir: &Path, ext: &str) -> bool {
    std::fs::read_dir(dir)
        .map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(ext)))
        .unwrap_or(false)
}

fn classify(parent: &Path, name: &str, path: &Path) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "node_modules" => ("node_modules", "npm packages for this project. Safe to delete; restore with `npm install`"),
        ".venv" | "venv" | "env" | ".env" if has(path, "pyvenv.cfg") => {
            ("Python venv", "Python virtual environment. Safe to delete; recreate it and `pip install -r requirements.txt`")
        }
        "target" if has(parent, "Cargo.toml") => ("Rust target", "Rust build output. Safe to delete (`cargo clean`)"),
        ".gradle" if has(parent, "settings.gradle") || has(parent, "settings.gradle.kts") || has(parent, "build.gradle") || has(parent, "build.gradle.kts") => {
            ("Gradle cache", "Project Gradle cache. Safe to delete")
        }
        "build" if has(parent, "build.gradle") || has(parent, "build.gradle.kts") || has(parent, "pubspec.yaml") || has(parent, "CMakeLists.txt") => {
            ("Build output", "Build output. Safe to delete; rebuilt on next build")
        }
        ".next" => ("Next.js cache", "Next.js build output and cache. Safe to delete"),
        ".nuxt" | ".svelte-kit" | ".angular" | ".turbo" | ".parcel-cache" => ("JS framework cache", "Framework build cache. Safe to delete"),
        ".dart_tool" => ("Dart tool cache", "Dart/Flutter tool cache. Safe to delete (`flutter clean`)"),
        "pods" if has(parent, "Podfile") => ("CocoaPods", "iOS CocoaPods dependencies"),
        "vendor" if has(parent, "composer.json") => ("PHP vendor", "Composer packages. Restore with `composer install`"),
        "obj" | "bin" if has_ext(parent, ".csproj") || has_ext(parent, ".fsproj") => {
            (".NET build output", ".NET build output. Safe to delete (`dotnet clean`)")
        }
        "__pycache__" => return None,
        _ => return None,
    })
}

fn walk(dir: &Path, found: &Mutex<Vec<Found>>, progress: &Progress) {
    progress.done.fetch_add(1, Ordering::Relaxed);
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut subdirs = vec![];
    for e in rd.flatten() {
        let Ok(md) = e.metadata() else { continue };
        if !md.is_dir() || md.file_type().is_symlink() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_lowercase();
        if SKIP.contains(&name.as_str()) {
            continue;
        }
        let path = e.path();
        if let Some((kind, what)) = classify(dir, &name, &path) {
            found.lock().unwrap().push(Found { path, kind, what });
        } else {
            subdirs.push(path);
        }
    }
    subdirs.par_iter().for_each(|d| walk(d, found, progress));
}

pub fn scan(roots: Vec<PathBuf>, progress: &Progress) -> Vec<Item> {
    progress.set_stage("Searching for project dependency folders…");
    let found = Mutex::new(Vec::new());
    roots.par_iter().for_each(|r| walk(r, &found, progress));
    let found = found.into_inner().unwrap();

    progress.done.store(0, Ordering::Relaxed);
    progress.total.store(found.len(), Ordering::Relaxed);
    progress.set_stage("Measuring dependency folders…");
    let none = HashSet::new();
    let mut items: Vec<Item> = found
        .into_par_iter()
        .map(|f| {
            let project = f
                .path
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let mut it = Item {
                name: format!("{project}  ›  {}", f.kind),
                category: Category::Project,
                identity: f.what.to_string(),
                related: project,
                path: Some(f.path),
                notes: vec!["This folder is inside one of your folders, so its size is also part of that folder's total.".into()],
                ..Default::default()
            };
            measure_item(&mut it, &none);
            progress.done.fetch_add(1, Ordering::Relaxed);
            it
        })
        .collect();
    items.sort_by(|a, b| b.total().cmp(&a.total()));
    items
}
