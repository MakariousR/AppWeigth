//! Demo mode (`appweight --demo`): realistic but entirely made-up data, for screen recordings.
//! Nothing from the real disk is read or shown, and "Open folder" actions do nothing.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::Duration;

use crate::model::{Category, Child, Drive, Item, ScanResult};
use crate::scan::Progress;

static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn enable() {
    ACTIVE.store(true, Ordering::Relaxed);
}

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

const GB: f64 = 1024.0 * 1024.0 * 1024.0;

fn b(gb: f64) -> u64 {
    (gb * GB) as u64
}

fn kids(list: &[(&str, f64)]) -> Vec<Child> {
    let mut v: Vec<Child> = list
        .iter()
        .map(|(n, gb)| Child { name: n.to_string(), size: b(*gb), is_dir: !n.contains('.') || n.starts_with('.') })
        .collect();
    v.sort_by(|a, b| b.size.cmp(&a.size));
    v
}

struct D {
    items: Vec<Item>,
    links: Vec<(usize, &'static str)>,
}

impl D {
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, cat: Category, name: &str, identity: &str, publisher: &str, path: &str, gb: f64, children: &[(&str, f64)]) -> usize {
        let size = b(gb);
        self.items.push(Item {
            name: name.into(),
            category: cat,
            identity: identity.into(),
            publisher: publisher.into(),
            path: (!path.is_empty()).then(|| PathBuf::from(path)),
            size,
            files: (size / 280_000).max(1),
            measured: true,
            children: kids(children),
            ..Default::default()
        });
        self.items.len() - 1
    }

    fn prog(&mut self, name: &str, publisher: &str, version: &str, path: &str, gb: f64, children: &[(&str, f64)]) -> usize {
        let i = self.add(Category::Program, name, "Installed program (all users)", publisher, path, gb, children);
        self.items[i].version = version.into();
        self.items[i].reported_size = Some(b(gb * 0.97));
        self.items[i].notes = vec!["Installed on 2026-03-14".into(), "Uninstall from Settings › Apps › Installed apps.".into()];
        i
    }

    fn data(&mut self, name: &str, identity: &str, path: &str, gb: f64, owner: &'static str, children: &[(&str, f64)]) {
        let i = self.add(Category::AppData, name, identity, "", path, gb, children);
        self.links.push((i, owner));
    }

    fn store(&mut self, name: &str, identity: &str, publisher: &str, pkg: &str, app_gb: f64, data_gb: f64) {
        let i = self.add(
            Category::StoreApp,
            name,
            identity,
            publisher,
            &format!(r"C:\Program Files\WindowsApps\{pkg}"),
            app_gb,
            &[("app", app_gb * 0.8), ("resources.pri", app_gb * 0.12), ("Assets", app_gb * 0.08)],
        );
        if data_gb > 0.0 {
            self.items[i].data_path = Some(PathBuf::from(format!(r"C:\Users\Demo\AppData\Local\Packages\{pkg}")));
            self.items[i].data_size = b(data_gb);
        }
        self.items[i].notes = vec![format!("Package: {pkg}"), "Uninstall from Settings › Apps › Installed apps.".into()];
    }

    fn dev(&mut self, name: &str, identity: &str, path: &str, gb: f64, children: &[(&str, f64)]) {
        self.add(Category::DevTool, name, identity, "", path, gb, children);
    }

    fn sys(&mut self, name: &str, identity: &str, path: &str, gb: f64, note: &str) -> usize {
        let i = self.add(Category::System, name, identity, "", path, gb, &[]);
        if !note.is_empty() {
            self.items[i].notes.push(note.into());
        }
        i
    }

    fn user(&mut self, name: &str, identity: &str, path: &str, gb: f64, children: &[(&str, f64)]) {
        self.add(Category::UserFiles, name, identity, "", path, gb, children);
    }
}

