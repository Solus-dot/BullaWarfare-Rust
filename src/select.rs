//! Character select, drawn like the battle. Offline and online play share every piece.

use crate::kit::{
    ATTACK, GOOD, HEAL, NIGHT, NIGHT_LIGHT, TEAM, arrival, banner, card, chip, chip_width,
    color_button, diamond, fade, idle, move_card, pixel_arrow, pixel_ellipse, platform,
};
use crate::sound::{self, Sfx};
use crate::{ACCENT, CREAM, INK, MUTED, Ui, W};
use bulla_warfare::battle::Character;
use macroquad::prelude::*;

const DEFENCE: Color = Color::from_rgba(92, 154, 236, 255);
/// Reads one of a fighter's numbers.
type Stat = fn(&Character) -> i32;

/// The ribbon across the top saying what happens next.
pub fn title(ui: &Ui, text: &str, color: Color) {
    let width = ui.body_width(text, 16) + 56.;
    let ribbon = Rect::new(550. - width / 2., 80., width, 32.);
    draw_rectangle(ribbon.x + 4., ribbon.y + 5., ribbon.w, ribbon.h, INK);
    draw_rectangle(ribbon.x, ribbon.y, ribbon.w, ribbon.h, color);
    ui.body_centered(text, ribbon, 16, INK);
}

fn layout(count: usize) -> (usize, f32) {
    (1..=count)
        .map(|columns| {
            let rows = count.div_ceil(columns);
            (
                columns,
                (1020. / columns as f32).min(180. / rows as f32).min(86.),
            )
        })
        .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        .unwrap()
}

/// Where the arrow keys move to from `current` in the grid.
pub fn navigation(current: usize, count: usize) -> Option<usize> {
    let columns = layout(count).0 as isize;
    let step = if is_key_pressed(KeyCode::Right) {
        1
    } else if is_key_pressed(KeyCode::Left) {
        -1
    } else if is_key_pressed(KeyCode::Down) {
        columns
    } else if is_key_pressed(KeyCode::Up) {
        -columns
    } else {
        return None;
    };
    sound::play(Sfx::Blip);
    Some((current as isize + step).rem_euclid(count as isize) as usize)
}

/// The fighters to choose from. Returns the one clicked.
pub fn grid(
    ui: &Ui,
    roster: &[Character],
    picked: [Option<usize>; 2],
    enabled: bool,
    age: f64,
) -> Option<usize> {
    let (columns, side) = layout(roster.len());
    let rows = roster.len().div_ceil(columns);
    let mut chosen = None;
    for (i, c) in roster.iter().enumerate() {
        let row = i / columns;
        let row_count = (roster.len() - row * columns).min(columns);
        // Tiles drop into place in a quick ripple.
        let drop = (1. - arrival(age * 2., i / 2)) * -30.;
        let slot = Rect::new(
            (W - row_count as f32 * side) / 2. + (i % columns) as f32 * side + 3.,
            122. + (180. - rows as f32 * side) / 2. + row as f32 * side + 3. + drop,
            side - 6.,
            side - 6.,
        );
        let hovered = enabled && Ui::hovered(slot);
        let [first, second] = picked.map(|p| p == Some(i));
        let lift = if hovered { -5. } else { 0. };
        let rect = Rect::new(slot.x, slot.y + lift, slot.w, slot.h);
        draw_rectangle(slot.x + 3., slot.y + 5., slot.w, slot.h, INK);
        let edge = if hovered {
            ACCENT
        } else if first {
            TEAM[0]
        } else if second {
            TEAM[1]
        } else {
            NIGHT_LIGHT
        };
        draw_rectangle(rect.x, rect.y, rect.w, rect.h, edge);
        if first && second && !hovered {
            draw_rectangle(rect.x + rect.w / 2., rect.y, rect.w / 2., rect.h, TEAM[1]);
        }
        let inner = Rect::new(rect.x + 3., rect.y + 3., rect.w - 6., rect.h - 6.);
        let fill = if hovered { NIGHT_LIGHT } else { NIGHT };
        draw_rectangle(inner.x, inner.y, inner.w, inner.h, fill);
        if first || second {
            draw_rectangle(inner.x, inner.y, inner.w, inner.h, fade(edge, 0.3));
        }
        let portrait = if side >= 70. {
            rect.h - 20.
        } else {
            rect.h - 8.
        };
        let bob = if first || second || hovered {
            idle(i, 3.)
        } else {
            0.
        };
        ui.image(
            &c.sprite,
            Rect::new(
                rect.x + (rect.w - portrait) / 2.,
                rect.y + 1. + bob,
                portrait,
                portrait,
            ),
            false,
            WHITE,
        );
        if side >= 70. {
            ui.body_centered(
                &c.name,
                Rect::new(rect.x, rect.bottom() - 19., rect.w, 16.),
                8,
                CREAM,
            );
        }
        if first {
            chip(ui, "P1", rect.x - 3., rect.y - 5., 12, TEAM[0]);
        }
        if second {
            let width = chip_width(ui, "P2", 12);
            chip(
                ui,
                "P2",
                rect.right() - width + 3.,
                rect.y - 5.,
                12,
                TEAM[1],
            );
        }
        if hovered && is_mouse_button_pressed(MouseButton::Left) {
            sound::play(Sfx::Click);
            chosen = Some(i);
        }
    }
    chosen
}

