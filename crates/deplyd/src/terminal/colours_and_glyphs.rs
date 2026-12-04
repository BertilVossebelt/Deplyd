//! The colours and glyphs every report prints with.

use super::links::links_supported;
use anstyle::{Color, RgbColor, Style};

/// The palette. One tonal family, muted rather than washed: a verdict should
/// read as a verdict, not as an alarm.
///
/// Tuned for a dark terminal, which cannot also suit a light one: teal, sage and
/// amber are high-luminance hues and sit near 2:1 against white whatever their
/// chroma. Against #1e1e1e these run 4.7 to 8.7.
///
/// 24-bit, since the 256-colour cube could only offer these or a step paler, and
/// every theme remaps the basic sixteen. anstream degrades it for a legacy
/// Windows console and drops it for a pipe or NO_COLOR.
///
/// Named for the job, not the hue. The hue is the part that changes.
pub const fn ink(r: u8, g: u8, b: u8) -> Style {
    Style::new().fg_color(Some(Color::Rgb(RgbColor(r, g, b))))
}

/// Headings, and the environment a report is about. Dusty teal.
pub const ACCENT: Style = ink(0x5c, 0xcc, 0xcc);

/// Deployd, and anything else that went the way it should. Sage.
pub const OK: Style = ink(0x59, 0xc5, 0x59);

/// Uncertain, not merged, not covered: true but needs reading. Tan.
pub const WARN: Style = ink(0xf3, 0xab, 0x3f);

/// Not deployd, reverted, and the line a run stops on. Soft red.
///
/// Lighter and it reads as pink whatever its chroma, so this is the one colour
/// that had to come down as well as along: 4.7 against #1e1e1e, just past AA.
pub const BAD: Style = ink(0xea, 0x53, 0x53);

/// Detail beside the thing it belongs to. Neutral grey, not the theme's.
pub const DIM: Style = ink(0x9a, 0x9a, 0x9a);

pub const BOLD: Style = Style::new().bold();

/// The column values line up in, so a verdict and the fields under it share an edge.
pub const FIELD: usize = 10;

/// Marks beside a verdict. Tied to colour support, which asks the same thing:
/// a pipe or NO_COLOR gets plain ASCII.
pub struct Glyphs {
    pub ok: &'static str,
    pub warn: &'static str,
    pub bad: &'static str,
    pub dot: &'static str,
}

pub fn glyphs() -> Glyphs {
    if links_supported() {
        Glyphs {
            ok: "\u{2713}",
            warn: "!",
            bad: "\u{2717}",
            dot: "\u{b7}",
        }
    } else {
        Glyphs {
            ok: "+",
            warn: "!",
            bad: "x",
            dot: "-",
        }
    }
}
