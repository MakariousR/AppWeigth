//! Developer tools, package managers, SDKs, caches, WSL distros and AI models.

use std::path::PathBuf;

use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

use super::{Builder, env_path};
use crate::model::{Category, Item};

enum Base {
    Home,
    Local,
    Roaming,
    ProgramData,
    ProgramFiles,
}

/// (name, what it is, where, relative path, link hint)
const KNOWN: &[(&str, &str, Base, &str)] = &[
    // JavaScript
    ("npm cache", "Downloaded npm package archives. Safe to clear: `npm cache clean --force`", Base::Local, "npm-cache"),
    ("npm global packages", "Packages you installed with `npm install -g`", Base::Roaming, "npm"),
    ("pnpm store", "Shared package store used by pnpm. Clean with `pnpm store prune`", Base::Local, "pnpm"),
    ("pnpm cache", "pnpm metadata cache", Base::Local, "pnpm-cache"),
    ("Yarn cache", "Yarn package cache. Clean with `yarn cache clean`", Base::Local, "Yarn"),
    ("Bun", "Bun runtime, global packages and install cache", Base::Home, ".bun"),
    ("Deno cache", "Deno downloaded modules cache", Base::Local, "deno"),
    ("nvm for Windows (Node versions)", "Node.js versions installed with nvm-windows", Base::Roaming, "nvm"),
    ("node-gyp headers", "Node.js headers downloaded to build native modules", Base::Local, "node-gyp"),
    ("Playwright browsers", "Browsers downloaded by Playwright for testing", Base::Local, "ms-playwright"),
    ("Electron download cache", "Electron binaries cached by electron-builder / electron-forge", Base::Local, "electron\\Cache"),
    // Python
    ("pip cache", "Downloaded Python packages. Safe to clear: `pip cache purge`", Base::Local, "pip\\cache"),
    ("uv (cache & Python versions)", "uv package cache and managed Python installs. Clean with `uv cache clean`", Base::Local, "uv"),
    ("Poetry", "Poetry virtualenvs and package cache", Base::Local, "pypoetry"),
    ("Python (per-user installs)", "Python versions installed for your user, including their site-packages", Base::Local, "Programs\\Python"),
    ("Python packages (pip --user)", "Packages installed with `pip install --user`", Base::Roaming, "Python"),
    ("pipx", "Python command-line tools installed with pipx", Base::Home, "pipx"),
    ("pipx", "Python command-line tools installed with pipx", Base::Home, ".local\\pipx"),
    ("Anaconda", "Anaconda Python distribution with its environments and packages", Base::Home, "anaconda3"),
    ("Miniconda", "Miniconda Python distribution with its environments and packages", Base::Home, "miniconda3"),
    ("Conda environments & package cache", "Extra conda environments and downloaded packages", Base::Home, ".conda"),
    ("Hugging Face models & datasets", "Machine-learning models and datasets downloaded by Hugging Face libraries", Base::Home, ".cache\\huggingface"),
    ("PyTorch hub cache", "Models downloaded by torch.hub", Base::Home, ".cache\\torch"),
    // Rust / Go / C# / Java
    ("Rust: Cargo (crates & installed tools)", "Crates registry cache, git deps and tools installed with `cargo install`", Base::Home, ".cargo"),
    ("Rust: rustup toolchains", "Rust compilers and standard libraries installed with rustup", Base::Home, ".rustup"),
    ("Go modules", "Downloaded Go modules (`go clean -modcache`)", Base::Home, "go"),
    ("Go build cache", "Go compiler cache (`go clean -cache`)", Base::Local, "go-build"),
    ("NuGet packages", ".NET NuGet packages cache (`dotnet nuget locals all --clear`)", Base::Home, ".nuget\\packages"),
    ("NuGet HTTP cache", "NuGet download cache", Base::Local, "NuGet"),
    (".NET SDKs & runtimes", "All installed .NET SDK and runtime versions", Base::ProgramFiles, "dotnet"),
    ("Gradle", "Gradle wrapper distributions, caches and daemons", Base::Home, ".gradle"),
    ("Maven repository", "Java libraries downloaded by Maven", Base::Home, ".m2"),
    ("Composer (PHP)", "PHP packages cache", Base::Local, "Composer"),
    ("Ruby gems", "Ruby gems installed for your user", Base::Home, ".gem"),
    // Mobile
    ("Android SDK", "Android platforms, build tools, system images and emulators", Base::Local, "Android\\Sdk"),
    ("Android emulators (AVDs)", "Android virtual devices; each one is a full disk image", Base::Home, ".android\\avd"),
    ("Flutter / Dart pub cache", "Dart and Flutter packages", Base::Local, "Pub\\Cache"),
    // Editors
    ("VS Code extensions", "Extensions installed in Visual Studio Code", Base::Home, ".vscode\\extensions"),
    ("Cursor extensions", "Extensions installed in Cursor", Base::Home, ".cursor\\extensions"),
    ("JetBrains caches", "JetBrains IDE caches, indexes and logs", Base::Local, "JetBrains"),
    // Containers / VMs
    ("Docker Desktop data", "Docker images, containers and volumes (WSL disk image). Clean with `docker system prune`", Base::Local, "Docker"),
    // Package managers
    ("Scoop", "Apps installed with Scoop, plus its download cache", Base::Home, "scoop"),
    ("Chocolatey", "Packages installed with Chocolatey", Base::ProgramData, "chocolatey"),
    ("winget portable packages", "Portable apps installed with winget", Base::Local, "Microsoft\\WinGet\\Packages"),
    ("Installer package cache", "Installers kept by Visual Studio, .NET and others for repair/uninstall. Don't delete manually", Base::ProgramData, "Package Cache"),
    // AI
    ("Ollama models", "Local AI models downloaded with Ollama (`ollama rm <model>`)", Base::Home, ".ollama"),
    ("LM Studio", "LM Studio models and data", Base::Home, ".lmstudio"),
    ("Tool caches (~/.cache)", "Generic cache folder used by many command-line tools", Base::Home, ".cache"),
];

