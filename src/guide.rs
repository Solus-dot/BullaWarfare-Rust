//! The guidebook: the rules in short pages, one card a rule, marked with the same icons
//! and tags the battle shows. The numbers here follow battle.rs.

use crate::kit::{self, Icon, icon, lettering};
use crate::sound::{self, Sfx};
use crate::theme::*;
use crate::{Ui, W, touch};
use macroquad::prelude::*;

/// What a card is about, shown on its block of colour.
enum Mark {
    Tag(&'static str, Color),
    Symbol(&'static Icon, Color),
}
use Mark::{Symbol, Tag};

const PAGES: usize = 7;
/// The coloured block on a card's left.
const MARK_WIDTH: f32 = 144.;
/// The narrow face at [`TEXT_LARGE`]: how tall its capitals are, and its line pitch.
const CAPITALS: f32 = 17.;
const PITCH: f32 = 24.;

fn cards(page: usize) -> Vec<(Mark, &'static str)> {
    match page {
        0 => vec![
            (Tag("GOAL", ACCENT), "Knock the other fighter down to 0 HP."),
            (
                Tag("TURNS", ACCENT),
                "Take turns. Use one of your four moves, or guard.",
            ),
            (Tag("HP", HEAL), "Health. At 0 you are knocked out."),
            (Tag("ATK", ATTACK), "How hard your moves hit."),
            (Tag("DEF", DEFENCE), "How much of each hit you shrug off."),
            (
                Tag("STAGES", BOOST),
                "Moves raise and lower ATK and DEF from -6 to +6: 40% to 160% of normal.",
            ),
            (Tag("CRIT", ACCENT), "1 hit in 99 does double damage."),
        ],
        1 => vec![
            (
                Symbol(&kit::SHIELD, DEFENCE),
                "Guard halves the next hit and stops a flinch. It lasts until your next turn.",
            ),
            (Tag("WAIT", EDGE), "You cannot guard two turns in a row."),
            (
                Tag("TRUE", ATTACK),
                "True damage, stat drops and most special effects go through a guard.",
            ),
            (
                Tag("HYPE", BOOST),
                "The bar under your health. It fills as you move, hit and get hit.",
            ),
            (
                Symbol(&kit::STAR, BOOST),
                "A full bar turns your fourth move into your signature. Using it empties the bar.",
            ),
            (
                Tag("P2", CORAL),
                "Player 2 moves second, so starts with a quarter bar.",
            ),
        ],
        2 => vec![
            (
                Symbol(&kit::SWORD, ATTACK),
                "An attack. PWR is how strong it is.",
            ),
            (
                Symbol(&kit::HEART, HEAL),
                "Heals a share of your full health.",
            ),
            (Symbol(&kit::ARROW_UP, BOOST), "Raises your own stats."),
            (
                Symbol(&kit::ARROW_DOWN, WEAKEN),
                "Lowers their stats, or unsettles them.",
            ),
            (
                Symbol(&kit::DICE, WEAKEN),
                "Random: it can go a few different ways.",
            ),
            (
                Symbol(&kit::STAR, BOOST),
                "A signature with its own rule. Read it on fighter select.",
            ),
            (
                Tag("HIT 70%", BOOST),
                "Lands only that often. No tag means it always lands.",
            ),
            (
                Tag("RECOIL 10%", BAD),
                "Costs that share of your full HP. Locked if it would knock you out.",
            ),
        ],
        3 => vec![
            (Tag("FLINCH", WEAKEN), "Lose your next turn."),
            (
                Tag("RECHARGE", BOOST),
                "Resting after a big move: lose your next turn.",
            ),
            (
                Tag("CHARGING", ACCENT),
                "The signature lands by itself on your next turn.",
            ),
            (
                Tag("CONFUSED", WEAKEN),
                "Your next two moves are picked at random.",
            ),
            (
                Tag("POISON", POISON),
                "30 damage after each of your next turns. It never stacks. Guard is no help.",
            ),
            (Tag("NEXT x2", HEAL), "Your next attack does double damage."),
            (
                Tag("SURE CRIT", HEAL),
                "Your next two moves cannot miss and hit twice as hard.",
            ),
        ],
        4 => vec![
            (
                Tag("BLIND", WEAKEN),
                "Your next two attacks are much likelier to miss. Buffs and heals still work.",
            ),
            (
                Tag("DRAIN", HEAL),
                "Heals you by a share of the damage the move deals.",
            ),
            (
                Tag("CLEANSE", HEAL),
                "Clears your poison, blindness, confusion and lowered stats.",
            ),
            (
                Tag("STRIP", WEAKEN),
                "Takes away their raised stats, counter and next-attack boosts.",
            ),
            (
                Tag("COUNTER", BOOST),
                "The next hit you take sends half of it back.",
            ),
            (
                Tag("HYPE", BOOST),
                "Some moves fill your hype bar, or drain theirs.",
            ),
        ],
        5 => vec![
            (Tag("2 PLAYERS", MINT), "Share one screen and take turns."),
            (
                Tag("ONLINE", CORAL),
                "Make or join a room. After a fight, you can both ask for a rematch.",
            ),
            (
                Tag("COMPUTER", BOOST),
                "Pick your fighter, then the computer's.",
            ),
            (
                Tag("GAUNTLET", WEAKEN),
                "Beat everyone in a row. Health carries over and half returns after a win.",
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
                Tag("A D  J L", EDGE),
                "On fighter select, read through each side's moves.",
            ),
            (Tag("R", HEAL), "Rematch, once a fight is over."),
        ],
    }
}

/// One rule: its mark on a block of colour, then the words.
fn rule(ui: &Ui, rect: Rect, mark: Mark, text: &str) {
    let color = match mark {
        Tag(_, color) | Symbol(_, color) => color,
    };
    kit::frame(rect, color, NIGHT_LIGHT);
    draw_rectangle(rect.x, rect.y, MARK_WIDTH, rect.h, color);
    kit::shine(rect);
    match mark {
        Tag(label, _) => ui.centered(
            label,
            Rect::new(rect.x, rect.y, MARK_WIDTH, rect.h),
            &ui.menu_font,
            TEXT,
            if color == ACCENT || color == MINT || color == CORAL {
                INK
            } else {
                CREAM
            },
        ),
        Symbol(symbol, _) => {
            let at = vec2(
                rect.x + (MARK_WIDTH - 36.) / 2.,
                (rect.y + (rect.h - 36.) / 2.).round(),
            );
            icon(symbol, at.x + 3., at.y + 4., 4., INK);
            icon(symbol, at.x, at.y, 4., CREAM);
        }
    }
    let left = rect.x + MARK_WIDTH + INSET_TIGHT;
    let words = ui.wrapped_lines(
        text,
        &ui.menu_font,
        rect.right() - INSET_TIGHT - left,
        TEXT_LARGE,
    );
    let block = CAPITALS + (words.len() - 1) as f32 * PITCH;
    let first = rect.y + (rect.h - block) / 2. + CAPITALS;
    for (row, line) in words.iter().enumerate() {
        draw_text_ex(
            line,
            left,
            (first + row as f32 * PITCH).round(),
            lettering(&ui.menu_font, TEXT_LARGE, CREAM),
        );
    }
}

pub fn guide(ui: &Ui, page: &mut usize) {
    // Wide enough that seven tabs keep full-size lettering.
    let panel = Rect::new((W - 1056.) / 2., 32., 1056., 676.);
    kit::section(ui, panel, "Guide", &kit::BOOK, BOOST);

    let left = panel.x + INSET;
    let width = panel.w - 2. * INSET;
    let last = if touch() { "Touch" } else { "Keys" };
    let names = [
        "Basics", "Guard", "Moves", "Status", "Extras", "Modes", last,
    ];
    let tab = (width - (PAGES - 1) as f32 * GAP) / PAGES as f32;
    for (i, name) in names.into_iter().enumerate() {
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
        PAGES - 1
    } else {
        0
    };
    if step != 0 {
        *page = (*page + step) % PAGES;
        sound::play(Sfx::Blip);
    }

    // The cards share the page evenly, up to a comfortable height.
    let top = panel.y + PANEL_TOP + CONTROL + GAP;
    let rules = cards(*page);
    let count = rules.len() as f32;
    let room = panel.bottom() - INSET_TIGHT - top;
    let height = ((room - (count - 1.) * GAP_TIGHT) / count).min(72.).floor();
    for (i, (mark, text)) in rules.into_iter().enumerate() {
        let y = top + i as f32 * (height + GAP_TIGHT);
        rule(ui, Rect::new(left, y, width, height), mark, text);
    }
}