pub fn result() -> ScanResult {
    let mut d = D { items: vec![], links: vec![] };
    let pf = r"C:\Program Files";
    let local = r"C:\Users\Demo\AppData\Local";
    let roaming = r"C:\Users\Demo\AppData\Roaming";
    let home = r"C:\Users\Demo";

    // Programs
    d.prog("Starfall Odyssey", "Nebula Forge Studios", "1.8.2", r"D:\Games\Starfall Odyssey", 64.2,
        &[("Content", 58.9), ("Binaries", 3.1), ("Movies", 1.9), ("Engine", 0.3)]);
    d.prog("Visual Studio Community 2022", "Microsoft Corporation", "17.12.4", &format!(r"{pf}\Microsoft Visual Studio\2022\Community"), 9.8,
        &[("VC", 4.6), ("Common7", 2.9), ("MSBuild", 1.1), ("DIA SDK", 0.6), ("Team Tools", 0.6)]);
    d.prog("Adobe Photoshop 2025", "Adobe Inc.", "26.3", &format!(r"{pf}\Adobe\Adobe Photoshop 2025"), 5.6,
        &[("Required", 2.8), ("Plug-ins", 1.4), ("Presets", 0.9), ("Locales", 0.5)]);
    d.prog("Microsoft 365 - en-us", "Microsoft Corporation", "16.0.18129", &format!(r"{pf}\Microsoft Office"), 4.4,
        &[("root", 4.3), ("Updates", 0.1)]);
    d.prog("Docker Desktop", "Docker Inc.", "4.38.0", &format!(r"{pf}\Docker\Docker"), 2.9,
        &[("resources", 2.7), ("frontend", 0.2)]);
    d.prog("Steam", "Valve Corporation", "2.10.91", r"C:\Program Files (x86)\Steam", 2.1,
        &[("steamapps", 0.9), ("package", 0.6), ("bin", 0.4), ("logs", 0.2)]);
    d.prog("Blender", "Blender Foundation", "4.3.2", &format!(r"{pf}\Blender Foundation\Blender 4.3"), 1.2,
        &[("4.3", 1.0), ("blender.exe", 0.2)]);
    let chrome = d.prog("Google Chrome", "Google LLC", "131.0.6778", &format!(r"{pf}\Google\Chrome\Application"), 0.53,
        &[("131.0.6778.86", 0.52), ("chrome.exe", 0.003)]);
    d.prog("Microsoft Visual Studio Code (User)", "Microsoft Corporation", "1.96.2", &format!(r"{local}\Programs\Microsoft VS Code"), 0.62,
        &[("resources", 0.41), ("Code.exe", 0.17), ("locales", 0.04)]);
    d.prog("Discord", "Discord Inc.", "1.0.9175", &format!(r"{local}\Discord"), 0.41, &[("app-1.0.9175", 0.39), ("packages", 0.02)]);
    d.prog("Spotify", "Spotify AB", "1.2.52", &format!(r"{roaming}\Spotify"), 0.35, &[("Spotify.exe", 0.2), ("Apps", 0.15)]);
    d.prog("OBS Studio", "OBS Project", "31.0.1", &format!(r"{pf}\obs-studio"), 0.45, &[("bin", 0.3), ("data", 0.1), ("obs-plugins", 0.05)]);
    d.prog("Zoom Workplace", "Zoom Video Communications", "6.3.5", &format!(r"{roaming}\Zoom"), 0.5, &[("bin", 0.48), ("data", 0.02)]);
    d.prog("Git", "The Git Development Community", "2.47.1", &format!(r"{pf}\Git"), 0.41, &[("mingw64", 0.3), ("usr", 0.1)]);
    let py = d.prog("Python 3.13.1 (64-bit)", "Python Software Foundation", "3.13.1", "", 0.0, &[]);
    d.items[py].measured = false;
    d.items[py].reported_size = Some(b(0.11));
    d.items[py].notes.insert(1, "The installer didn't record its folder, so the size shown is the one it reported to Windows.".into());
    let left = d.add(Category::Program, "LegacyLauncher", "Contains the program \"Game Launcher\" (launcher.exe)", "Old Games Ltd.",
        r"C:\Program Files (x86)\LegacyLauncher", 1.3, &[("cache", 1.1), ("launcher.exe", 0.15), ("logs", 0.05)]);
    d.items[left].notes.push("This folder in Program Files isn't listed in Windows' installed apps. It may be a portable app, a leftover from an uninstalled program, or a component installed by another program.".into());
    let _ = chrome;

    // App data (linked to their app when possible)
    d.data("Google  (AppData\\Local)", "Google apps, mainly Chrome (browser profiles and cache)", &format!(r"{local}\Google"), 6.8, "Google Chrome",
        &[("Chrome", 6.7), ("Software Reporter Tool", 0.1)]);
    d.data("Code  (AppData\\Roaming)", "VS Code settings, workspace storage and caches", &format!(r"{roaming}\Code"), 2.4, "Microsoft Visual Studio Code (User)",
        &[("User", 1.6), ("CachedExtensionVSIXs", 0.4), ("Cache", 0.3), ("logs", 0.1)]);
    d.data("Spotify  (AppData\\Local)", "Spotify app and offline music cache", &format!(r"{local}\Spotify"), 3.2, "Spotify",
        &[("Storage", 3.1), ("Data", 0.1)]);
    d.data("discord  (AppData\\Roaming)", "Discord app and its cache", &format!(r"{roaming}\discord"), 1.1, "Discord",
        &[("Cache", 0.8), ("Code Cache", 0.2), ("GPUCache", 0.1)]);
    d.data("Steam  (AppData\\Local)", "Steam client data", &format!(r"{local}\Steam"), 0.6, "Steam", &[("htmlcache", 0.6)]);
    d.data("Adobe  (AppData\\Roaming)", "Adobe apps data and caches", &format!(r"{roaming}\Adobe"), 1.9, "Adobe Photoshop 2025",
        &[("Adobe Photoshop 2025", 1.4), ("Common", 0.5)]);
    let m = d.add(Category::AppData, "Microsoft  (AppData\\Local)", "Microsoft apps and Windows features (Edge, Office, Teams, OneDrive, Defender…)", "",
        &format!(r"{local}\Microsoft"), 3.1, &[("Edge", 1.4), ("Windows", 0.7), ("OneDrive", 0.6), ("Office", 0.4)]);
    d.items[m].related = "Microsoft Visual Studio Code (User), Microsoft 365 - en-us, Visual Studio Community 2022".into();
    d.add(Category::AppData, "NVIDIA  (AppData\\Local)", "NVIDIA drivers, GeForce software and shader caches", "", &format!(r"{local}\NVIDIA"), 1.4,
        &[("DXCache", 1.1), ("GLCache", 0.3)]);
    d.add(Category::AppData, "CrashDumps  (AppData\\Local)", "Crash dumps written when apps crash. Safe to delete", "", &format!(r"{local}\CrashDumps"), 0.8,
        &[("game.exe.4120.dmp", 0.5), ("explorer.exe.932.dmp", 0.3)]);
    d.add(Category::AppData, "AcmeSync  (AppData\\Roaming)", "Contains the program \"Acme Sync Client\" (acmesync.exe)", "Acme Software",
        &format!(r"{roaming}\AcmeSync"), 0.9, &[("db", 0.7), ("acmesync.exe", 0.1), ("logs", 0.1)]);
    d.add(Category::AppData, "Microsoft  (ProgramData)", "Microsoft apps and Windows features (Edge, Office, Teams, OneDrive, Defender…)", "",
        r"C:\ProgramData\Microsoft", 2.2, &[("Windows Defender", 1.3), ("Windows", 0.6), ("Search", 0.3)]);

    // Store apps
    d.store("WhatsApp", "Microsoft Store app", "WhatsApp Inc.", "5319275A.WhatsAppDesktop_cv1g1gvanyjgm", 0.31, 1.6);
    d.store("Netflix", "Microsoft Store app", "Netflix, Inc.", "4DF9E0F8.Netflix_mcm4njqhnhss8", 0.18, 2.8);
    d.store("Microsoft Teams", "Microsoft Store app", "Microsoft Corporation", "MSTeams_8wekyb3d8bbwe", 0.52, 1.2);
    d.store("Photos", "Built-in Windows app", "Microsoft Corporation", "Microsoft.Windows.Photos_8wekyb3d8bbwe", 0.61, 0.2);
    d.store("Paint", "Built-in Windows app", "Microsoft Corporation", "Microsoft.Paint_8wekyb3d8bbwe", 0.42, 0.01);
    d.store("Windows App Runtime", "Shared runtime used by other Store apps (removed automatically when no app needs it)", "Microsoft Corporation",
        "Microsoft.WindowsAppRuntime.1.6_8wekyb3d8bbwe", 0.29, 0.0);

    // Dev tools
    d.dev("Docker Desktop data", "Docker images, containers and volumes (WSL disk image). Clean with `docker system prune`", &format!(r"{local}\Docker"), 18.6,
        &[("wsl", 18.5), ("log", 0.1)]);
    d.dev("WSL: Ubuntu", "Linux distribution running in WSL. Its virtual disk (ext4.vhdx) grows but never shrinks on its own",
        &format!(r"{local}\Packages\CanonicalGroupLimited.Ubuntu_79rhkp1fndgsc\LocalState"), 12.3, &[("ext4.vhdx", 12.3)]);
    d.dev("Android SDK", "Android platforms, build tools, system images and emulators", &format!(r"{local}\Android\Sdk"), 11.2,
        &[("system-images", 5.8), ("ndk", 2.3), ("emulator", 1.1), ("platforms", 0.8), ("build-tools", 0.6), ("sources", 0.3), ("cmdline-tools", 0.2), ("platform-tools", 0.1)]);
    d.dev("Ollama models", "Local AI models downloaded with Ollama (`ollama rm <model>`)", &format!(r"{home}\.ollama"), 9.4, &[("models", 9.4)]);
    d.dev("Hugging Face models & datasets", "Machine-learning models and datasets downloaded by Hugging Face libraries", &format!(r"{home}\.cache\huggingface"), 6.2,
        &[("hub", 5.9), ("datasets", 0.3)]);
    d.dev("Gradle", "Gradle wrapper distributions, caches and daemons", &format!(r"{home}\.gradle"), 3.4, &[("caches", 2.6), ("wrapper", 0.7), ("daemon", 0.1)]);
    d.dev("Rust: rustup toolchains", "Rust compilers and standard libraries installed with rustup", &format!(r"{home}\.rustup"), 2.6,
        &[("toolchains", 2.5), ("downloads", 0.1)]);
    d.dev("npm cache", "Downloaded npm package archives. Safe to clear: `npm cache clean --force`", &format!(r"{local}\npm-cache"), 2.1,
        &[("_cacache", 2.0), ("_logs", 0.1)]);
    d.dev("NuGet packages", ".NET NuGet packages cache (`dotnet nuget locals all --clear`)", &format!(r"{home}\.nuget\packages"), 1.9,
        &[("microsoft.netcore.app.runtime.win-x64", 0.4), ("microsoft.aspnetcore.app.ref", 0.3), ("newtonsoft.json", 0.1)]);
    d.dev("pip cache", "Downloaded Python packages. Safe to clear: `pip cache purge`", &format!(r"{local}\pip\cache"), 1.7, &[("http-v2", 1.5), ("wheels", 0.2)]);
    d.dev("Rust: Cargo (crates & installed tools)", "Crates registry cache, git deps and tools installed with `cargo install`", &format!(r"{home}\.cargo"), 1.2,
        &[("registry", 1.0), ("bin", 0.15), ("git", 0.05)]);
    d.dev("VS Code extensions", "Extensions installed in Visual Studio Code", &format!(r"{home}\.vscode\extensions"), 1.1,
        &[("ms-python.python-2025.0.0", 0.3), ("ms-vscode.cpptools-1.23.0", 0.3), ("rust-lang.rust-analyzer-0.3.2", 0.1)]);
    d.dev("npm global packages", "Packages you installed with `npm install -g`", &format!(r"{roaming}\npm"), 0.9,
        &[("node_modules", 0.9)]);
    d.dev("Installer package cache", "Installers kept by Visual Studio, .NET and others for repair/uninstall. Don't delete manually", r"C:\ProgramData\Package Cache", 0.9, &[]);
    d.dev("Python (per-user installs)", "Python versions installed for your user, including their site-packages", &format!(r"{local}\Programs\Python"), 0.8,
        &[("Python313", 0.8)]);
    d.dev("Yarn cache", "Yarn package cache. Clean with `yarn cache clean`", &format!(r"{local}\Yarn"), 0.6, &[("Cache", 0.6)]);

    // Windows & temp
    d.sys("Windows", "Windows operating system files", r"C:\Windows", 21.5, "");
    let w = d.items.len() - 1;
    d.items[w].errors = 142;
    d.items[w].children = kids(&[("System32", 6.8), ("SysWOW64", 1.9), ("assembly", 1.6), ("Fonts", 0.6), ("Microsoft.NET", 1.1), ("SystemApps", 0.9)]);
    d.sys("Page file (virtual memory) (pagefile.sys)", "Page file (virtual memory)", r"C:\pagefile.sys", 16.0,
        "Windows uses it as extra memory. Its size is managed in System › Advanced › Performance › Virtual memory.");
    d.sys("Hibernation file (hiberfil.sys)", "Hibernation file", r"C:\hiberfil.sys", 12.7,
        "Holds RAM contents for hibernation / Fast Startup. `powercfg /h off` removes it (disables hibernation).");
    d.sys("Windows component store (WinSxS)", "Copies of Windows components kept for updates and repairs. Many files are hard links, so the real size is smaller than shown",
        r"C:\Windows\WinSxS", 9.8, "Shrink it safely with Disk Cleanup › Clean up system files. Never delete it manually.");
    let un = d.sys("Unaccounted space on C:\\", "Space AppWeight can't see: System Restore points, protected system folders, other user accounts, file system metadata", "", 9.6,
        "Running AppWeight as administrator lets it read more of these folders.");
    d.items[un].preset_size = Some(b(9.6));
    d.sys("Your temp files", "Temporary files created by apps you use", &format!(r"{local}\Temp"), 4.3, "Safe to clean with Settings › System › Storage › Temporary files.");
    d.sys("Windows Installer cache", "Copies of .msi installers needed to repair or uninstall programs", r"C:\Windows\Installer", 3.2,
        "Do not delete manually: programs may become impossible to uninstall.");
    d.sys("Windows Update downloads", "Update files already downloaded by Windows Update", r"C:\Windows\SoftwareDistribution\Download", 2.4,
        "Disk Cleanup › 'Windows Update Cleanup' removes these.");
    d.sys("Recycle Bin", "Files you deleted that are still in the Recycle Bin", r"C:\$Recycle.Bin", 1.9, "Empty the Recycle Bin to free this space.");

    // Your files
    d.user("Other files on D:\\", "Files on this drive that don't belong to any app (your own files, projects, games libraries…)", "", 146.0, &[]);
    d.user("Videos", "Your videos", &format!(r"{home}\Videos"), 38.2, &[("Captures", 21.4), ("Holiday 2026", 12.9), ("Screen recordings", 3.9)]);
    d.user("Downloads", "Files you downloaded", &format!(r"{home}\Downloads"), 24.6,
        &[("ubuntu-24.04-desktop-amd64.iso", 5.7), ("installers", 9.1), ("dataset.zip", 4.2), ("old-backups", 5.6)]);
    d.user("Pictures", "Your pictures", &format!(r"{home}\Pictures"), 12.1, &[("Camera Roll", 9.8), ("Screenshots", 1.9), ("Wallpapers", 0.4)]);
    d.user("OneDrive", "Your OneDrive folder. Only files kept on this device count; online-only files take no space", &format!(r"{home}\OneDrive"), 7.4,
        &[("Documents", 4.1), ("Pictures", 3.3)]);
    d.user("Documents", "Your documents", &format!(r"{home}\Documents"), 5.3, &[("Projects", 3.2), ("Work", 1.6), ("Scans", 0.5)]);
    d.user("Other files in your user folder", r"Everything else in C:\Users\Demo that isn't listed separately", home, 3.9,
        &[(".vscode", 0.1), ("Saved Games", 2.1), (".config", 0.4), ("AppData", 1.3)]);
    d.user("Desktop", "Files on your desktop", &format!(r"{home}\Desktop"), 1.8, &[("presentation.pptx", 0.3), ("notes", 0.1), ("export", 1.4)]);
    let other = d.items.iter().position(|i| i.name == "Other files on D:\\").unwrap();
    d.items[other].preset_size = Some(b(146.0));

    // Resolve links: data folder → its app.
    for (i, owner) in std::mem::take(&mut d.links) {
        if let Some(o) = d.items.iter().position(|x| x.name == owner) {
            d.items[i].linked_to = Some(o);
            d.items[i].related = owner.to_string();
        }
    }

    ScanResult {
        items: d.items,
        drives: vec![
            Drive { root: "C:\\".into(), total: b(476.0), free: b(58.4) },
            Drive { root: "D:\\".into(), total: b(931.0), free: b(658.0) },
        ],
        elapsed: Duration::from_millis(6400),
    }
}

