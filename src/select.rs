//! Character select, drawn like the battle. Offline and online play share every piece.

use crate::kit::{
    STAR, arrival, banner, card, chip, chip_width, color_button, fade, frame, idle, label_bar,
    move_card, pixel_arrow, pixel_ellipse, platform, prose, section, shadow,
};
use crate::sound::{self, Sfx};
use crate::theme::*;
use crate::{Ui, W};
use bulla_warfare::battle::Character;
use macroquad::prelude::*;

/// Reads one of a fighter's numbers.
type Stat = fn(&Character) -> i32;

/// One player's half of the screen.
const PANEL_WIDTH: f32 = (W - 2. * MARGIN - VS_GAP) / 2.;
const PANEL_Y: f32 = 312.;
const PANEL_HEIGHT: f32 = 400.;

/// The ribbon across the top saying what happens next.
pub fn title(ui: &Ui, text: &str, color: Color) {
    label_bar(ui, text, 80., color);
}

fn layout(count: usize) -> (usize, f32) {
    (1..=count)
        .map(|columns| {
            let rows = count.div_ceil(columns);
            (
                columns,
                (1020. / columns as f32).min(180. / rows as f32).min(88.),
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
    second_tag: &str,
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
            (W - row_count as f32 * side) / 2. + (i % columns) as f32 * side + GAP_TIGHT / 2.,
            122. + (180. - rows as f32 * side) / 2. + row as f32 * side + GAP_TIGHT / 2. + drop,
            side - GAP_TIGHT,
            side - GAP_TIGHT,
        );
        let hovered = enabled && Ui::hovered(slot);
        let [first, second] = picked.map(|p| p == Some(i));
        let lift = if hovered { -5. } else { 0. };
        let rect = Rect::new(slot.x, slot.y + lift, slot.w, slot.h);
        shadow(slot);
        let edge = if hovered {
            ACCENT
        } else if first {
            TEAM[0]
        } else if second {
            TEAM[1]
        } else {
            NIGHT_LIGHT
        };
        let fill = if hovered { NIGHT_LIGHT } else { NIGHT };
        frame(rect, edge, fill);
        let inner = crate::kit::inside(rect);
        if first && second && !hovered {
            // Both picked it: the right half of the border is the second side's.
            draw_rectangle(rect.x + rect.w / 2., rect.y, rect.w / 2., rect.h, TEAM[1]);
            draw_rectangle(inner.x, inner.y, inner.w, inner.h, fill);
        }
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
                Rect::new(rect.x, rect.bottom() - BORDER - 16., rect.w, 16.),
                TEXT_SMALL,
                CREAM,
            );
        }
        if first {
            chip(
                ui,
                "P1",
                rect.x - BORDER,
                rect.y - BORDER,
                TAG_SMALL,
                TEAM[0],
            );
        }
        if second {
            let width = chip_width(ui, second_tag, TAG_SMALL);
            chip(
                ui,
                second_tag,
                rect.right() - width + BORDER,
                rect.y - BORDER,
                TAG_SMALL,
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
    browse: &mut usize,
    age: f64,
) -> bool {
    // The two halves slide in from their own edges, and leave room between them for the VS.
    let slide = (1. - arrival(age, 1)) * if p == 0 { -620. } else { 620. };
    let x = MARGIN + p as f32 * (PANEL_WIDTH + VS_GAP) + slide;
    card(
        Rect::new(x, PANEL_Y, PANEL_WIDTH, PANEL_HEIGHT),
        TEAM[p],
        false,
    );
    // Everything inside keeps this far from both sides.
    let (left, right) = (x + INSET_TIGHT, x + PANEL_WIDTH - INSET_TIGHT);
    // A player named after their fighter needs no second copy of the name.
    let fighter = side.fighter.map(|i| roster[i].name.as_str());
    if !fighter.is_some_and(|name| side.owner.eq_ignore_ascii_case(name)) {
        chip(
            ui,
            &side.owner.to_uppercase(),
            left,
            PANEL_Y + INSET_TIGHT,
            TEXT,
            TEAM[p],
        );
    }

    let Some(c) = side.fighter.map(|i| &roster[i]) else {
        let centre = x + PANEL_WIDTH / 2.;
        platform(ui, centre, 570., 264.);
        pixel_arrow(centre, 504. + idle(p, 8.), 6., 0., TEAM[p]);
        return false;
    };

    // The fighter idles on its platform, as in battle.
    platform(ui, x + 84., 468., 132.);
    pixel_ellipse(x + 84., 468., vec2(52., 8.), fade(INK, 0.35));
    ui.image(
        &c.sprite,
        Rect::new(x + 20., 352. + idle(p, 4.), 128., 128.),
        p == 1,
        WHITE,
    );

    banner(ui, &c.name, x + 320., 376., TEXT_LARGE, CREAM);
    // Bars compare the fighters with each other: the roster's lowest fills three blocks.
    let stats: [(&str, Color, Stat); 3] = [
        ("HP", GOOD, |c| c.max_hp),
        ("ATK", ATTACK, |c| c.attack),
        ("DEF", DEFENCE, |c| c.defense),
    ];
    for (row, (label, color, value)) in stats.into_iter().enumerate() {
        let y = 390. + row as f32 * 19.;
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
            Rect::new(right - 62., y - 3., 62., 20.),
            &ui.menu_font,
            16,
            CREAM,
        );
    }

    // The one place that says where this player stands.
    let button = Rect::new(x + 172., 448., right - x - 172., CONTROL_SMALL);
    let pressed = match (side.ready, side.enabled) {
        (false, true) => color_button(ui, button, "Lock In", TEAM[p], side.key),
        (false, false) => ui.button(button, "Choosing...", false, false, None),
        // Online, a second press takes it back.
        (true, true) => color_button(ui, button, "Ready", HEAL, side.key),
        (true, false) => {
            card(button, HEAL, false);
            ui.body_centered("Ready", button, TEXT, CREAM);
            false
        }
    };

    let keys = if p == 0 {
        [KeyCode::A, KeyCode::D]
    } else {
        [KeyCode::J, KeyCode::L]
    };
    // Slim buttons showing just their key, either side of the move.
    const ARROW_WIDTH: f32 = 28.;
    // Without keys to show, they point which way they go.
    let (back, on) = if crate::touch() { ("<", ">") } else { ("", "") };
    if ui.button(
        Rect::new(left, 488., ARROW_WIDTH, 84.),
        back,
        false,
        true,
        Some(keys[0]),
    ) {
        *browse = (*browse + 4) % 5;
    }
    if ui.button(
        Rect::new(right - ARROW_WIDTH, 488., ARROW_WIDTH, 84.),
        on,
        false,
        true,
        Some(keys[1]),
    ) {
        *browse = (*browse + 1) % 5;
    }
    // The signature comes after the four moves.
    let m = c.moves.get(*browse).unwrap_or(&c.signature);
    let slot_left = left + ARROW_WIDTH + GAP_TIGHT;
    let slot = Rect::new(
        slot_left,
        488.,
        right - ARROW_WIDTH - GAP_TIGHT - slot_left,
        84.,
    );
    move_card(ui, m, slot, None, Ui::hovered(slot));
    // The whole description at once, under a tag if this is the signature.
    let mut baseline = 592.;
    if *browse == 4 {
        chip(ui, "SIGNATURE", left, 582., TAG_SMALL, ACCENT);
        baseline += 30.;
    }
    let lines = ui.wrapped_lines(&m.description, &ui.menu_font, right - left, TEXT);
    prose(ui, &lines, left, baseline);
    pressed
}

/// The badge between the two halves.
pub fn versus(ui: &Ui) {
    crate::kit::versus(ui, 550., 408., 32);
}

/// Who an offline selection is for.
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    TwoPlayers,
    /// The player picks the computer's fighter too.
    Computer,
    /// The player picks only their own.
    Gauntlet,
}

