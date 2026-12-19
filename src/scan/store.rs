//! Microsoft Store / MSIX apps (Get-AppxPackage) and their data in LocalAppData\Packages.

use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::{Builder, env_path};
use crate::model::{Category, Item};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const PS: &str = r#"$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
Get-AppxPackage | Where-Object { -not $_.IsResourcePackage } | ForEach-Object {
  [pscustomobject]@{ Name=$_.Name; Family=$_.PackageFamilyName; Location=$_.InstallLocation;
    Version="$($_.Version)"; Framework=[bool]$_.IsFramework; Sig="$($_.SignatureKind)" }
} | ConvertTo-Json -Compress"#;

fn tag(xml: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find('<')? + start;
    let v = xml[start..end].trim().to_string();
    (!v.is_empty() && !v.starts_with("ms-resource:")).then_some(v)
}

/// Microsoft.WindowsCalculator → "Windows Calculator"
fn pretty(name: &str) -> String {
    let last = name.rsplit('.').next().unwrap_or(name);
    let mut out = String::new();
    let mut prev_lower = false;
    for c in last.chars() {
        if c.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_lowercase();
        out.push(c);
    }
    out
}

fn manifest_names(loc: &Path) -> (Option<String>, Option<String>) {
    match std::fs::read_to_string(loc.join("AppxManifest.xml")) {
        Ok(xml) => (tag(&xml, "DisplayName"), tag(&xml, "PublisherDisplayName")),
        Err(_) => (None, None),
    }
}

pub fn collect(b: &mut Builder) {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", PS])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(out) = out else { return };
    let text = String::from_utf8_lossy(&out.stdout);
    let text = text.trim().trim_start_matches('\u{feff}');
    let Ok(json) = serde_json::from_str::<Value>(text) else { return };
    let list = match json {
        Value::Array(a) => a,
        v @ Value::Object(_) => vec![v],
        _ => return,
    };

    let packages = env_path("LOCALAPPDATA").map(|l| l.join("Packages"));
    let mut families = HashSet::new();

    for p in list {
        let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let name = s("Name");
        if name.is_empty() {
            continue;
        }
        let family = s("Family");
        let loc = s("Location");
        let framework = p.get("Framework").and_then(Value::as_bool).unwrap_or(false);
        let sig = s("Sig");

        let location = (!loc.is_empty()).then(|| PathBuf::from(&loc));
        let (display, publisher) = location.as_deref().map(manifest_names).unwrap_or((None, None));
        let display = display.unwrap_or_else(|| pretty(&name));

        let identity = if framework {
            "Shared runtime used by other Store apps (removed automatically when no app needs it)".to_string()
        } else {
            match sig.as_str() {
                "System" => "Built-in Windows app".to_string(),
                "Store" => "Microsoft Store app".to_string(),
                "Developer" => "App package installed manually (sideloaded / developer)".to_string(),
                _ => "App package (MSIX)".to_string(),
            }
        };

        // Only the first package of a family owns the data folder.
        let data_path = if families.insert(family.clone()) && !framework {
            packages.as_ref().map(|p| p.join(&family)).filter(|p| p.is_dir())
        } else {
            None
        };

        let mut notes = vec![format!("Package: {name}")];
        if !framework {
            notes.push("Uninstall from Settings › Apps › Installed apps.".into());
        }

        b.add(Item {
            name: display,
            category: Category::StoreApp,
            identity,
            publisher: publisher.unwrap_or_default(),
            version: s("Version"),
            path: location.filter(|p| p.is_dir()),
            data_path,
            link_hint: String::new(),
            notes,
            ..Default::default()
        });
    }
}
