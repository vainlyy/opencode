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
