//! The design system: every colour, space, size and border the screens are built from.
//!
//! - Space is a 4px scale: [`GAP_TIGHT`], [`GAP`], [`MARGIN`], [`GROUP_GAP`].
//! - A card, field or tile has a [`BORDER`], and its content starts [`INSET`] from its
//!   outer edge ([`INSET_TIGHT`] where space is dense).
//! - Everything raised casts the same [`SHADOW`].
//! - Buttons are [`CONTROL`] tall, or [`CONTROL_SMALL`] inside another surface.
//! - Text sits on the pixel fonts' 8px grid. [`TAG_SMALL`] is the one exception.

use crate::{H, W};
use macroquad::prelude::*;

// Surfaces.
pub const INK: Color = Color::from_rgba(15, 23, 42, 255);
pub const NIGHT: Color = Color::from_rgba(24, 33, 56, 255);
pub const NIGHT_LIGHT: Color = Color::from_rgba(43, 57, 90, 255);
pub const EDGE: Color = Color::from_rgba(65, 83, 111, 255);
pub const DISABLED: Color = Color::from_rgba(62, 72, 102, 255);
// Lettering.
pub const CREAM: Color = Color::from_rgba(255, 240, 205, 255);
/// Secondary text on the dark panels.
pub const MUTED: Color = Color::from_rgba(160, 172, 204, 255);
// The accent and the two sides.
pub const ACCENT: Color = Color::from_rgba(255, 200, 87, 255);
pub const MINT: Color = Color::from_rgba(128, 224, 177, 255);
pub const CORAL: Color = Color::from_rgba(255, 143, 143, 255);
pub const TEAM: [Color; 2] = [MINT, CORAL];
// What a move or a number is about.
pub const ATTACK: Color = Color::from_rgba(232, 88, 80, 255);
pub const HEAL: Color = Color::from_rgba(46, 170, 115, 255);
pub const BOOST: Color = Color::from_rgba(226, 150, 30, 255);
pub const WEAKEN: Color = Color::from_rgba(138, 102, 214, 255);
pub const POISON: Color = Color::from_rgba(112, 156, 35, 255);
pub const DEFENCE: Color = Color::from_rgba(92, 154, 236, 255);
pub const GOOD: Color = Color::from_rgba(104, 232, 150, 255);
pub const BAD: Color = Color::from_rgba(255, 108, 108, 255);

/// Between parts of one thing: tags, list rows, a control and its arrows.
pub const GAP_TIGHT: f32 = 8.;
/// Between neighbouring cards and buttons.
pub const GAP: f32 = 12.;
/// Between the screen's edge and anything on it.
pub const MARGIN: f32 = 16.;
/// Between stacked groups, clear of the upper one's shadow and the lower one's glow.
pub const GROUP_GAP: f32 = 24.;

pub const BORDER: f32 = 4.;
pub const INSET: f32 = BORDER + 16.;
pub const INSET_TIGHT: f32 = BORDER + 12.;
pub const SHADOW: Vec2 = vec2(4., 6.);
/// The lit top edge of a surface, and of a tag.
pub const BEVEL: f32 = 4.;
pub const BEVEL_TAG: f32 = 2.;
pub const SHINE: Color = Color::new(1., 1., 1., 0.22);

pub const CONTROL: f32 = 44.;
pub const CONTROL_SMALL: f32 = 32.;
/// The coloured title strip of a panel; its content starts `INSET` below the band.
pub const TITLE_BAND: f32 = 52.;
pub const PANEL_TOP: f32 = BORDER + TITLE_BAND + 16.;
pub const PANEL_W: f32 = 740.;
/// Room between the two sides' cards, for the VS.
pub const VS_GAP: f32 = 76.;
pub const HINT_BAR: f32 = 24.;
/// Where a screen's bottom row of buttons and its messages sit.
pub const BOTTOM_ROW: f32 = H - HINT_BAR - GAP_TIGHT - CONTROL;

pub const TEXT_SMALL: u16 = 8;
pub const TEXT: u16 = 16;
pub const TEXT_LARGE: u16 = 24;
/// Tags on the compact move card and the roster tiles.
pub const TAG_SMALL: u16 = 12;
/// Line height of running copy set in the narrow face.
pub const PROSE_LINE: f32 = 17.;
/// Line height of text box copy, as a multiple of its size.
pub const LEADING: f32 = 1.25;

/// A centred panel of the standard width.
pub fn modal(y: f32, height: f32) -> Rect {
    Rect::new((W - PANEL_W) / 2., y, PANEL_W, height)
}
