//! The guidebook: the rules in short pages, marked with the same icons and tags the
//! battle shows. The numbers here follow battle.rs.

use crate::kit::{self, Icon, chip, icon, lettering};
use crate::sound::{self, Sfx};
use crate::theme::*;
use crate::{Ui, W, touch};
use macroquad::prelude::*;

/// What a line is about, drawn at its left.
enum Mark {
    Tag(&'static str, Color),
    Symbol(&'static Icon, Color),
}
use Mark::{Symbol, Tag};

const PAGES: [&str; 5] = ["Basics", "Guard", "Moves", "Status", "Controls"];
/// Where a line's words start, from its mark's left edge.
const MARK_WIDTH: f32 = 160.;
/// The narrow face at [`TEXT_LARGE`]: how tall its capitals are, and its line pitch.
const CAPITALS: f32 = 17.;
const PITCH: f32 = 26.;

fn lines(page: usize) -> Vec<(Mark, &'static str)> {
    match page {
        0 => vec![
            (
                Tag("TURNS", ACCENT),
                "Two fighters take turns. On yours, use one of your four moves or guard. Knock the other one down to 0 HP to win.",
            ),
            (Tag("HP", HEAL), "Health. Run out and you are knocked out."),
            (Tag("ATK", ATTACK), "How hard your moves hit."),
            (
                Tag("DEF", DEFENCE),
                "How much of the other side's hit you shrug off.",
            ),
            (
                Tag("STAGES", BOOST),
                "Moves raise and lower ATK and DEF in stages, from -6 to +6: anywhere from 40% to 160% of normal.",
            ),
            (
                Tag("CRIT", ACCENT),
                "Now and then (1 in 99) a hit lands twice as hard.",
            ),
        ],
        1 => vec![
            (
                Symbol(&kit::SHIELD, DEFENCE),
                "Guard halves the next hit on you and stops it making you flinch. It lasts until your turn comes round.",
            ),
            (Tag("WAIT", EDGE), "You cannot guard two turns in a row."),
            (
                Tag("TRUE", ATTACK),
                "True damage goes straight through a guard. So do stat drops and most special effects.",
            ),
            (
                Tag("HYPE", ACCENT),
                "The bar under your health. Every move adds a little, damage dealt and taken adds more, and guarding adds a bit.",
            ),
            (
                Symbol(&kit::STAR, ACCENT),
                "A full bar turns your fourth move into your signature. Using it empties the bar, hit or miss.",
            ),
            (
                Tag("P2", CORAL),
                "Player 2 moves second, so starts with a quarter of a bar.",
            ),
        ],
        2 => vec![
            (
                Symbol(&kit::SWORD, ATTACK),
                "An attack. PWR is how strong it is.",
            ),
            (
                Symbol(&kit::HEART, HEAL),
                "Heals. HEAL is a share of your full health.",
            ),
            (Symbol(&kit::ARROW_UP, BOOST), "Raises your own stats."),
            (
                Symbol(&kit::ARROW_DOWN, WEAKEN),
                "Lowers the other side's stats, or unsettles them.",
            ),
            (
                Symbol(&kit::DICE, WEAKEN),
                "Random: it could go a few different ways.",
            ),
            (
                Symbol(&kit::STAR, ACCENT),
                "A signature with a rule of its own. Read it on the fighter select screen.",
            ),
            (
                Tag("HIT 70%", BOOST),
                "Lands only that often. No tag means it always lands.",
            ),
            (
                Tag("RECOIL 10%", BAD),
                "Costs you that share of your full health.",
            ),
        ],
        3 => vec![
            (Tag("FLINCH", WEAKEN), "Loses the next turn."),
            (
                Tag("RECHARGE", BOOST),
                "Resting after a big move: loses the next turn.",
            ),
            (
                Tag("CHARGING", ACCENT),
                "A signature is on its way. It lands on its own next turn.",
            ),
            (
                Tag("CONFUSED", WEAKEN),
                "The next moves are picked at random, whatever you press.",
            ),
            (
                Tag("POISON", POISON),
                "Takes 30 damage after each of the next few turns. It does not stack, and a guard does not stop it.",
            ),
            (Tag("NEXT x2", HEAL), "The next attack does double damage."),
            (
                Tag("SURE CRIT", HEAL),
                "The next two moves cannot miss and hit twice as hard.",
            ),
        ],
        _ if touch() => vec![
            (Tag("TAP", ACCENT), "Choose a fighter, a move or a button."),
            (
                Tag("HOLD", ACCENT),
                "Rest a finger on a move to read what it does.",
            ),
            (Tag("PAUSE", EDGE), "The button under the turn counter."),
        ],
        _ => vec![
            (
                Tag("1 - 4", ACCENT),
                "Use a move, or click it. Point at a move to read it.",
            ),
            (Tag("5", DEFENCE), "Guard."),
            (Tag("SPACE", EDGE), "Move the battle text along."),
            (Tag("ESC", EDGE), "Pause, or go back."),
            (
                Tag("A / D  J / L", EDGE),
                "On fighter select, read through each player's moves.",
            ),
        ],
    }
}

pub fn guide(ui: &Ui, page: &mut usize) {
    let panel = Rect::new((W - 900.) / 2., 32., 900., 676.);
    kit::section(ui, panel, "Guide", &kit::BOOK, BOOST);

    let left = panel.x + INSET;
    let width = panel.w - 2. * INSET;
    let tab = (width - (PAGES.len() - 1) as f32 * GAP) / PAGES.len() as f32;
    for (i, name) in PAGES.iter().enumerate() {
        let slot = Rect::new(
            left + i as f32 * (tab + GAP),
            panel.y + PANEL_TOP,
            tab,
            CONTROL,
        );
        if ui.button(slot, name, *page == i, true, None) {
            *page = i;
        }
    }
    let step = if is_key_pressed(KeyCode::Right) {
        1
    } else if is_key_pressed(KeyCode::Left) {
        PAGES.len() - 1
    } else {
        0
    };
    if step != 0 {
        *page = (*page + step) % PAGES.len();
        sound::play(Sfx::Blip);
    }

    let mut y = panel.y + PANEL_TOP + CONTROL + GROUP_GAP;
    for (mark, text) in lines(*page) {
        let height = match mark {
            Tag(label, color) => {
                chip(ui, label, left, y, TEXT, color);
                25.
            }
            Symbol(symbol, color) => {
                draw_rectangle(left, y, 37., 37., color);
                icon(symbol, left + 7., y + 8., 3., INK);
                icon(symbol, left + 5., y + 5., 3., CREAM);
                37.
            }
        };
        let words = ui.wrapped_lines(text, &ui.menu_font, width - MARK_WIDTH, TEXT_LARGE);
        // One line sits level with its mark.
        let block = CAPITALS + (words.len() - 1) as f32 * PITCH;
        let first = y + (height - block).max(0.) / 2. + CAPITALS;
        for (row, line) in words.iter().enumerate() {
            draw_text_ex(
                line,
                left + MARK_WIDTH,
                (first + row as f32 * PITCH).round(),
                lettering(&ui.menu_font, TEXT_LARGE, CREAM),
            );
        }
        y += height.max(block) + MARGIN;
    }
}
