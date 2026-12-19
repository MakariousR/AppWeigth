# AppWeight

A Windows desktop app (Rust + egui) that shows what is really using your disk: installed programs, Store apps, developer tools and package caches, app data, Windows files, and your own folders. Each item is identified and explained.

## Build & run

```
cargo build --release
target\release\appweight.exe
```

Run as administrator for more complete numbers (other users' folders, protected system folders).

Demo mode with made-up data (for screenshots and screen recordings; nothing from your disk is shown):

```
appweight.exe --demo
```

Text report without the window:

```
appweight.exe --report report.txt [N] [project-folder]
```

## What it scans

| Category | Source |
|---|---|
| Programs | Registry uninstall entries (all users, 32-bit, current user) + unlisted folders in Program Files, `%LOCALAPPDATA%\Programs` and the drive root (identified from the main .exe's version info) |
| Store apps | `Get-AppxPackage`, plus each app's data in `%LOCALAPPDATA%\Packages` |
| Dev tools & packages | npm/pnpm/yarn/bun, pip/uv/conda/poetry, Cargo/rustup, Go, NuGet/.NET, Gradle/Maven, Android SDK/AVDs, Docker, WSL distros, VS Code extensions, Scoop/Chocolatey/winget, Ollama, Hugging Face… (`src/scan/devtools.rs`) |
| App data | Top-level folders of AppData Local/Roaming/LocalLow and ProgramData, linked to their app when the match is clear |
| Windows & temp | Windows, WinSxS, update cache, installer cache, temp, Recycle Bin, pagefile/hiberfil, and unaccounted space |
| Your files | Known user folders, OneDrive, other accounts, the rest of other drives |
| Project dependencies | On demand: node_modules, Python venvs, Rust `target`, Gradle/Flutter/.NET build output, etc. inside the folders you choose |

## How sizes are counted

- Every folder belongs to one item. An item's size leaves out any sub-folder that is listed as its own item, so nothing is counted twice. Project dependencies are the one exception: they are also part of the folder that contains them.
- Symlinks and junctions are not followed. OneDrive online-only files count as 0 bytes.
- WinSxS is overstated because of hard links.
- When a program's folder is unknown, its size is the one the installer reported, shown with `≈`.

## License

MIT. See [LICENSE](LICENSE).
