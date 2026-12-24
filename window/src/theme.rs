//! The window's two themes, dark and light, as the window's own named colours: the
//! palettes of the selected direction, G, the script table
//! (`art/rounds/01-conversation/build/boards.py`). One layout serves both: the themes differ
//! in colours and drawn marks alone. The tray is drawn in the same colours in both.
//!
//! Every colour the window writes in has a contrast of at least 4.5 to 1 against every
//! ground of its theme, so text stays readable wherever a later part of the window puts it.

use bevy::prelude::Color;
use serde::{Deserialize, Serialize};

/// Which of its two themes the window is drawn in. It starts dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl Theme {
    pub fn palette(self) -> &'static Palette {
        match self {
            Self::Dark => &DARK,
            Self::Light => &LIGHT,
        }
    }

    /// The theme's name, as the rail's switch and the window's report say it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    /// The theme the window switches to from this one.
    pub fn other(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

/// A theme's named colours.
pub struct Palette {
    /// The grounds that text stands on.
    pub background: Color,
    pub rail: Color,
    pub card: Color,
    /// A panel's page beside the conversation.
    pub page: Color,
    /// An attempt's strip.
    pub strip: Color,
    /// A question's box.
    pub question_fill: Color,
    /// Words selected in the conversation, as the selected direction draws them.
    pub selected: Color,
    /// The track of the rail's switch.
    pub field: Color,
    /// Rules, edges and the outlines of the rail's keys.
    pub line: Color,
    /// What is written.
    pub ink: Color,
    pub soft: Color,
    /// What the owner wrote in their journal of their own, in the studies' italic.
    pub own: Color,
    /// An attempt's label and edge, and the chosen option of a switch.
    pub accent: Color,
    /// What asks for the owner: the owner's seat while its say is open, and what the table
    /// asks of it.
    pub open: Color,
    /// A question's label and edge.
    pub question: Color,
    /// What is written on `accent`.
    pub on_accent: Color,
    /// A non-player character's name.
    pub npc: Color,
    /// The PCs' names, in the window's order: the one it plays first.
    pub pcs: [Color; 4],
    /// How strong the token of a companion elsewhere is. The third round's studies draw it at
    /// 0.4, and blend its colour with the rail's as sRGB; the window blends their light, so each
    /// theme has the strength that comes out as its study.
    pub elsewhere: f32,
    /// How strong the token of somebody heard from another place is, which the studies draw at
    /// 0.55, worked out the same way.
    pub heard: f32,
}

impl Palette {
    /// Every ground the window writes on, by name.
    pub fn grounds(&self) -> [(&'static str, Color); 7] {
        [
            ("background", self.background),
            ("rail", self.rail),
            ("card", self.card),
            ("page", self.page),
            ("strip", self.strip),
            ("question_fill", self.question_fill),
            ("field", self.field),
        ]
    }

    /// Every colour the window writes in on those grounds, by name.
    pub fn inks(&self) -> [(&'static str, Color); 11] {
        [
            ("ink", self.ink),
            ("soft", self.soft),
            ("own", self.own),
            ("accent", self.accent),
            ("open", self.open),
            ("question", self.question),
            ("npc", self.npc),
            ("first PC", self.pcs[0]),
            ("second PC", self.pcs[1]),
            ("third PC", self.pcs[2]),
            ("fourth PC", self.pcs[3]),
        ]
    }
}

const fn hex(rgb: u32) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// D's table. The fourth PC, whom the studies do not draw, is the window's own.
pub const DARK: Palette = Palette {
    background: hex(0x17130F),
    rail: hex(0x1D1813),
    card: hex(0x231D17),
    page: hex(0x1E1913),
    strip: hex(0x2D251D),
    question_fill: hex(0x192126),
    selected: hex(0x5A4320),
    field: hex(0x1A1511),
    line: hex(0x3A3027),
    ink: hex(0xF1E7D3),
    soft: hex(0xA89A82),
    own: hex(0xD9CBB0),
    accent: hex(0xE8A33D),
    open: hex(0xE8A33D),
    question: hex(0x9DB4C0),
    on_accent: hex(0x17130F),
    npc: hex(0xCDBFA6),
    pcs: [hex(0xE8A33D), hex(0x8FB4D6), hex(0xA6CA94), hex(0xC49BD6)],
    elsewhere: 0.2,
    heard: 0.32,
};

/// E's paper. The fourth PC, whom the studies do not draw, is the window's own.
///
/// Three colours are darker than the studies draw them, each in the same hue and by the
/// least that reaches 4.5 to 1 on the rail, the darkest ground: `open` was #B4541A, 3.72
/// to 1 there; the first PC's name, Ilse's in the studies, #8F5A08, 4.33; and the third's,
/// Maren's, #3F6F33, 4.45 (#51).
pub const LIGHT: Palette = Palette {
    background: hex(0xF3EBDA),
    rail: hex(0xE9DEC6),
    card: hex(0xFBF6EA),
    page: hex(0xFBF6EA),
    strip: hex(0xF8EED9),
    question_fill: hex(0xE8EDEA),
    selected: hex(0xE9C9A0),
    field: hex(0xFFFDF7),
    line: hex(0xD3C5A8),
    ink: hex(0x2B2118),
    soft: hex(0x6B5D4B),
    own: hex(0x4A3B2C),
    accent: hex(0x7B2D22),
    open: hex(0xA04A17),
    question: hex(0x3F5E6E),
    on_accent: hex(0xFBF6EA),
    npc: hex(0x6B5D4B),
    pcs: [hex(0x8B5708), hex(0x2F5F8A), hex(0x3F6E33), hex(0x763D8F)],
    elsewhere: 0.5,
    heard: 0.68,
};

/// The tray where checks and rolls stand, the same in both themes.
pub mod tray {
    use super::hex;
    use bevy::prelude::Color;

    pub const FILL: Color = hex(0x12302F);
    pub const EDGE: Color = hex(0x1F4B48);
    /// The open tray's outline, and the felt the dice are thrown onto.
    pub const OUTLINE: Color = hex(0x2C6B65);
    pub const DEEP: Color = hex(0x0D2423);
    pub const LABEL: Color = hex(0x8FD0C6);
    pub const TEXT: Color = hex(0xB9D6D0);
    pub const INK: Color = hex(0xF1E7D3);
    /// The pill of a roll that succeeded, and of one that failed, which the studies leave
    /// to "another colour": a clay that its words and its cross also tell apart.
    pub const SUCCESS: Color = hex(0x9CC08A);
    pub const FAILURE: Color = hex(0xD69A83);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The contrast of two colours, as WCAG 2 computes it from their relative luminance.
    fn contrast(one: Color, other: Color) -> f64 {
        fn luminance(colour: Color) -> f64 {
            let srgb = colour.to_srgba();
            let linear = |channel: f32| {
                // The channel as its byte, so the sum is the one a byte-wise tool makes.
                let channel = f64::from((channel * 255.0).round()) / 255.0;
                if channel <= 0.04045 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(srgb.red) + 0.7152 * linear(srgb.green) + 0.0722 * linear(srgb.blue)
        }
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    #[test]
    fn the_contrast_is_wcag_2s() {
        let near = |found: f64, expected: f64| (found - expected).abs() < 0.005;
        assert!(near(contrast(hex(0x000000), hex(0xFFFFFF)), 21.0));
        assert!(near(contrast(hex(0xFFFFFF), hex(0xFFFFFF)), 1.0));
        // The grey that WCAG's examples put just under 4.5 to 1 on white, and the one just
        // over it.
        assert!(near(contrast(hex(0x777777), hex(0xFFFFFF)), 4.48));
        assert!(near(contrast(hex(0x767676), hex(0xFFFFFF)), 4.54));
    }

    #[test]
    fn in_both_themes_body_text_and_labels_have_a_contrast_of_at_least_4_5_to_1_against_their_ground()
     {
        let mut short = Vec::new();
        let mut pairs = 0;
        let mut pair = |theme: &str, ink: &str, colour: Color, ground: &str, under: Color| {
            pairs += 1;
            let found = contrast(colour, under);
            if found < 4.5 {
                short.push(format!("{theme}: {ink} on {ground} is {found:.2} to 1"));
            }
        };
        for theme in [Theme::Dark, Theme::Light] {
            let palette = theme.palette();
            for (ground, under) in palette.grounds() {
                for (ink, colour) in palette.inks() {
                    pair(theme.name(), ink, colour, ground, under);
                }
            }
            pair(
                theme.name(),
                "on_accent",
                palette.on_accent,
                "accent",
                palette.accent,
            );
            pair(
                theme.name(),
                "ink",
                palette.ink,
                "selected",
                palette.selected,
            );
        }
        // The tray is the same in both themes: its words on its fill and on the felt, and
        // the names of who rolls in their dark colours.
        let mut inks = vec![
            ("label", tray::LABEL),
            ("text", tray::TEXT),
            ("ink", tray::INK),
            ("npc", DARK.npc),
        ];
        inks.extend(DARK.pcs.iter().map(|colour| ("a PC's name", *colour)));
        for (ink, colour) in inks {
            pair("tray", ink, colour, "fill", tray::FILL);
            pair("tray", ink, colour, "felt", tray::DEEP);
        }
        pair("tray", "fill", tray::FILL, "success", tray::SUCCESS);
        pair("tray", "fill", tray::FILL, "failure", tray::FAILURE);
        pair("tray", "felt", tray::DEEP, "the roll's button", tray::INK);
        assert_eq!(
            pairs,
            2 * (7 * 11 + 2) + 2 * 8 + 3,
            "Every pair is computed"
        );
        assert!(short.is_empty(), "{short:#?}");
    }
}
