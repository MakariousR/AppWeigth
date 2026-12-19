//! Orchestrates a full scan: collect items from every source, then measure them in parallel.

pub mod appdata;
pub mod devtools;
pub mod projects;
pub mod registry;
pub mod store;
pub mod system;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;

use crate::knowledge;
use crate::model::{Category, Item, ScanResult};
use crate::size;
use crate::winapi;

#[derive(Default)]
pub struct Progress {
    pub stage: Mutex<String>,
    pub done: AtomicUsize,
    pub total: AtomicUsize,
}

impl Progress {
    pub fn set_stage(&self, s: impl Into<String>) {
        *self.stage.lock().unwrap() = s.into();
    }

    pub fn text(&self) -> String {
        let stage = self.stage.lock().unwrap().clone();
        let done = self.done.load(Ordering::Relaxed);
        let total = self.total.load(Ordering::Relaxed);
        if total > 0 {
            format!("{stage} {done}/{total}")
        } else if done > 0 {
            format!("{stage} ({done} folders checked)")
        } else {
            stage
        }
    }
}

/// Collects items and makes sure every path is owned by exactly one item.
#[derive(Default)]
pub struct Builder {
    pub items: Vec<Item>,
    claimed: HashMap<String, usize>,
}

impl Builder {
    pub fn is_claimed(&self, p: &Path) -> bool {
        self.claimed.contains_key(&size::key(p))
    }

    /// Items that own a folder strictly inside `p`.
    pub fn owners_inside(&self, p: &Path) -> Vec<usize> {
        let k = format!("{}\\", size::key(p).trim_end_matches('\\'));
        let mut v: Vec<usize> = self
            .claimed
            .iter()
            .filter(|(c, _)| c.starts_with(&k))
            .map(|(_, i)| *i)
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    pub fn add(&mut self, mut item: Item) -> usize {
        let idx = self.items.len();
        for slot in [&mut item.path, &mut item.data_path] {
            if let Some(p) = slot.clone() {
                let k = size::key(&p);
                if let Some(&other) = self.claimed.get(&k) {
                    let other_name = self.items[other].name.clone();
                    item.notes.push(format!(
                        "Shares the folder {} with \"{other_name}\"; its size is counted there.",
                        p.display()
                    ));
                    *slot = None;
                } else {
                    self.claimed.insert(k, idx);
                }
            }
        }
        self.items.push(item);
        idx
    }
}

pub fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

pub fn run(progress: &Progress) -> ScanResult {
    let start = Instant::now();
    let mut b = Builder::default();

    progress.set_stage("Reading installed programs…");
    registry::collect(&mut b);
    progress.set_stage("Listing Microsoft Store apps…");
    store::collect(&mut b);
    progress.set_stage("Looking for dev tools, packages and caches…");
    devtools::collect(&mut b);
    progress.set_stage("Checking Windows and temp files…");
    system::collect(&mut b);
    system::collect_user_folders(&mut b);
    progress.set_stage("Checking Program Files for unlisted programs…");
    appdata::collect_program_folders(&mut b);
    progress.set_stage("Checking app data folders…");
    appdata::collect(&mut b);
    appdata::link(&mut b.items);

    let excludes: HashSet<String> = b.claimed.keys().cloned().collect();
    let mut items = b.items;
    progress.total.store(items.len(), Ordering::Relaxed);
    progress.set_stage("Measuring sizes…");

    items.par_iter_mut().for_each(|it| {
        measure_item(it, &excludes);
        progress.done.fetch_add(1, Ordering::Relaxed);
    });

    let drives = winapi::drives();
    add_unaccounted(&mut items, &drives);

    ScanResult {
        items,
        drives,
        elapsed: start.elapsed(),
    }
}

/// Space that is used on a drive but not explained by any measured item.
fn add_unaccounted(items: &mut Vec<Item>, drives: &[crate::model::Drive]) {
    let sys_drive = env_path("SystemDrive")
        .map(|d| size::key(&PathBuf::from(format!("{}\\", d.display()))))
        .unwrap_or_else(|| "c:\\".into());
    for d in drives {
        let root = size::key(Path::new(&d.root));
        let on_drive = |p: &Option<PathBuf>| p.as_ref().is_some_and(|p| size::key(p).starts_with(&root));
        let counted: u64 = items
            .iter()
            .filter(|it| it.measured && !it.uses_reported())
            .map(|it| {
                (if on_drive(&it.path) { it.size } else { 0 })
                    + (if on_drive(&it.data_path) { it.data_size } else { 0 })
            })
            .sum();
        let used = d.total.saturating_sub(d.free);
        let rest = used.saturating_sub(counted);
        if rest < 512 << 20 {
            continue;
        }
        let (name, category, identity, notes) = if root == sys_drive {
            (
                format!("Unaccounted space on {}", d.root),
                Category::System,
                "Space AppWeight can't see: System Restore points, protected system folders, other user accounts, file system metadata".to_string(),
                vec![
                    "Running AppWeight as administrator lets it read more of these folders.".to_string(),
                    "System Restore points: Settings › System › About › System protection › Configure (shows and limits their size).".to_string(),
                ],
            )
        } else {
            (
                format!("Other files on {}", d.root),
                Category::UserFiles,
                "Files on this drive that don't belong to any app (your own files, projects, games libraries…)".to_string(),
                vec!["Use \"Find project dependencies\" on this drive to find node_modules, venvs and build folders.".to_string()],
            )
        };
        items.push(Item {
            name,
            category,
            identity,
            preset_size: Some(rest),
            measured: true,
            size: rest,
            notes,
            ..Default::default()
        });
    }
}

pub fn measure_item(it: &mut Item, ex: &HashSet<String>) {
    if let Some(p) = &it.path {
        let (st, children) = size::measure(p, ex);
        it.size = st.bytes;
        it.files += st.files;
        it.errors += st.errors;
        it.children = children;
        it.measured = true;
    }
    if let Some(p) = &it.data_path {
        let (st, _) = size::measure(p, ex);
        it.data_size = st.bytes;
        it.files += st.files;
        it.errors += st.errors;
        it.measured = true;
    }
    if let Some(s) = it.preset_size {
        it.size = s;
        it.measured = true;
    }
    if it.needs_identify {
        if let Some(p) = &it.path {
            match knowledge::identify_folder(p) {
                Some((what, company)) => {
                    it.identity = what;
                    if it.publisher.is_empty() {
                        it.publisher = company;
                    }
                }
                None if it.identity.is_empty() => {
                    it.identity = "Unknown: no program found inside to identify it".into();
                }
                None => {}
            }
        }
    }
}