pub struct Selection {
    pub mode: Mode,
    pub selected: [usize; 2],
    confirmed: [bool; 2],
    previewed: [bool; 2],
    /// Which of its fighter's moves each panel is showing.
    moves: [usize; 2],
}

impl Selection {
    /// How many fighters are to be chosen.
    fn seats(&self) -> usize {
        if self.mode == Mode::Gauntlet { 1 } else { 2 }
    }

    /// Whether anyone is still choosing.
    pub fn choosing(&self) -> bool {
        !self.confirmed[self.seats() - 1]
    }

    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            selected: [0, 1],
            confirmed: [false; 2],
            previewed: [false; 2],
            moves: Default::default(),
        }
    }

    /// Offline character select. Returns whether the battle should start. `best` is
    /// the longest gauntlet streak so far, and whose it was.
    pub fn draw(
        &mut self,
        ui: &Ui,
        roster: &[Character],
        age: f64,
        best: Option<&(usize, String)>,
    ) -> bool {
        let seats = self.seats();
        let player = usize::from(self.confirmed[0] && seats == 2);
        for index in &mut self.selected {
            *index = (*index).min(roster.len() - 1);
        }
        // Enter first shows a fighter; only a later press, on its button, readies it.
        let shown = self.previewed;
        if self.choosing() {
            if let Some(index) = navigation(self.selected[player], roster.len()) {
                self.selected[player] = index;
                self.previewed[player] = true;
            }
            if is_key_pressed(KeyCode::Enter) && !self.previewed[player] {
                self.previewed[player] = true;
                sound::play(Sfx::Blip);
            }
        }
        let ready = !self.choosing();
        let (titles, owners) = match self.mode {
            Mode::TwoPlayers => (
                [
                    "Player 1: choose your fighter",
                    "Player 2: choose your fighter",
                ],
                ["P1", "P2"],
            ),
            Mode::Computer => (
                ["Choose your fighter", "Choose the computer's fighter"],
                ["You", "CPU"],
            ),
            Mode::Gauntlet => (["Choose your gauntlet fighter", ""], ["You", ""]),
        };
        if !ready {
            title(ui, titles[player], TEAM[player]);
        }
        let picked = std::array::from_fn(|p| self.previewed[p].then_some(self.selected[p]));
        let second_tag = if self.mode == Mode::Computer {
            "CPU"
        } else {
            "P2"
        };
        if let Some(i) = grid(ui, roster, picked, second_tag, !ready, age) {
            if self.previewed[player] && self.selected[player] == i {
                self.confirmed[player] = true;
            } else {
                self.selected[player] = i;
                self.previewed[player] = true;
            }
        }
        for (p, owner) in owners.into_iter().take(seats).enumerate() {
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
        if self.mode == Mode::Gauntlet {
            gauntlet_rules(ui, roster.len() - 1, best);
        }
        versus(ui);
        if ui.button(
            Rect::new(MARGIN, BOTTOM_ROW, 320., CONTROL),
            "Reset",
            false,
            true,
            Some(KeyCode::F),
        ) {
            *self = Self::new(self.mode);
        }
        let start = Rect::new(W - MARGIN - 400., BOTTOM_ROW, 400., CONTROL);
        let label = if self.mode == Mode::Gauntlet {
            "Start Gauntlet"
        } else {
            "Start Battle"
        };
        if ready {
            color_button(ui, start, label, HEAL, Some(KeyCode::Space))
        } else {
            ui.button(start, label, false, false, Some(KeyCode::Space))
        }
    }
}

/// What the gauntlet asks, where the second fighter's panel would be.
fn gauntlet_rules(ui: &Ui, fights: usize, best: Option<&(usize, String)>) {
    let rect = Rect::new(W - MARGIN - PANEL_WIDTH, PANEL_Y, PANEL_WIDTH, PANEL_HEIGHT);
    section(ui, rect, "Gauntlet", &STAR, TEAM[1]);
    let text = format!(
        "Beat {fights} fighters in a row. Your health carries over, and half of your full \
         health comes back after each win. Opponents start weak and get sharper."
    );
    let lines = ui.wrapped_lines(&text, &ui.menu_font, rect.w - 2. * INSET, TEXT);
    prose(ui, &lines, rect.x + INSET, rect.y + PANEL_TOP + 11.);
    let centre = rect.x + rect.w / 2.;
    banner(ui, "Best Streak", centre, rect.y + 270., TEXT_LARGE, ACCENT);
    let record = best.map_or_else(
        || "None yet".into(),
        |(wins, name)| format!("{wins} with {name}"),
    );
    banner(ui, &record, centre, rect.y + 330., TEXT_LARGE, CREAM);
}
