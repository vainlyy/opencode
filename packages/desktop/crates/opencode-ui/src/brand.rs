//! The three paths and Signal colors of the NoLimitsAI web wordmark.

use std::sync::OnceLock;

use rune::{Color, Direction, El, Path, Shape, TextStyle, canvas, row, text};

pub fn ice() -> Color { rune::color::hex("#74e6ff").unwrap_or(Color::WHITE) }
pub fn on_ice() -> Color { rune::color::hex("#09181e").unwrap_or(Color::BLACK) }
pub fn ivory() -> Color { rune::color::hex("#f7f2e5").unwrap_or(Color::WHITE) }
pub fn panel() -> Color { rune::color::hex("#171e24").unwrap_or(Color::BLACK) }
pub fn ink() -> Color { rune::color::hex("#101418").unwrap_or(Color::BLACK) }
pub fn muted() -> Color { rune::color::hex("#b3c0c4").unwrap_or(Color::WHITE) }
pub fn line() -> Color { rune::color::hex("#35454f").unwrap_or(Color::BLACK) }

pub(crate) fn apply_palette(p: &mut crate::palette::Pal) {
    let dark = p.dark;
    let fallback = p.text;
    let hex = |h: &str| rune::color::hex(h).unwrap_or(fallback);
    p.accent = if dark { ice() } else { hex("#00657a") };
    p.accent_hover = if dark { hex("#a9efff") } else { hex("#004a59") };
    p.interactive = p.accent;
    p.v2.icon_accent = p.accent;
    p.v2.icon_accent_hover = p.accent_hover;
    p.v2.border_focus = p.accent;
    p.q.focus = p.accent;
    p.q.submit = ice();
    p.q.submit_text = on_ice();
    p.bg_deep = if dark { ink() } else { hex("#e8eff0") };
    p.bg_base = if dark { panel() } else { hex("#fbfcfc") };
    p.layer1 = if dark { hex("#1b252c") } else { Color::WHITE };
    p.layer2 = if dark { hex("#212c34") } else { hex("#f0f5f6") };
    p.layer3 = if dark { hex("#293740") } else { hex("#e4edef") };
    p.border = if dark { line() } else { hex("#c3d2d7") };
    p.text = if dark { ivory() } else { ink() };
    p.muted = if dark { muted() } else { hex("#435761") };
    p.faint = if dark { hex("#95a6ae") } else { hex("#576d76") };
    p.frost = p.bg_base.alpha(0.92);
    p.row_active = p.accent.alpha(0.10);
    p.selection = p.accent.alpha(0.24);
}

pub fn mark(size: f32) -> El {
    static PATHS: OnceLock<[Path; 3]> = OnceLock::new();
    let [tile, letter, corner] = PATHS.get_or_init(|| [
        Path::from_svg("M2 2H22L30 10V30H10L2 22V2Z"),
        Path::from_svg("M9 22V10H12L20 18V10H23V22H20L12 14V22H9Z"),
        Path::from_svg("M24 3.5H29V8.5L24 3.5Z"),
    ]);
    let copper = rune::color::hex("#ffae90").unwrap_or(Color::WHITE);
    let shape = Shape::with_capacity(3).view_box(32.0, 32.0)
        .fill_path(tile, ice()).fill_path(letter, on_ice()).fill_path(corner, copper);
    canvas(shape).size(size, size).dir(Direction::Ltr).unmirrored().a11y_hidden()
}

pub fn wordmark(dark: bool, size: f32) -> El {
    let style = TextStyle::new(size, 650.0).lh((size * 1.32).ceil());
    let accent = if dark { ice() } else { rune::color::hex("#00657a").unwrap_or(Color::BLACK) };
    row().dir(Direction::Ltr).role("img").label_static("NoLimitsAI").center_y()
        .child(mark((size * 1.42).round()).mr((size * 0.34).round()))
        .child(text("NoLimits").font(style).color(if dark { ivory() } else { ink() }))
        .child(text("AI").font(style).color(accent))
}
