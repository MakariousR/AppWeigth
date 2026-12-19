use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontFamily, FontId, Frame, Galley, Layout, Margin,
    Painter, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use crate::model::{Category, Drive, Item, ScanResult};
use crate::scan::{self, Progress};

// ───────────────────────────── theme ─────────────────────────────

const BG: Color32 = Color32::from_rgb(14, 16, 21);
const SIDEBAR: Color32 = Color32::from_rgb(19, 21, 28);
const CARD: Color32 = Color32::from_rgb(24, 27, 35);
const CARD_HOVER: Color32 = Color32::from_rgb(31, 35, 45);
const ROW_SEL: Color32 = Color32::from_rgb(33, 38, 56);
const NAV_SEL: Color32 = Color32::from_rgb(34, 38, 51);
const NAV_HOVER: Color32 = Color32::from_rgb(27, 30, 39);
const INPUT_BG: Color32 = Color32::from_rgb(12, 14, 19);
const TRACK: Color32 = Color32::from_rgb(40, 44, 56);
const BORDER: Color32 = Color32::from_rgb(37, 41, 52);
const TEXT: Color32 = Color32::from_rgb(232, 234, 240);
const TEXT_DIM: Color32 = Color32::from_rgb(152, 158, 174);
const TEXT_FAINT: Color32 = Color32::from_rgb(106, 112, 128);
const ACCENT: Color32 = Color32::from_rgb(124, 140, 255);
const WARN: Color32 = Color32::from_rgb(240, 170, 70);
const DANGER: Color32 = Color32::from_rgb(240, 100, 100);

// Segoe Fluent Icons / Segoe MDL2 Assets code points.
const I_HOME: &str = "\u{E80F}";
const I_LIST: &str = "\u{E8FD}";
const I_SEARCH: &str = "\u{E721}";
const I_REFRESH: &str = "\u{E72C}";
const I_CLOSE: &str = "\u{E711}";
const I_FOLDER: &str = "\u{E8B7}";
const I_OPEN: &str = "\u{E838}";
const I_COPY: &str = "\u{E8C8}";
const I_SETTINGS: &str = "\u{E713}";
const I_DRIVE: &str = "\u{EDA2}";
const I_WARN: &str = "\u{E7BA}";
const I_FILE: &str = "\u{E8A5}";
const I_INFO: &str = "\u{E946}";
const I_CHECK: &str = "\u{E73E}";
const I_CHEVRON: &str = "\u{E76C}";

const ROW_H: f32 = 58.0;

fn cat_color(c: Category) -> Color32 {
    match c {
        Category::Program => Color32::from_rgb(96, 165, 250),
        Category::StoreApp => Color32::from_rgb(192, 132, 252),
        Category::DevTool => Color32::from_rgb(251, 146, 60),
        Category::AppData => Color32::from_rgb(45, 212, 191),
        Category::System => Color32::from_rgb(148, 163, 184),
        Category::UserFiles => Color32::from_rgb(132, 204, 22),
        Category::Project => Color32::from_rgb(250, 204, 21),
    }
}

fn cat_icon(c: Category) -> &'static str {
    match c {
        Category::Program => "\u{E71D}",
        Category::StoreApp => "\u{E719}",
        Category::DevTool => "\u{E943}",
        Category::AppData => "\u{E8B7}",
        Category::System => "\u{E770}",
        Category::UserFiles => "\u{E77B}",
        Category::Project => "\u{E7B8}",
    }
}

fn cat_desc(c: Category) -> &'static str {
    match c {
        Category::Program => "Installed programs and other program folders",
        Category::StoreApp => "Microsoft Store apps and built-in Windows apps, with their data",
        Category::DevTool => "SDKs, package managers, global packages, caches and WSL",
        Category::AppData => "Settings, caches and data that apps keep in AppData and ProgramData",
        Category::System => "Windows itself, virtual memory, temp files and hidden space",
        Category::UserFiles => "Your own folders, other accounts and other drives",
        Category::Project => "node_modules, virtual environments and build output inside your projects",
    }
}

fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let load = |p: &str| std::fs::read(p).ok();
    let mut prop = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(b) = load(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), Arc::new(egui::FontData::from_owned(b)));
        prop.insert(0, "segoe".into());
    }
    let mut semi = prop.clone();
    if let Some(b) = load(r"C:\Windows\Fonts\seguisb.ttf") {
        fonts.font_data.insert("segoe-sb".into(), Arc::new(egui::FontData::from_owned(b)));
        semi.insert(0, "segoe-sb".into());
    }
    if let Some(b) = load(r"C:\Windows\Fonts\SegoeIcons.ttf").or_else(|| load(r"C:\Windows\Fonts\segmdl2.ttf")) {
        fonts.font_data.insert("icons".into(), Arc::new(egui::FontData::from_owned(b)));
        prop.push("icons".into());
        semi.push("icons".into());
    }
    fonts.families.insert(FontFamily::Proportional, prop);
    fonts.families.insert(FontFamily::Name("semibold".into()), semi);
    ctx.set_fonts(fonts);
}