/// What one half of character select shows.
pub struct Side<'a> {
    /// "P1" offline, the player's own name online: the same tag as their battle plate.
    pub owner: &'a str,
    pub fighter: Option<usize>,
    pub ready: bool,
    /// Whether this viewer may press the ready button, and its key.
    pub enabled: bool,
    pub key: Option<KeyCode>,
}

/// One player's half. Returns whether its ready button was pressed.
pub fn panel(
    ui: &Ui,
    roster: &[Character],
    p: usize,
    side: Side,
    browse: &mut Browse,
    age: f64,
) -> bool {
    // The two halves slide in from their own edges.
    let slide = (1. - arrival(age, 1)) * if p == 0 { -620. } else { 620. };
    let x = 16. + p as f32 * 548. + slide;
    card(Rect::new(x, 312., 520., 390.), TEAM[p], false);
    // A player named after their fighter needs no second copy of the name.
    let fighter = side.fighter.map(|i| roster[i].name.as_str());
    if !fighter.is_some_and(|name| side.owner.eq_ignore_ascii_case(name)) {
        chip(ui, &side.owner.to_uppercase(), x + 14., 320., 16, TEAM[p]);
    }

    let Some(c) = side.fighter.map(|i| &roster[i]) else {
        platform(ui, x + 260., 570., 264.);
        pixel_arrow(x + 260., 504. + idle(p, 8.), 6., 0., TEAM[p]);
        return false;
    };

    // The fighter idles on its platform, as in battle.
    platform(ui, x + 84., 464., 132.);
    pixel_ellipse(x + 84., 464., vec2(52., 8.), fade(INK, 0.35));
    ui.image(
        &c.sprite,
        Rect::new(x + 20., 348. + idle(p, 4.), 128., 128.),
        p == 1,
        WHITE,
    );

    banner(ui, &c.name, x + 334., 374., 24, CREAM);
    // Bars compare the fighters with each other: the roster's lowest fills three blocks.
    let stats: [(&str, Color, Stat); 3] = [
        ("HP", GOOD, |c| c.max_hp),
        ("ATK", ATTACK, |c| c.attack),
        ("DEF", DEFENCE, |c| c.defense),
    ];
    for (row, (label, color, value)) in stats.into_iter().enumerate() {
        let y = 388. + row as f32 * 19.;
        let low = roster.iter().map(value).min().unwrap_or(0);
        let high = roster.iter().map(value).max().unwrap_or(0);
        let share = (value(c) - low) as f32 / (high - low).max(1) as f32;
        let filled = 3 + (share * 7.).round() as usize;
        ui.centered(
            label,
            Rect::new(x + 160., y - 3., 60., 20.),
            &ui.menu_font,
            16,
            MUTED,
        );
        // Blocks fill one after another as the panel arrives.
        let shown = (arrival(age, 4 + row) * filled as f32).round() as usize;
        for block in 0..10 {
            let at = x + 220. + block as f32 * 20.;
            draw_rectangle(at + 2., y + 3., 17., 12., INK);
            let fill = if block < shown { color } else { NIGHT_LIGHT };
            draw_rectangle(at, y, 17., 12., fill);
        }
        ui.centered(
            &value(c).to_string(),
            Rect::new(x + 424., y - 3., 72., 20.),
            &ui.menu_font,
            16,
            CREAM,
        );
    }

    // The one place that says where this player stands.
    let button = Rect::new(x + 172., 448., 326., 32.);
    let pressed = match (side.ready, side.enabled) {
        (false, true) => color_button(ui, button, "Lock In", TEAM[p], side.key),
        (false, false) => ui.button(button, "Choosing...", false, false, None),
        // Online, a second press takes it back.
        (true, true) => color_button(ui, button, "Ready", HEAL, side.key),
        (true, false) => {
            card(button, HEAL, false);
            ui.body_centered("Ready", button, 16, CREAM);
            false
        }
    };

    let keys = if p == 0 {
        [KeyCode::A, KeyCode::D]
    } else {
        [KeyCode::J, KeyCode::L]
    };
    // Slim buttons showing just their key, either side of the move.
    if ui.button(
        Rect::new(x + 8., 492., 32., 84.),
        "",
        false,
        true,
        Some(keys[0]),
    ) {
        browse.index = (browse.index + 3) % 4;
    }
    if ui.button(
        Rect::new(x + 480., 492., 32., 84.),
        "",
        false,
        true,
        Some(keys[1]),
    ) {
        browse.index = (browse.index + 1) % 4;
    }
    let m = &c.moves[browse.index];
    let slot = Rect::new(x + 46., 492., 428., 84.);
    move_card(ui, m, slot, None, Ui::hovered(slot));
    // Long descriptions turn their own pages, from the first each time.
    let showing = Some((side.fighter.unwrap_or(0), browse.index));
    if browse.showing != showing {
        browse.showing = showing;
        browse.since = get_time();
    }
    let pages = ui.pages(&m.description, 490., 16, 5);
    let page = ((get_time() - browse.since) / 4.) as usize % pages.len();
    for (row, line) in pages[page].iter().enumerate() {
        ui.body(line, x + 16., 600. + row as f32 * 20., 16, CREAM);
    }
    if pages.len() > 1 {
        for dot in 0..pages.len() {
            let at = x + 508. - (pages.len() - dot) as f32 * 14.;
            draw_rectangle(at, 690., 8., 8., if dot == page { ACCENT } else { MUTED });
        }
    }
    pressed
}

