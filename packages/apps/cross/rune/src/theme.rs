//! The classic swiss-manager.at-inspired palette: bright paper surfaces,
//! dense rows, and a restrained blue accent. Light is the canonical look;
//! the dark variant keeps the same restrained character.

use rune::{color::hex, Color};
use rune_kit::{Kit, PaletteFocus, PaletteSeed};

pub const ACCENT: &str = "#1a5fb4";
pub const LIGHT_BG: &str = "#ffffff";
pub const LIGHT_FG: &str = "#1c1e21";
pub const DARK_BG: &str = "#16181c";
pub const DARK_FG: &str = "#f2f3f5";

fn color(value: &str, fallback: Color) -> Color {
    hex(value).unwrap_or(fallback)
}

pub fn classic_kit(dark: bool) -> Kit {
    let (bg, fg) = if dark {
        (DARK_BG, DARK_FG)
    } else {
        (LIGHT_BG, LIGHT_FG)
    };
    let seed = PaletteSeed {
        bg: color(bg, Color::BLACK),
        fg: color(fg, Color::WHITE),
        accent: color(ACCENT, Color::WHITE),
    };
    Kit::from_palette_focus(seed, PaletteFocus::Accent)
}

pub fn accent() -> Color {
    color(ACCENT, Color::WHITE)
}

pub fn success() -> Color {
    color("#2e9e5b", Color::WHITE)
}

pub fn warning() -> Color {
    color("#c79a1f", Color::WHITE)
}

pub fn danger() -> Color {
    color("#c01c28", Color::WHITE)
}

pub fn with_alpha(mut color: Color, alpha: f32) -> Color {
    color.a = alpha;
    color
}
