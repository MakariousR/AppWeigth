//! Fast, parallel folder size measurement.
//!
//! * Symlinks and junctions are never followed (avoids double counting).
//! * Cloud-only files (OneDrive "online only") count as 0 bytes, because they
//!   don't use local disk space.
//! * Folders listed in `excludes` are skipped: they are measured as their own item.

use std::collections::HashSet;
use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use rayon::prelude::*;

use crate::model::Child;

const ATTR_OFFLINE: u32 = 0x1000;
const ATTR_RECALL_ON_OPEN: u32 = 0x4_0000;
const ATTR_RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;

#[derive(Default, Clone, Copy, Debug)]
pub struct Stats {
    pub bytes: u64,
    pub files: u64,
    pub errors: u64,
}

impl std::ops::Add for Stats {
    type Output = Stats;
    fn add(self, o: Stats) -> Stats {
        Stats {
            bytes: self.bytes + o.bytes,
            files: self.files + o.files,
            errors: self.errors + o.errors,
        }
    }
}

/// Normalized key used to compare paths (case-insensitive, no trailing slash).
pub fn key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).to_string();
    let trimmed = s.trim_end_matches('\\');
    if trimmed.ends_with(':') {
        format!("{trimmed}\\")
    } else {
        trimmed.to_string()
    }
}

fn file_bytes(md: &Metadata) -> u64 {
    let attr = md.file_attributes();
    if attr & (ATTR_OFFLINE | ATTR_RECALL_ON_OPEN | ATTR_RECALL_ON_DATA_ACCESS) != 0 {
        0
    } else {
        md.len()
    }
}

/// Recursive size of a directory.
pub fn dir_size(path: &Path, ex: &HashSet<String>) -> Stats {
    let rd = match std::fs::read_dir(path) {
        Ok(r) => r,
        Err(_) => return Stats { errors: 1, ..Default::default() },
    };
    let mut st = Stats::default();
    let mut subdirs = Vec::new();
    for e in rd {
        let Ok(e) = e else {
            st.errors += 1;
            continue;
        };
        let Ok(md) = e.metadata() else {
            st.errors += 1;
            continue;
        };
        if md.file_type().is_symlink() {
            continue;
        }
        if md.is_dir() {
            let p = e.path();
            if !ex.is_empty() && ex.contains(&key(&p)) {
                continue;
            }
            subdirs.push(p);
        } else {
            st.files += 1;
            st.bytes += file_bytes(&md);
        }
    }
    let sub = subdirs
        .par_iter()
        .map(|p| dir_size(p, ex))
        .reduce(Stats::default, |a, b| a + b);
    st + sub
}

/// Measure a file or folder, returning the total and a per-child breakdown
/// (largest first, at most 200 entries).
pub fn measure(path: &Path, ex: &HashSet<String>) -> (Stats, Vec<Child>) {
    let md = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return (Stats { errors: 1, ..Default::default() }, vec![]),
    };
    if !md.is_dir() {
        return (Stats { bytes: file_bytes(&md), files: 1, errors: 0 }, vec![]);
    }
    let rd = match std::fs::read_dir(path) {
        Ok(r) => r,
        Err(_) => return (Stats { errors: 1, ..Default::default() }, vec![]),
    };
    let mut st = Stats::default();
    let mut entries = Vec::new();
    for e in rd {
        match e {
            Ok(e) => entries.push(e),
            Err(_) => st.errors += 1,
        }
    }
    let results: Vec<(Option<Child>, Stats)> = entries
        .par_iter()
        .map(|e| {
            let Ok(md) = e.metadata() else {
                return (None, Stats { errors: 1, ..Default::default() });
            };
            if md.file_type().is_symlink() {
                return (None, Stats::default());
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if md.is_dir() {
                let p = e.path();
                if ex.contains(&key(&p)) {
                    return (None, Stats::default());
                }
                let s = dir_size(&p, ex);
                (Some(Child { name, size: s.bytes, is_dir: true }), s)
            } else {
                let b = file_bytes(&md);
                (Some(Child { name, size: b, is_dir: false }), Stats { bytes: b, files: 1, errors: 0 })
            }
        })
        .collect();

    let mut children = Vec::new();
    for (c, s) in results {
        st = st + s;
        if let Some(c) = c {
            children.push(c);
        }
    }
    children.sort_by(|a, b| b.size.cmp(&a.size));
    children.truncate(200);
    (st, children)
}
