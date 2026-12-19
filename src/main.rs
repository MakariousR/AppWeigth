#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod demo;
mod knowledge;
mod model;
mod scan;
mod size;
mod winapi;

use eframe::egui;

/// `appweight --report <file> [N] [project-folder]` writes the N biggest items to a text file instead of opening the window.
fn report(n: usize, out: &std::path::Path) {
    use std::fmt::Write as _;
    let mut s = String::new();
    let progress = scan::Progress::default();
    let r = scan::run(&progress);
    let _ = writeln!(s, "Scanned {} items in {:.1}s\n", r.items.len(), r.elapsed.as_secs_f32());
    for d in &r.drives {
        let _ = writeln!(s, "{}  {} free of {}", d.root, app::fmt_size(d.free), app::fmt_size(d.total));
    }
    s.push('\n');
    for c in model::Category::ALL {
        let t: u64 = r.items.iter().filter(|i| i.category == c).map(model::Item::total).sum();
        let _ = writeln!(s, "{:<24}{:>10}", c.label(), app::fmt_size(t));
    }
    s.push('\n');
    let mut items: Vec<&model::Item> = r.items.iter().collect();
    items.sort_by_key(|i| std::cmp::Reverse(i.total()));
    for it in items.into_iter().take(n) {
        let owner = it.linked_to.map(|l| format!(" -> {}", r.items[l].name)).unwrap_or_default();
        let _ = writeln!(s, 
            "{:>10}  {:<22} {:<45} {}{}",
            app::fmt_size(it.total()),
            it.category.label(),
            it.name.chars().take(45).collect::<String>(),
            it.identity.chars().take(70).collect::<String>(),
            owner
        );
    }
    if let Some(dir) = std::env::args().nth(4) {
        let _ = writeln!(s, "\nProject dependencies in {dir}:");
        for it in scan::projects::scan(vec![dir.into()], &scan::Progress::default()).iter().take(n) {
            let _ = writeln!(s, "{:>10}  {:<50} {}", app::fmt_size(it.total()), it.name, it.location_text());
        }
    }
    let _ = std::fs::write(out, s);
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--report") {
        let out = std::path::PathBuf::from(args.get(2).cloned().unwrap_or_else(|| "appweight-report.txt".into()));
        report(args.get(3).and_then(|s| s.parse().ok()).unwrap_or(60), &out);
        return Ok(());
    }
    // `appweight --demo`: made-up data for screen recordings; nothing real is shown.
    if args.iter().any(|a| a == "--demo") {
        demo::enable();
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AppWeight: what's using my disk")
            .with_inner_size([1450.0, 860.0])
            .with_min_inner_size([900.0, 500.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default(),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "AppWeight",
        options,
        Box::new(|cc| Ok(Box::new(app::AppWeight::new(cc)))),
    )
}