fn setup_style(ctx: &egui::Context) {
    use egui::{CornerRadius, TextStyle};
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, semibold(22.0)),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Small, FontId::proportional(12.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.interact_size.y = 30.0;

        let v = &mut style.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = INPUT_BG;
        v.text_edit_bg_color = Some(INPUT_BG);
        v.faint_bg_color = CARD;
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(10);
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = ACCENT.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, ACCENT);

        let w = &mut v.widgets;
        w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        for (wv, fill) in [
            (&mut w.inactive, Color32::from_rgb(32, 36, 46)),
            (&mut w.hovered, Color32::from_rgb(42, 47, 60)),
            (&mut w.active, Color32::from_rgb(52, 58, 74)),
            (&mut w.open, Color32::from_rgb(42, 47, 60)),
        ] {
            wv.corner_radius = CornerRadius::same(8);
            wv.bg_fill = fill;
            wv.weak_bg_fill = fill;
            wv.bg_stroke = Stroke::NONE;
            wv.fg_stroke = Stroke::new(1.0, TEXT);
            wv.expansion = 0.0;
        }
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    });
}

// ───────────────────────────── helpers ─────────────────────────────

pub fn fmt_size(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} B")
    } else if v >= 100.0 {
        format!("{v:.0} {}", U[i])
    } else {
        format!("{v:.1} {}", U[i])
    }
}

fn open_in_explorer(p: &Path) {
    if crate::demo::active() {
        return;
    }
    let mut cmd = Command::new("explorer.exe");
    if p.is_file() {
        cmd.raw_arg(format!("/select,\"{}\"", p.display()));
    } else {
        cmd.arg(p);
    }
    let _ = cmd.spawn();
}

fn open_uri(uri: &str) {
    if crate::demo::active() {
        return;
    }
    let _ = Command::new("explorer.exe").arg(uri).spawn();
}

/// Single-line text that ends in "…" when it doesn't fit.
fn trunc(ui: &Ui, text: impl Into<String>, font: FontId, color: Color32, max_w: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = TextWrapping::truncate_at_width(max_w.max(12.0));
    ui.painter().layout_job(job)
}

/// Small rounded label; returns its width.
fn pill(p: &Painter, pos: Pos2, text: &str, color: Color32) -> f32 {
    let g = p.layout_no_wrap(text.to_string(), FontId::proportional(11.5), color);
    let r = Rect::from_min_size(pos, g.size() + vec2(14.0, 4.0));
    p.rect_filled(r, r.height() / 2.0, color.gamma_multiply(0.16));
    p.galley(r.min + vec2(7.0, 2.0), g, color);
    r.width()
}

fn bar(ui: &mut Ui, frac: f32, color: Color32, h: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    ui.painter().rect_filled(rect, h / 2.0, TRACK);
    if frac > 0.0 {
        let mut f = rect;
        f.set_width((rect.width() * frac.clamp(0.0, 1.0)).max(h));
        ui.painter().rect_filled(f, h / 2.0, color);
    }
}

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(12)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn section_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).size(11.0).color(TEXT_FAINT).strong());
}

fn header(ui: &mut Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).font(semibold(26.0)).color(TEXT));
    ui.label(RichText::new(sub).size(14.0).color(TEXT_DIM));
    ui.add_space(14.0);
}

fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong()).fill(ACCENT),
    )
}

fn icon_button(ui: &mut Ui, icon: &str, text: &str) -> Response {
    ui.add(egui::Button::new(RichText::new(format!("{icon}   {text}")).color(TEXT)))
}

fn search_box(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    Frame::new()
        .fill(INPUT_BG)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(I_SEARCH).color(TEXT_FAINT).size(13.0));
                ui.add(
                    egui::TextEdit::singleline(text)
                        .frame(egui::Frame::NONE)
                        .hint_text(RichText::new(hint).color(TEXT_FAINT))
                        .desired_width(width),
                )
            })
            .inner
        })
        .inner
}

/// Toggle chip.
fn chip(ui: &mut Ui, on: &mut bool, label: &str) {
    let text = if *on { format!("{I_CHECK}  {label}") } else { label.to_string() };
    let color = if *on { TEXT } else { TEXT_DIM };
    let g = ui.painter().layout_no_wrap(text, FontId::proportional(13.0), color);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(26.0, 14.0), Sense::click());
    let p = ui.painter();
    let (fill, stroke) = if *on {
        (ACCENT.gamma_multiply(0.20), ACCENT.gamma_multiply(0.55))
    } else if resp.hovered() {
        (CARD_HOVER, BORDER)
    } else {
        (CARD, BORDER)
    };
    p.rect_filled(rect, rect.height() / 2.0, fill);
    p.rect_stroke(rect, rect.height() / 2.0, Stroke::new(1.0, stroke), StrokeKind::Inside);
    p.galley(rect.center() - g.size() / 2.0, g, color);
    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        *on = !*on;
    }
}