pub fn collect(b: &mut Builder) {
    collect_wsl(b);

    let home = env_path("USERPROFILE");
    let local = env_path("LOCALAPPDATA");
    let roaming = env_path("APPDATA");
    let pd = env_path("ProgramData");
    let pf = env_path("ProgramW6432").or_else(|| env_path("ProgramFiles"));

    for (name, what, base, rel) in KNOWN {
        let root = match base {
            Base::Home => &home,
            Base::Local => &local,
            Base::Roaming => &roaming,
            Base::ProgramData => &pd,
            Base::ProgramFiles => &pf,
        };
        let Some(root) = root else { continue };
        let p = root.join(rel);
        if !p.is_dir() || b.is_claimed(&p) {
            continue;
        }
        b.add(Item {
            name: (*name).to_string(),
            category: Category::DevTool,
            identity: (*what).to_string(),
            path: Some(p),
            ..Default::default()
        });
    }
}

/// WSL distributions (Ubuntu, docker-desktop…) are big virtual disks.
fn collect_wsl(b: &mut Builder) {
    let Ok(lxss) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Lxss")
    else {
        return;
    };
    for sub in lxss.enum_keys().flatten() {
        let Ok(k) = lxss.open_subkey(&sub) else { continue };
        let name: String = k.get_value("DistributionName").unwrap_or_default();
        let base: String = k.get_value("BasePath").unwrap_or_default();
        if name.is_empty() || base.is_empty() {
            continue;
        }
        let base = base.trim_start_matches(r"\\?\");
        let p = PathBuf::from(base);
        if !p.is_dir() {
            continue;
        }
        b.add(Item {
            name: format!("WSL: {name}"),
            category: Category::DevTool,
            identity: "Linux distribution running in WSL. Its virtual disk (ext4.vhdx) grows but never shrinks on its own".into(),
            path: Some(p),
            notes: vec![format!(
                "To remove it completely: `wsl --unregister {name}` (deletes everything inside)."
            )],
            ..Default::default()
        });
    }
}