/// The badge between the two halves.
pub fn versus(ui: &Ui) {
    diamond(ui, 550., 408., 30., "VS", 16);
}

/// Which of a fighter's moves a panel is showing.
#[derive(Clone, Copy, Default)]
pub struct Browse {
    index: usize,
    /// The fighter and move on show, and since when.
    showing: Option<(usize, usize)>,
    since: f64,
}

pub struct Selection {
    pub selected: [usize; 2],
    confirmed: [bool; 2],
    previewed: [bool; 2],
    moves: [Browse; 2],
}

impl Selection {
    /// Whether anyone is still choosing.
    pub fn choosing(&self) -> bool {
        !self.confirmed[1]
    }

    pub fn new() -> Self {
        Self {
            selected: [0, 1],
            confirmed: [false; 2],
            previewed: [false; 2],
            moves: Default::default(),
        }
    }

    /// Offline character select. Returns whether the battle should start.
    pub fn draw(&mut self, ui: &Ui, roster: &[Character], age: f64) -> bool {
        let player = if self.confirmed[0] { 1 } else { 0 };
        for index in &mut self.selected {
            *index = (*index).min(roster.len() - 1);
        }
        // Enter first shows a fighter; only a later press, on its button, readies it.
        let shown = self.previewed;
        if !self.confirmed[1] {
            if let Some(index) = navigation(self.selected[player], roster.len()) {
                self.selected[player] = index;
                self.previewed[player] = true;
            }
            if is_key_pressed(KeyCode::Enter) && !self.previewed[player] {
                self.previewed[player] = true;
                sound::play(Sfx::Blip);
            }
        }
        let both = self.confirmed.iter().all(|c| *c);
        if !both {
            let text = [
                "Player 1: choose your fighter",
                "Player 2: choose your fighter",
            ];
            title(ui, text[player], TEAM[player]);
        }
        let picked = std::array::from_fn(|p| self.previewed[p].then_some(self.selected[p]));
        if let Some(i) = grid(ui, roster, picked, !both, age) {
            if self.previewed[player] && self.selected[player] == i {
                self.confirmed[player] = true;
            } else {
                self.selected[player] = i;
                self.previewed[player] = true;
            }
        }
        for (p, owner) in ["P1", "P2"].into_iter().enumerate() {
            let turn = p == player && !self.confirmed[p];
            let side = Side {
                owner,
                fighter: self.previewed[p].then_some(self.selected[p]),
                ready: self.confirmed[p],
                enabled: turn,
                key: (turn && shown[p]).then_some(KeyCode::Enter),
            };
            if panel(ui, roster, p, side, &mut self.moves[p], age) {
                self.confirmed[p] = true;
            }
        }
        versus(ui);
        if ui.button(
            Rect::new(16., 718., 320., 42.),
            "Reset",
            false,
            true,
            Some(KeyCode::F),
        ) {
            *self = Self::new();
        }
        let start = Rect::new(674., 718., 406., 42.);
        if both {
            color_button(ui, start, "Start Battle", HEAL, Some(KeyCode::Space))
        } else {
            ui.button(start, "Start Battle", false, false, Some(KeyCode::Space))
        }
    }
}