fn segmented<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) {
    let font = FontId::proportional(13.0);
    let galleys: Vec<_> = options
        .iter()
        .map(|(_, l)| ui.painter().layout_no_wrap(l.to_string(), font.clone(), TEXT))
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 28.0).collect();
    let h = 30.0;
    let (rect, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 6.0, h), Sense::hover());
    ui.painter().rect_filled(rect, 9.0, CARD);
    ui.painter().rect_stroke(rect, 9.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
    let mut x = rect.left() + 3.0;
    for (i, (opt, _)) in options.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(widths[i], h - 6.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", i)), Sense::click());
        let sel = *value == *opt;
        if sel {
            ui.painter().rect_filled(r, 7.0, Color32::from_rgb(48, 54, 72));
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 7.0, CARD_HOVER);
        }
        let g = galleys[i].clone();
        let color = if sel { TEXT } else { TEXT_DIM };
        ui.painter().galley(r.center() - g.size() / 2.0, g, color);
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            *value = *opt;
        }
        x += widths[i];
    }
}

fn nav_item(ui: &mut Ui, icon: &str, label: &str, right: Option<String>, color: Color32, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 8.0, NAV_SEL);
        p.rect_filled(Rect::from_min_size(rect.left_top() + vec2(0.0, 9.0), vec2(3.0, 18.0)), 2.0, color);
    } else if resp.hovered() {
        p.rect_filled(rect, 8.0, NAV_HOVER);
    }
    p.text(rect.left_center() + vec2(16.0, 1.0), Align2::LEFT_CENTER, icon, FontId::proportional(15.0), color);
    let right_g = right.map(|r| p.layout_no_wrap(r, FontId::proportional(12.5), TEXT_FAINT));
    let right_w = right_g.as_ref().map_or(0.0, |g| g.size().x + 14.0);
    let label_w = rect.width() - 52.0 - right_w;
    let g = trunc(ui, label, FontId::proportional(14.0), if selected { TEXT } else { TEXT_DIM }, label_w);
    p.galley(pos2(rect.left() + 42.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    if let Some(rg) = right_g {
        p.galley(pos2(rect.right() - 10.0 - rg.size().x, rect.center().y - rg.size().y / 2.0), rg, TEXT_FAINT);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// A clickable list row: icon badge, name + description, size + bar.
fn item_row(ui: &mut Ui, it: &Item, size: u64, max: u64, selected: bool, linked: usize) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let color = cat_color(it.category);
    let p = ui.painter();
    let fill = if selected {
        ROW_SEL
    } else if resp.hovered() {
        CARD_HOVER
    } else {
        CARD
    };
    p.rect_filled(rect, 10.0, fill);
    if selected {
        p.rect_stroke(rect, 10.0, Stroke::new(1.0, ACCENT.gamma_multiply(0.6)), StrokeKind::Inside);
    }

    let badge = Rect::from_center_size(pos2(rect.left() + 30.0, rect.center().y), vec2(36.0, 36.0));
    p.rect_filled(badge, 9.0, color.gamma_multiply(0.16));
    p.text(badge.center() + vec2(0.0, 1.0), Align2::CENTER_CENTER, cat_icon(it.category), FontId::proportional(16.0), color);

    let right_w = 190.0;
    let text_x = rect.left() + 60.0;
    let text_w = (rect.right() - right_w - text_x - 12.0).max(40.0);
    let pill_txt = (linked > 0).then(|| format!("+{linked} data"));
    let name_g = trunc(ui, it.name.clone(), semibold(14.5), TEXT, text_w - if pill_txt.is_some() { 72.0 } else { 0.0 });
    let name_w = name_g.size().x;
    p.galley(pos2(text_x, rect.top() + 9.0), name_g, TEXT);
    if let Some(t) = pill_txt {
        pill(p, pos2(text_x + name_w + 8.0, rect.top() + 11.0), &t, ACCENT);
    }
    let mut sub = it.identity.clone();
    if !it.publisher.is_empty() && !sub.contains(&it.publisher) {
        sub = format!("{sub}  ·  {}", it.publisher);
    }
    let sub_g = trunc(ui, sub, FontId::proportional(12.5), TEXT_DIM, text_w);
    p.galley(pos2(text_x, rect.top() + 32.0), sub_g, TEXT_DIM);

    let size_txt = if it.uses_reported() { format!("≈ {}", fmt_size(size)) } else { fmt_size(size) };
    p.text(pos2(rect.right() - 18.0, rect.top() + 20.0), Align2::RIGHT_CENTER, size_txt, semibold(15.0), TEXT);
    let track = Rect::from_min_size(pos2(rect.right() - 168.0, rect.top() + 36.0), vec2(150.0, 5.0));
    p.rect_filled(track, 3.0, TRACK);
    let frac = (size as f64 / max.max(1) as f64).clamp(0.0, 1.0) as f32;
    let mut f = track;
    f.set_width((150.0 * frac).max(5.0));
    p.rect_filled(f, 3.0, color);

    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Row inside a details card: label on the left, value on the right, chevron.
fn link_row(ui: &mut Ui, label: &str, value: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 7.0, CARD_HOVER);
    }
    let g = trunc(ui, label, FontId::proportional(13.5), ACCENT, rect.width() - 110.0);
    p.galley(pos2(rect.left() + 8.0, rect.center().y - g.size().y / 2.0), g, ACCENT);
    p.text(rect.right_center() - vec2(26.0, 0.0), Align2::RIGHT_CENTER, value, FontId::proportional(13.0), TEXT_DIM);
    p.text(rect.right_center() - vec2(8.0, -1.0), Align2::RIGHT_CENTER, I_CHEVRON, FontId::proportional(10.0), TEXT_FAINT);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn stat(ui: &mut Ui, label: &str, value: u64) {
    ui.label(RichText::new(label).size(12.0).color(TEXT_FAINT));
    ui.label(RichText::new(fmt_size(value)).font(semibold(16.0)).color(TEXT));
}

fn drive_mini(ui: &mut Ui, d: &Drive) {
    let used = d.total.saturating_sub(d.free);
    let frac = used as f32 / d.total.max(1) as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    let p = ui.painter();
    p.text(rect.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, format!("{I_DRIVE}   {}", d.root.trim_end_matches('\\')), FontId::proportional(13.5), TEXT_DIM);
    p.text(rect.right_center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, format!("{} free", fmt_size(d.free)), FontId::proportional(12.0), TEXT_FAINT);
    let (r2, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    let track = Rect::from_min_max(pos2(r2.left() + 8.0, r2.top()), pos2(r2.right() - 4.0, r2.bottom()));
    ui.painter().rect_filled(track, 3.0, TRACK);
    let mut f = track;
    f.set_width((track.width() * frac).max(5.0));
    ui.painter().rect_filled(f, 3.0, if frac > 0.9 { DANGER } else { ACCENT });
}

fn drive_card(ui: &mut Ui, d: &Drive) {
    let used = d.total.saturating_sub(d.free);
    let frac = used as f32 / d.total.max(1) as f32;
    let color = if frac > 0.9 { DANGER } else { ACCENT };
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
            ui.painter().rect_filled(r, 9.0, color.gamma_multiply(0.16));
            ui.painter().text(r.center() + vec2(0.0, 1.0), Align2::CENTER_CENTER, I_DRIVE, FontId::proportional(16.0), color);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(format!("Local disk {}", d.root.trim_end_matches('\\'))).font(semibold(15.0)).color(TEXT));
                ui.label(RichText::new(format!("{:.0}% full", frac * 100.0)).size(12.5).color(if frac > 0.9 { DANGER } else { TEXT_FAINT }));
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(fmt_size(used)).font(semibold(26.0)).color(TEXT));
            ui.label(RichText::new(format!("used of {}", fmt_size(d.total))).color(TEXT_DIM));
        });
        bar(ui, frac, color, 8.0);
        ui.label(RichText::new(format!("{} free", fmt_size(d.free))).size(12.5).color(TEXT_FAINT));
    });
}