/// Fake scan with visible progress, then the demo result.
pub fn run_scan(p: &Progress) -> ScanResult {
    let stages = [
        ("Reading installed programs…", 500),
        ("Listing Microsoft Store apps…", 600),
        ("Looking for dev tools, packages and caches…", 500),
        ("Checking Windows and temp files…", 400),
        ("Checking Program Files for unlisted programs…", 300),
        ("Checking app data folders…", 400),
    ];
    for (s, ms) in stages {
        p.set_stage(s);
        sleep(Duration::from_millis(ms));
    }
    let r = result();
    p.set_stage("Measuring sizes…");
    p.total.store(r.items.len(), Ordering::Relaxed);
    for _ in 0..r.items.len() {
        p.done.fetch_add(1, Ordering::Relaxed);
        sleep(Duration::from_millis(25));
    }
    r
}

/// Fake project-dependency search rooted at the folder the user typed.
pub fn run_projects(root: &Path, p: &Progress) -> Vec<Item> {
    p.set_stage("Searching for project dependency folders…");
    for _ in 0..60 {
        p.done.fetch_add(173, Ordering::Relaxed);
        sleep(Duration::from_millis(30));
    }
    let found: [(&str, &str, &str, f64, &[(&str, f64)]); 8] = [
        ("mobile-app", "build", "Build output. Safe to delete; rebuilt on next build", 4.1, &[("app", 3.6), ("intermediates", 0.5)]),
        ("ml-experiments", ".venv", "Python virtual environment. Safe to delete; recreate it and `pip install -r requirements.txt`", 3.2,
            &[("Lib", 3.1), ("Scripts", 0.1)]),
        ("rust-cli", "target", "Rust build output. Safe to delete (`cargo clean`)", 2.7, &[("debug", 2.1), ("release", 0.6)]),
        ("shop-frontend", "node_modules", "npm packages for this project. Safe to delete; restore with `npm install`", 1.4,
            &[("@next", 0.4), ("typescript", 0.1), ("@swc", 0.3), ("react-dom", 0.01)]),
        ("dashboard", "node_modules", "npm packages for this project. Safe to delete; restore with `npm install`", 0.9, &[("@angular", 0.5), ("rxjs", 0.02)]),
        ("api-server", "node_modules", "npm packages for this project. Safe to delete; restore with `npm install`", 0.6, &[("prisma", 0.2), ("express", 0.01)]),
        ("portfolio", ".next", "Next.js build output and cache. Safe to delete", 0.4, &[("cache", 0.35), ("server", 0.05)]),
        ("desktop-tool", "bin", ".NET build output. Safe to delete (`dotnet clean`)", 0.2, &[("Debug", 0.2)]),
    ];
    p.done.store(0, Ordering::Relaxed);
    p.total.store(found.len(), Ordering::Relaxed);
    p.set_stage("Measuring dependency folders…");
    let mut items = vec![];
    for (proj, folder, what, gb, children) in found {
        sleep(Duration::from_millis(120));
        p.done.fetch_add(1, Ordering::Relaxed);
        let kind = match folder {
            "node_modules" => "node_modules",
            ".venv" => "Python venv",
            "target" => "Rust target",
            ".next" => "Next.js cache",
            "bin" => ".NET build output",
            _ => "Build output",
        };
        let size = b(gb);
        items.push(Item {
            name: format!("{proj}  ›  {kind}"),
            category: Category::Project,
            identity: what.into(),
            related: proj.into(),
            path: Some(root.join(proj).join(folder)),
            size,
            files: size / 40_000,
            measured: true,
            children: kids(children),
            notes: vec!["This folder is inside one of your folders, so its size is also part of that folder's total.".into()],
            ..Default::default()
        });
    }
    items
}
