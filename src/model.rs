use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord, Default)]
pub enum Category {
    Program,
    StoreApp,
    DevTool,
    #[default]
    AppData,
    System,
    UserFiles,
    Project,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Program,
        Category::StoreApp,
        Category::DevTool,
        Category::AppData,
        Category::System,
        Category::UserFiles,
        Category::Project,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Program => "Programs",
            Category::StoreApp => "Store apps",
            Category::DevTool => "Dev tools & packages",
            Category::AppData => "App data",
            Category::System => "Windows & temp",
            Category::UserFiles => "Your files",
            Category::Project => "Project dependencies",
        }
    }
}

/// One entry inside an item's folder (used for the "What's inside" breakdown).
#[derive(Clone, Debug)]
pub struct Child {
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
}

/// Something that takes space on disk: a program, a cache, a data folder…
#[derive(Clone, Debug, Default)]
pub struct Item {
    pub name: String,
    pub category: Category,
    /// Human explanation of what this is.
    pub identity: String,
    pub publisher: String,
    pub version: String,
    /// Main folder (or file) that gets measured.
    pub path: Option<PathBuf>,
    /// Extra data folder that belongs to the item (Store apps' LocalAppData\Packages\…).
    pub data_path: Option<PathBuf>,
    /// Size already known without walking (e.g. pagefile.sys).
    pub preset_size: Option<u64>,
    /// Size the installer wrote in the registry (often inaccurate).
    pub reported_size: Option<u64>,
    pub size: u64,
    pub data_size: u64,
    pub files: u64,
    pub errors: u64,
    pub measured: bool,
    pub children: Vec<Child>,
    pub notes: Vec<String>,
    /// Free-text guess of who owns this (when not linked to a single app).
    pub related: String,
    /// Index of the program/Store app this data folder belongs to.
    pub linked_to: Option<usize>,
    /// Normalized fragment of an app name used to link this folder to an app.
    pub link_hint: String,
    /// Try to identify the folder by looking at the programs inside it.
    pub needs_identify: bool,
}

impl Item {
    /// True when we only have the installer-reported size, not a measured one.
    pub fn uses_reported(&self) -> bool {
        (!self.measured || self.size + self.data_size == 0) && self.reported_size.is_some()
    }

    pub fn total(&self) -> u64 {
        if self.uses_reported() {
            self.reported_size.unwrap_or(0)
        } else {
            self.size + self.data_size
        }
    }

    pub fn location_text(&self) -> String {
        match (&self.path, &self.data_path) {
            (Some(p), _) => p.display().to_string(),
            (None, Some(d)) => d.display().to_string(),
            _ => "—".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Drive {
    pub root: String,
    pub total: u64,
    pub free: u64,
}

pub struct ScanResult {
    pub items: Vec<Item>,
    pub drives: Vec<Drive>,
    pub elapsed: Duration,
}