/// The app icon as a texture for the sidebar logo.
fn load_logo(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-128.png")).ok()?;
    let img = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    Some(ctx.load_texture("logo", img, egui::TextureOptions::LINEAR))
}

// ───────────────────────────── app state ─────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum View {
    Overview,
    All,
    Cat(Category),
}

#[derive(Clone, Copy, PartialEq)]
enum SortCol {
    Size,
    Name,
}

type Job<T> = (mpsc::Receiver<T>, Arc<Progress>);

pub struct AppWeight {
    result: Option<ScanResult>,
    scan: Option<Job<ScanResult>>,
    proj: Option<Job<Vec<Item>>>,
    project_root: String,
    search: String,
    view: View,
    merge: bool,
    hide_small: bool,
    sort: SortCol,
    selected: Option<usize>,
    logo: Option<egui::TextureHandle>,
}

impl AppWeight {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
        let mut s = Self {
            result: None,
            scan: None,
            proj: None,
            project_root: String::new(),
            search: String::new(),
            view: View::Overview,
            merge: true,
            hide_small: true,
            sort: SortCol::Size,
            selected: None,
            logo: load_logo(&cc.egui_ctx),
        };
        s.start_scan();
        s
    }

    fn start_scan(&mut self) {
        let p = Arc::new(Progress::default());
        let (tx, rx) = mpsc::channel();
        let pp = p.clone();
        std::thread::spawn(move || {
            let r = if crate::demo::active() { crate::demo::run_scan(&pp) } else { scan::run(&pp) };
            let _ = tx.send(r);
        });
        self.scan = Some((rx, p));
    }

    fn start_projects(&mut self) {
        let roots: Vec<PathBuf> = self
            .project_root
            .split(';')
            .map(|s| PathBuf::from(s.trim().trim_matches('"')))
            .filter(|p| p.is_dir() || (crate::demo::active() && !p.as_os_str().is_empty()))
            .collect();
        if roots.is_empty() {
            return;
        }
        let p = Arc::new(Progress::default());
        let (tx, rx) = mpsc::channel();
        let pp = p.clone();
        std::thread::spawn(move || {
            let items = if crate::demo::active() {
                crate::demo::run_projects(&roots[0], &pp)
            } else {
                scan::projects::scan(roots, &pp)
            };
            let _ = tx.send(items);
        });
        self.proj = Some((rx, p));
    }

    fn poll(&mut self) {
        if let Some((rx, _)) = &self.scan {
            if let Ok(mut r) = rx.try_recv() {
                if let Some(old) = self.result.take() {
                    r.items.extend(old.items.into_iter().filter(|i| i.category == Category::Project));
                }
                self.result = Some(r);
                self.scan = None;
                self.selected = None;
            }
        }
        if let Some((rx, _)) = &self.proj {
            if let Ok(items) = rx.try_recv() {
                if let Some(r) = &mut self.result {
                    r.items.retain(|i| i.category != Category::Project);
                    r.items.extend(items);
                }
                self.proj = None;
                self.selected = None;
                self.view = View::Cat(Category::Project);
            }
        }
    }

    fn cat_total(r: &ScanResult, c: Category) -> u64 {
        r.items.iter().filter(|i| i.category == c).map(Item::total).sum()
    }

    fn linked_counts(r: &ScanResult) -> Vec<usize> {
        let mut v = vec![0; r.items.len()];
        for it in &r.items {
            if let Some(l) = it.linked_to {
                v[l] += 1;
            }
        }
        v
    }

    /// (item index, displayed size) for a view, after filters and sorting.
    fn rows(&self, r: &ScanResult, view: View, use_filters: bool) -> Vec<(usize, u64)> {
        let mut extra = vec![0u64; r.items.len()];
        if self.merge {
            for it in &r.items {
                if let Some(l) = it.linked_to {
                    extra[l] += it.total();
                }
            }
        }
        let q = if use_filters { self.search.to_lowercase() } else { String::new() };
        let mut rows: Vec<(usize, u64)> = r
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| match view {
                View::Cat(c) => it.category == c,
                _ => true,
            })
            .filter(|(_, it)| !(self.merge && it.linked_to.is_some()))
            .map(|(i, it)| (i, it.total() + extra[i]))
            .filter(|(_, s)| !(use_filters && self.hide_small) || *s >= 10 << 20)
            .filter(|(i, _)| {
                if q.is_empty() {
                    return true;
                }
                let it = &r.items[*i];
                [&it.name, &it.publisher, &it.identity, &it.related]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&q))
                    || it.location_text().to_lowercase().contains(&q)
            })
            .collect();
        match (self.sort, use_filters) {
            (SortCol::Name, true) => rows.sort_by_key(|(i, _)| r.items[*i].name.to_lowercase()),
            _ => rows.sort_by(|a, b| b.1.cmp(&a.1)),
        }
        rows
    }

    // ───────────── sidebar ─────────────

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
            match &self.logo {
                Some(tex) => {
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    ui.painter().image(tex.id(), r, uv, Color32::WHITE);
                }
                None => {
                    ui.painter().rect_filled(r, 10.0, ACCENT);
                }
            }
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("AppWeight").font(semibold(17.0)).color(TEXT));
                ui.label(RichText::new("Disk space explorer").size(12.0).color(TEXT_FAINT));
            });
        });
        ui.add_space(22.0);
        ui.spacing_mut().item_spacing.y = 2.0;

        if nav_item(ui, I_HOME, "Overview", None, ACCENT, self.view == View::Overview).clicked() {
            self.view = View::Overview;
        }
        let all = self
            .result
            .as_ref()
            .map(|r| r.items.iter().filter(|i| i.category != Category::Project).map(Item::total).sum::<u64>());
        if nav_item(ui, I_LIST, "All items", all.map(fmt_size), ACCENT, self.view == View::All).clicked() {
            self.view = View::All;
        }

        ui.add_space(16.0);
        section_label(ui, "  Categories");
        ui.add_space(4.0);
        for c in Category::ALL {
            let t = self.result.as_ref().map(|r| Self::cat_total(r, c)).filter(|&t| t > 0).map(fmt_size);
            if nav_item(ui, cat_icon(c), c.label(), t, cat_color(c), self.view == View::Cat(c)).clicked() {
                self.view = View::Cat(c);
            }
        }

        if let Some(r) = &self.result {
            ui.add_space(18.0);
            section_label(ui, "  Drives");
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            for d in &r.drives {
                drive_mini(ui, d);
                ui.add_space(8.0);
            }
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let scanning = self.scan.is_some();
            let label = if scanning { "Scanning…" } else { "Rescan" };
            let btn = egui::Button::new(RichText::new(format!("{I_REFRESH}   {label}")).color(TEXT))
                .min_size(vec2(ui.available_width(), 34.0));
            if ui.add_enabled(!scanning, btn).clicked() {
                self.start_scan();
            }
            match (&self.scan, &self.result) {
                (Some((_, p)), _) => {
                    ui.label(RichText::new(p.text()).size(12.0).color(TEXT_FAINT));
                }
                (None, Some(r)) => {
                    ui.label(
                        RichText::new(format!("{} items · scanned in {:.1}s", r.items.len(), r.elapsed.as_secs_f32()))
                            .size(12.0)
                            .color(TEXT_FAINT),
                    );
                }
                _ => {}
            }
        });
    }

    // ───────────── main area ─────────────

    fn scanning_card(&self, ui: &mut Ui) {
        if let Some((_, p)) = &self.scan {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Scanning your disk…").font(semibold(15.0)).color(TEXT));
                });
                ui.label(RichText::new(p.text()).color(TEXT_DIM));
                let total = p.total.load(Ordering::Relaxed);
                let done = p.done.load(Ordering::Relaxed);
                bar(ui, if total > 0 { done as f32 / total as f32 } else { 0.03 }, ACCENT, 6.0);
            });
            ui.add_space(14.0);
        }
    }

    fn project_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.label(
                RichText::new(format!("{}   Find project dependencies", cat_icon(Category::Project)))
                    .font(semibold(16.0))
                    .color(TEXT),
            );
            ui.label(
                RichText::new("Search your code folders for node_modules, Python venvs, Rust target and build output. They're usually safe to delete and can be restored with one command.")
                    .color(TEXT_DIM),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 150.0).clamp(160.0, 520.0);
                let resp = search_box(ui, &mut self.project_root, r"Folders to search, e.g. D:\Projects;C:\Users\me\source", w);
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let can = self.proj.is_none() && !self.project_root.trim().is_empty() && self.result.is_some();
                if primary_button(ui, "Search", can).clicked() || (enter && can) {
                    self.start_projects();
                }
            });
            if let Some((_, p)) = &self.proj {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(p.text()).color(TEXT_DIM));
                });
            }
        });
    }

    fn overview(&mut self, ui: &mut Ui) {
        let mut nav = None;
        let mut select = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            header(ui, "Overview", "What's using the space on this PC");
            self.scanning_card(ui);

            if let Some(r) = &self.result {
                // Drive cards
                // Up to 3 drive cards per row, in equal columns.
                ui.spacing_mut().item_spacing.x = 14.0;
                for chunk in r.drives.chunks(3) {
                    ui.columns(chunk.len().max(2).min(3), |cols| {
                        for (k, d) in chunk.iter().enumerate() {
                            drive_card(&mut cols[k], d);
                        }
                    });
                }
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_space(14.0);

                // Where your space goes
                card(ui, |ui| {
                    ui.label(RichText::new("Where your space goes").font(semibold(16.0)).color(TEXT));
                    ui.add_space(6.0);
                    let segs: Vec<(Category, u64)> = Category::ALL
                        .iter()
                        .filter(|c| **c != Category::Project)
                        .map(|c| (*c, Self::cat_total(r, *c)))
                        .filter(|(_, t)| *t > 0)
                        .collect();
                    let sum: u64 = segs.iter().map(|s| s.1).sum::<u64>().max(1);
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
                    let mut x = rect.left();
                    for (c, t) in &segs {
                        let w = rect.width() * (*t as f32 / sum as f32);
                        let seg = Rect::from_min_size(pos2(x, rect.top()), vec2((w - 3.0).max(2.0), rect.height()));
                        ui.painter().rect_filled(seg, 5.0, cat_color(*c));
                        x += w;
                    }
                    ui.add_space(12.0);
                    ui.columns(3, |cols| {
                        for (k, (c, t)) in segs.iter().enumerate() {
                            let ui = &mut cols[k % 3];
                            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
                            let p = ui.painter();
                            if resp.hovered() {
                                p.rect_filled(rect, 8.0, CARD_HOVER);
                            }
                            p.circle_filled(pos2(rect.left() + 14.0, rect.top() + 17.0), 5.0, cat_color(*c));
                            p.text(pos2(rect.left() + 28.0, rect.top() + 17.0), Align2::LEFT_CENTER, c.label(), FontId::proportional(13.5), TEXT_DIM);
                            p.text(pos2(rect.left() + 28.0, rect.top() + 36.0), Align2::LEFT_CENTER, fmt_size(*t), semibold(15.0), TEXT);
                            let pct = format!("{:.0}%", *t as f64 * 100.0 / sum as f64);
                            p.text(pos2(rect.right() - 10.0, rect.top() + 36.0), Align2::RIGHT_CENTER, pct, FontId::proportional(12.5), TEXT_FAINT);
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                nav = Some(View::Cat(*c));
                            }
                        }
                    });
                });
                ui.add_space(14.0);

                // Biggest items
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Biggest space users").font(semibold(16.0)).color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(egui::Button::new(RichText::new(format!("See all  {I_CHEVRON}")).color(ACCENT)).frame(false))
                                .clicked()
                            {
                                nav = Some(View::All);
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let rows = self.rows(r, View::All, false);
                    let linked = Self::linked_counts(r);
                    let max = rows.first().map(|x| x.1).unwrap_or(1);
                    for &(i, s) in rows.iter().filter(|(i, _)| r.items[*i].category != Category::Project).take(10) {
                        let n = if self.merge { linked[i] } else { 0 };
                        if item_row(ui, &r.items[i], s, max, self.selected == Some(i), n).clicked() {
                            select = Some(i);
                        }
                    }
                });
                ui.add_space(14.0);
            }

            self.project_card(ui);
            ui.add_space(8.0);
        });
        if let Some(v) = nav {
            self.view = v;
        }
        if let Some(i) = select {
            self.selected = if self.selected == Some(i) { None } else { Some(i) };
        }
    }

    fn list_view(&mut self, ui: &mut Ui) {
        let (title, sub) = match self.view {
            View::Cat(c) => (c.label(), cat_desc(c)),
            _ => ("All items", "Everything AppWeight found on this PC"),
        };
        header(ui, title, sub);
        if self.view == View::Cat(Category::Project) {
            self.project_card(ui);
            ui.add_space(12.0);
        }
        self.scanning_card(ui);

        ui.horizontal_wrapped(|ui| {
            search_box(ui, &mut self.search, "Search name, publisher, path…", 240.0);
            ui.add_space(4.0);
            segmented(ui, &mut self.sort, &[(SortCol::Size, "Largest"), (SortCol::Name, "A – Z")]);
            ui.add_space(4.0);
            chip(ui, &mut self.merge, "Include app data");
            chip(ui, &mut self.hide_small, "Hide under 10 MB");
        });
        ui.add_space(10.0);

        let Some(r) = &self.result else { return };
        let rows = self.rows(r, self.view, true);
        let total: u64 = rows.iter().map(|x| x.1).sum();
        ui.label(RichText::new(format!("{} items  ·  {}", rows.len(), fmt_size(total))).size(12.5).color(TEXT_FAINT));
        ui.add_space(2.0);

        if rows.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(I_SEARCH).size(28.0).color(TEXT_FAINT));
                let msg = if self.view == View::Cat(Category::Project) && self.search.is_empty() {
                    "Search a folder above to find project dependencies"
                } else {
                    "Nothing matches your filters"
                };
                ui.label(RichText::new(msg).color(TEXT_DIM));
            });
            return;
        }

        let max = rows.iter().map(|x| x.1).max().unwrap_or(1);
        let linked = Self::linked_counts(r);
        let sel = self.selected;
        let merge = self.merge;
        let mut clicked = None;
        ui.spacing_mut().item_spacing.y = 6.0;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW_H, rows.len(), |ui, range| {
            for k in range {
                let (i, s) = rows[k];
                let n = if merge { linked[i] } else { 0 };
                if item_row(ui, &r.items[i], s, max, sel == Some(i), n).clicked() {
                    clicked = Some(i);
                }
            }
        });
        if let Some(i) = clicked {
            self.selected = if self.selected == Some(i) { None } else { Some(i) };
        }
    }

    // ───────────── details panel ─────────────

    fn details(&mut self, ui: &mut Ui) {
        let Some(r) = &self.result else { return };
        let Some(i) = self.selected else { return };
        let Some(it) = r.items.get(i) else { return };
        let mut select = None;
        let mut close = false;
        let color = cat_color(it.category);

        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                let text = format!("{}  {}", cat_icon(it.category), it.category.label());
                let g = ui.painter().layout_no_wrap(text, FontId::proportional(12.0), color);
                let (rect, _) = ui.allocate_exact_size(g.size() + vec2(18.0, 8.0), Sense::hover());
                ui.painter().rect_filled(rect, rect.height() / 2.0, color.gamma_multiply(0.16));
                ui.painter().galley(rect.min + vec2(9.0, 4.0), g, color);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(RichText::new(I_CLOSE).size(12.0).color(TEXT_DIM)).frame(false))
                        .on_hover_text("Close (Esc)")
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(&it.name).font(semibold(21.0)).color(TEXT)).wrap());
            ui.add(egui::Label::new(RichText::new(&it.identity).color(TEXT_DIM)).wrap());
            let meta: Vec<String> = [
                (!it.publisher.is_empty()).then(|| it.publisher.clone()),
                (!it.version.is_empty()).then(|| format!("v{}", it.version)),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !meta.is_empty() {
                ui.label(RichText::new(meta.join("  ·  ")).size(12.5).color(TEXT_FAINT));
            }
            ui.add_space(10.0);

            let linked: Vec<usize> = r.items.iter().enumerate().filter(|(_, x)| x.linked_to == Some(i)).map(|(j, _)| j).collect();
            let linked_sum: u64 = linked.iter().map(|&j| r.items[j].total()).sum();
            let total = it.total();

            card(ui, |ui| {
                section_label(ui, "Size on disk");
                let prefix = if it.uses_reported() { "≈ " } else { "" };
                ui.label(RichText::new(format!("{prefix}{}", fmt_size(total))).font(semibold(32.0)).color(TEXT));
                if it.uses_reported() {
                    ui.label(RichText::new("Reported by the installer; the folder couldn't be measured").size(12.5).color(TEXT_FAINT));
                } else if let Some(rep) = it.reported_size {
                    ui.label(RichText::new(format!("The installer reports {}", fmt_size(rep))).size(12.5).color(TEXT_FAINT));
                }
                if it.data_path.is_some() {
                    ui.add_space(6.0);
                    ui.columns(2, |c| {
                        stat(&mut c[0], "App files", it.size);
                        stat(&mut c[1], "Data & cache", it.data_size);
                    });
                }
                if !linked.is_empty() {
                    ui.add_space(6.0);
                    ui.columns(2, |c| {
                        stat(&mut c[0], "With its data", total + linked_sum);
                        stat(&mut c[1], "Data folders", linked_sum);
                    });
                }
                if it.files > 0 {
                    ui.label(RichText::new(format!("{} files", it.files)).size(12.5).color(TEXT_FAINT));
                }
            });

            if it.errors > 0 {
                ui.add_space(10.0);
                Frame::new()
                    .fill(WARN.gamma_multiply(0.12))
                    .stroke(Stroke::new(1.0, WARN.gamma_multiply(0.4)))
                    .corner_radius(10)
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            ui.label(RichText::new(I_WARN).color(WARN));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} folders or files couldn't be read. Run AppWeight as administrator for a complete number.",
                                        it.errors
                                    ))
                                    .color(WARN),
                                )
                                .wrap(),
                            );
                        });
                    });
            }

            if !linked.is_empty() {
                ui.add_space(10.0);
                card(ui, |ui| {
                    section_label(ui, "Data that belongs to this app");
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for &j in &linked {
                        if link_row(ui, &r.items[j].name, &fmt_size(r.items[j].total())).clicked() {
                            select = Some(j);
                        }
                    }
                });
            }
            if let Some(l) = it.linked_to {
                ui.add_space(10.0);
                card(ui, |ui| {
                    section_label(ui, "Belongs to");
                    if link_row(ui, &r.items[l].name, &fmt_size(r.items[l].total())).clicked() {
                        select = Some(l);
                    }
                });
            } else if !it.related.is_empty() {
                ui.add_space(10.0);
                card(ui, |ui| {
                    section_label(ui, "Probably related to");
                    ui.add(egui::Label::new(RichText::new(&it.related).color(TEXT)).wrap());
                });
            }

            let has_loc = it.path.is_some() || it.data_path.is_some();
            let uninstallable = it.category == Category::StoreApp
                || (it.category == Category::Program && it.identity.starts_with("Installed program"));
            if has_loc || uninstallable {
                ui.add_space(10.0);
                card(ui, |ui| {
                    for (label, p) in [("Location", &it.path), ("App data", &it.data_path)] {
                        if let Some(p) = p {
                            section_label(ui, label);
                            ui.add(egui::Label::new(RichText::new(p.display().to_string()).size(13.0).color(TEXT_DIM)).wrap());
                            ui.horizontal(|ui| {
                                if icon_button(ui, I_OPEN, "Open folder").clicked() {
                                    open_in_explorer(p);
                                }
                                if icon_button(ui, I_COPY, "Copy path").clicked() {
                                    ui.ctx().copy_text(p.display().to_string());
                                }
                            });
                            ui.add_space(6.0);
                        }
                    }
                    if uninstallable && icon_button(ui, I_SETTINGS, "Open Installed apps").clicked() {
                        open_uri("ms-settings:appsfeatures");
                    }
                });
            }

            if !it.notes.is_empty() {
                ui.add_space(10.0);
                card(ui, |ui| {
                    section_label(ui, "Good to know");
                    for n in &it.notes {
                        ui.horizontal_top(|ui| {
                            ui.label(RichText::new(I_INFO).size(12.0).color(TEXT_FAINT));
                            ui.add(egui::Label::new(RichText::new(n).size(13.0).color(TEXT_DIM)).wrap());
                        });
                    }
                });
            }

            if !it.children.is_empty() {
                ui.add_space(10.0);
                card(ui, |ui| {
                    section_label(ui, "What's inside");
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let max = it.children[0].size.max(1);
                    for c in it.children.iter().take(80) {
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                        let p = ui.painter();
                        if resp.hovered() {
                            p.rect_filled(rect, 7.0, CARD_HOVER);
                        }
                        let icon = if c.is_dir { I_FOLDER } else { I_FILE };
                        p.text(pos2(rect.left() + 10.0, rect.top() + 14.0), Align2::LEFT_CENTER, icon, FontId::proportional(13.0), if c.is_dir { WARN } else { TEXT_FAINT });
                        let g = trunc(ui, c.name.clone(), FontId::proportional(13.0), TEXT, rect.width() - 120.0);
                        p.galley(pos2(rect.left() + 32.0, rect.top() + 14.0 - g.size().y / 2.0), g, TEXT);
                        p.text(pos2(rect.right() - 8.0, rect.top() + 14.0), Align2::RIGHT_CENTER, fmt_size(c.size), FontId::proportional(12.5), TEXT_DIM);
                        let track = Rect::from_min_size(pos2(rect.left() + 32.0, rect.top() + 27.0), vec2(rect.width() - 40.0, 3.0));
                        p.rect_filled(track, 2.0, TRACK);
                        let mut f = track;
                        f.set_width((track.width() * (c.size as f32 / max as f32)).max(2.0));
                        p.rect_filled(f, 2.0, color.gamma_multiply(0.8));
                        if resp.on_hover_text("Open in Explorer").on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            if let Some(p) = &it.path {
                                open_in_explorer(&p.join(&c.name));
                            }
                        }
                    }
                });
            }
            ui.add_space(12.0);
        });

        if close {
            self.selected = None;
        }
        if let Some(j) = select {
            self.selected = Some(j);
        }
    }
}

impl eframe::App for AppWeight {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.poll();
        if self.scan.is_some() || self.proj.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(120));
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.selected = None;
        }

        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(284.0)
            .frame(Frame::new().fill(SIDEBAR).inner_margin(Margin::symmetric(14, 18)).stroke(Stroke::new(1.0, BORDER)))
            .show(ui, |ui| self.sidebar(ui));

        if self.selected.is_some() {
            egui::Panel::right("details")
                .resizable(true)
                .default_size(430.0)
                .min_size(340.0)
                .frame(Frame::new().fill(SIDEBAR).inner_margin(Margin::same(18)).stroke(Stroke::new(1.0, BORDER)))
                .show(ui, |ui| self.details(ui));
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin { left: 28, right: 28, top: 22, bottom: 12 }))
            .show(ui, |ui| match self.view {
                View::Overview => self.overview(ui),
                _ => self.list_view(ui),
            });
    }
}
