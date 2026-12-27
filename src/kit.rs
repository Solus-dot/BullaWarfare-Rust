//! The look shared by the battle screen and the menus: its palette, cards, chips, icons
//! and bouncing bits.

use crate::sound::{self, Sfx};
use crate::{ACCENT, CORAL, CREAM, INK, MINT, Ui};
use bulla_warfare::battle::Move;
use macroquad::prelude::*;

/// One art pixel of a fighter, in screen pixels.
pub const PIXEL: f32 = 8.;
pub const TEAM: [Color; 2] = [MINT, CORAL];
pub const NIGHT: Color = Color::from_rgba(24, 33, 56, 255);
pub const NIGHT_LIGHT: Color = Color::from_rgba(43, 57, 90, 255);
pub const ATTACK: Color = Color::from_rgba(232, 88, 80, 255);
pub const HEAL: Color = Color::from_rgba(46, 170, 115, 255);
pub const BOOST: Color = Color::from_rgba(226, 150, 30, 255);
pub const WEAKEN: Color = Color::from_rgba(138, 102, 214, 255);
pub const GOOD: Color = Color::from_rgba(104, 232, 150, 255);
pub const BAD: Color = Color::from_rgba(255, 108, 108, 255);

pub type Icon = [&'static str; 9];
pub const SWORD: Icon = [
    "......###",
    ".....####",
    "....####.",
    ".#.####..",
    ".#####...",
    "..###....",
    ".#####...",
    "###..#...",
    "##.......",
];
pub const HEART: Icon = [
    ".........",
    ".##...##.",
    "####.####",
    "#########",
    "#########",
    ".#######.",
    "..#####..",
    "...###...",
    "....#....",
];
pub const ARROW_UP: Icon = [
    "....#....",
    "...###...",
    "..#####..",
    ".#######.",
    "#########",
    "...###...",
    "...###...",
    "...###...",
    "...###...",
];
pub const ARROW_DOWN: Icon = [
    "...###...",
    "...###...",
    "...###...",
    "...###...",
    "#########",
    ".#######.",
    "..#####..",
    "...###...",
    "....#....",
];
pub const DICE: Icon = [
    ".#######.",
    "#########",
    "##.###.##",
    "#########",
    "####.####",
    "#########",
    "##.###.##",
    "#########",
    ".#######.",
];

/// Moves a position onto the art's pixel grid.
pub fn snap(value: f32) -> f32 {
    (value / PIXEL).round() * PIXEL
}

/// An ellipse built from pixel rows.
pub fn pixel_ellipse(x: f32, y: f32, radius: Vec2, color: Color) {
    let rows = (radius.y / PIXEL) as i32;
    for row in -rows..rows {
        let top = row as f32 * PIXEL;
        let across = (top + PIXEL / 2.) / radius.y;
        let half = snap(radius.x * (1. - across * across).max(0.).sqrt());
        draw_rectangle(x - half, y + top, half * 2., PIXEL, color);
    }
}

/// A downward arrowhead seven blocks wide, `grow` pixels of outline around each row.
pub fn pixel_arrow(x: f32, y: f32, block: f32, grow: f32, color: Color) {
    for row in 0..4 {
        let width = (7 - row * 2) as f32 * block;
        draw_rectangle(
            x - width / 2. - grow,
            y + row as f32 * block - grow,
            width + grow * 2.,
            block + grow * 2.,
            color,
        );
    }
}

pub fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

pub fn fade(color: Color, alpha: f32) -> Color {
    Color::new(color.r, color.g, color.b, alpha)
}

/// Text with a hard drop shadow, centred on `x` with its baseline at `y`.
pub fn banner(ui: &Ui, text: &str, x: f32, y: f32, size: u16, color: Color) {
    // Whole multiples of the font's 8-pixel grid keep every block square.
    let size = ((f32::from(size) / 8.).round().max(1.) * 8.) as u16;
    let left = x - ui.body_width(text, size) / 2.;
    let depth = (f32::from(size) / 8.).max(2.);
    ui.body(text, left + depth, y + depth, size, fade(INK, color.a));
    ui.body(text, left, y, size, color);
}

/// A coloured tag. Returns its width.
pub fn chip(ui: &Ui, text: &str, x: f32, y: f32, size: u16, fill: Color) -> f32 {
    let width = chip_width(ui, text, size);
    let height = f32::from(size) + 9.;
    draw_rectangle(x, y + 3., width, height, INK);
    draw_rectangle(x, y, width, height, fill);
    draw_rectangle(x, y, width, 2., fade(WHITE, 0.35));
    ui.centered(
        text,
        Rect::new(x - 12., y, width + 24., height),
        &ui.menu_font,
        size,
        if fill == GOOD || fill == ACCENT || fill == MINT || fill == CORAL {
            INK
        } else {
            WHITE
        },
    );
    width
}

pub fn chip_width(ui: &Ui, text: &str, size: u16) -> f32 {
    (measure_text(text, Some(&ui.menu_font), size, 1.).width + 14.).round()
}

pub fn icon(rows: &Icon, x: f32, y: f32, pixel: f32, color: Color) {
    for (row, line) in rows.iter().enumerate() {
        for (column, cell) in line.bytes().enumerate() {
            if cell == b'#' {
                draw_rectangle(
                    x + column as f32 * pixel,
                    y + row as f32 * pixel,
                    pixel,
                    pixel,
                    color,
                );
            }
        }
    }
}

pub fn move_style(m: &Move) -> (Color, &'static Icon) {
    let random = !m.outcomes.is_empty();
    let (color, symbol) = if m.damaging {
        (ATTACK, &SWORD)
    } else if m.healing && (m.heal > 0 || random) {
        (HEAL, &HEART)
    } else if m.self_attack > 0 || m.self_defense > 0 {
        (BOOST, &ARROW_UP)
    } else {
        (WEAKEN, &ARROW_DOWN)
    };
    (color, if random { &DICE } else { symbol })
}

pub fn move_tags(m: &Move) -> Vec<(String, Color)> {
    let mut tags = Vec::new();
    let random = !m.outcomes.is_empty();
    if m.damaging {
        let powers = m.outcomes.iter().map(|o| o.damage);
        let (low, high) = (
            powers.clone().min().unwrap_or(m.damage),
            powers.max().unwrap_or(m.damage),
        );
        if low != high {
            tags.push((format!("PWR {low}-{high}"), ATTACK));
        } else if low > 0 {
            tags.push((format!("PWR {low}"), ATTACK));
        }
    }
    if m.true_damage > 0 {
        tags.push((format!("TRUE {}", m.true_damage), ATTACK));
    }
    if m.healing && m.heal > 0 {
        tags.push((format!("HEAL {}%", m.heal), HEAL));
    }
    if m.healing && m.opp_heal > 0 {
        tags.push((format!("FOE HEAL {}%", m.opp_heal), BAD));
    }
    if random {
        tags.push(("RANDOM".into(), WEAKEN));
    } else {
        if m.stat_change {
            // Raising your own stats or lowering the foe's is good for you.
            for (label, value, helps) in [
                ("ATK", m.self_attack, m.self_attack > 0),
                ("DEF", m.self_defense, m.self_defense > 0),
                ("FOE ATK", m.opp_attack, m.opp_attack < 0),
                ("FOE DEF", m.opp_defense, m.opp_defense < 0),
            ] {
                if value != 0 {
                    tags.push((format!("{label} {value:+}"), if helps { HEAL } else { BAD }));
                }
            }
        }
        if m.flinch > 0 {
            tags.push((format!("FLINCH {}%", m.flinch), WEAKEN));
        }
    }
    if m.accuracy < 100 {
        tags.push((format!("HIT {}%", m.accuracy), BOOST));
    }
    if m.recoil > 0. {
        tags.push((format!("RECOIL {:.0}%", m.recoil * 100.), BAD));
    }
    if m.recharge {
        tags.push(("RECHARGE".into(), BAD));
    }
    tags
}

pub const PLAY: Icon = [
    ".#.......",
    ".###.....",
    ".#####...",
    ".#######.",
    ".########",
    ".#######.",
    ".#####...",
    ".###.....",
    ".#.......",
];
pub const GEAR: Icon = [
    "...###...",
    ".#.###.#.",
    ".#######.",
    "###...###",
    "###...###",
    "###...###",
    ".#######.",
    ".#.###.#.",
    "...###...",
];
pub const STAR: Icon = [
    "....#....",
    "...###...",
    "...###...",
    "#########",
    ".#######.",
    "..#####..",
    "..#####..",
    ".###.###.",
    ".##...##.",
];
pub const GLOBE: Icon = [
    "..#####..",
    ".#..#..#.",
    "#...#...#",
    "#########",
    "#...#...#",
    "#########",
    "#...#...#",
    ".#..#..#.",
    "..#####..",
];
pub const DOOR: Icon = [
    "..#####..",
    "..#...#..",
    "..#...#..",
    "..#...#..",
    "..#..##..",
    "..#...#..",
    "..#...#..",
    "..#...#..",
    "#########",
];

/// How far something entering at `age` seconds has arrived, the `order`th in its group.
pub fn arrival(age: f64, order: usize) -> f32 {
    ease_out((age as f32 - order as f32 * 0.06) / 0.25)
}

/// A two-frame idle: 0, then `step` down, a few times a second.
pub fn idle(offset: usize, step: f32) -> f32 {
    if (get_time() * 2.4 + offset as f64 * 0.5) as u64 % 2 == 0 {
        0.
    } else {
        step
    }
}

/// The pad a fighter stands on, `width` wide (264 in battle), with its floor at `floor`.
pub fn platform(ui: &Ui, centre: f32, floor: f32, width: f32) {
    let scale = width / 264.;
    ui.image(
        "assets/ui/BattleScene/BattleStation.png",
        Rect::new(centre - width / 2., floor - 40. * scale, width, 81. * scale),
        false,
        WHITE,
    );
}

/// A card's frame: shadowed, edged in `edge`, night inside. Under the pointer it lifts
/// and turns gold. Returns where it was drawn.
pub fn card(slot: Rect, edge: Color, hovered: bool) -> Rect {
    let lift = if hovered && is_mouse_button_down(MouseButton::Left) {
        3.
    } else if hovered {
        -5.
    } else {
        0.
    };
    let rect = Rect::new(slot.x, slot.y + lift, slot.w, slot.h);
    draw_rectangle(slot.x + 5., slot.y + 7., slot.w, slot.h, INK);
    let edge = if hovered { ACCENT } else { edge };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, edge);
    let fill = if hovered { NIGHT_LIGHT } else { NIGHT };
    draw_rectangle(rect.x + 4., rect.y + 4., rect.w - 8., rect.h - 8., fill);
    rect
}

/// A sunken field: a dark slot edged in `edge`.
pub fn well(rect: Rect, edge: Color) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, edge);
    draw_rectangle(rect.x + 3., rect.y + 3., rect.w - 6., rect.h - 6., INK);
}

/// A titled panel: a card edged in `color`, under a band of it with an icon and `title`.
pub fn section(ui: &Ui, rect: Rect, title: &str, symbol: &Icon, color: Color) {
    card(rect, color, false);
    draw_rectangle(rect.x + 4., rect.y + 4., rect.w - 8., 52., color);
    draw_rectangle(rect.x + 4., rect.y + 4., rect.w - 8., 3., fade(WHITE, 0.2));
    icon(symbol, rect.x + 21., rect.y + 16., 4., INK);
    icon(symbol, rect.x + 18., rect.y + 12., 4., CREAM);
    banner(ui, title, rect.x + rect.w / 2., rect.y + 41., 24, CREAM);
}

/// A card's coloured icon block on the left, `width` wide, its icon hopping on hover.
fn icon_block(rect: Rect, width: f32, symbol: &Icon, color: Color, hovered: bool) {
    draw_rectangle(rect.x + 4., rect.y + 4., width, rect.h - 8., color);
    draw_rectangle(rect.x + 4., rect.y + 4., rect.w - 8., 3., fade(WHITE, 0.2));
    let pixel = ((width - 12.) / 9.).floor().min(6.);
    let bounce = if hovered {
        (get_time() as f32 * 11.).sin() * 4.
    } else {
        0.
    };
    let at = vec2(
        rect.x + 4. + (width - 9. * pixel) / 2.,
        rect.y + (rect.h - 9. * pixel) / 2. + bounce,
    );
    icon(symbol, at.x + 3., at.y + 4., pixel, INK);
    icon(symbol, at.x, at.y, pixel, CREAM);
}

/// A move as the battle shows it: kind, name and effects. Without a number key it is the
/// smaller card of character select. Text is one size for every move on each, chosen so
/// that the longest name and row of effects fit.
pub fn move_card(ui: &Ui, m: &Move, slot: Rect, number: Option<&str>, hovered: bool) {
    let (color, symbol) = move_style(m);
    let rect = card(slot, color, hovered);
    let (block, name_size, tag_size) = if number.is_some() {
        (70., 24, 16)
    } else {
        (56., 16, 12)
    };
    icon_block(rect, block, symbol, color, hovered);

    let left = rect.x + block + 14.;
    ui.body(
        &m.name,
        left,
        rect.y + 29. + f32::from(name_size) * 0.44,
        name_size,
        CREAM,
    );
    if let Some(number) = number {
        ui.keycap(number, rect.right() - 40., rect.y + 52., 28., true);
    }
    let mut x = left;
    for (text, color) in &move_tags(m) {
        x += chip(ui, text, x, rect.y + 52., tag_size, *color) + 7.;
    }
}

/// A main-menu entry. Returns whether it was chosen.
pub fn menu_card(
    ui: &Ui,
    slot: Rect,
    label: &str,
    symbol: &Icon,
    color: Color,
    key: KeyCode,
) -> bool {
    let hovered = Ui::hovered(slot);
    let rect = card(slot, color, hovered);
    let block = rect.h - 8.;
    icon_block(rect, block, symbol, color, hovered);
    let name = crate::key_name(key);
    let cap = ui.keycap_width(name, 24.);
    let cap_x = rect.right() - cap - 12.;
    ui.keycap(name, cap_x, rect.y + (rect.h - 24.) / 2., 24., true);
    let left = rect.x + block + 14.;
    let largest = if rect.h >= 80. { 32 } else { 24 };
    let size = ui.body_size(label, cap_x - left - 6., largest);
    ui.body(
        label,
        left,
        rect.y + (rect.h + f32::from(size) * 0.875) / 2.,
        size,
        CREAM,
    );
    let chosen = (hovered && is_mouse_button_pressed(MouseButton::Left)) || is_key_pressed(key);
    if chosen {
        sound::play(Sfx::Click);
    }
    chosen
}

/// The main action of a screen: a solid coloured card that pulses while it can be pressed.
pub fn color_button(ui: &Ui, slot: Rect, label: &str, color: Color, key: Option<KeyCode>) -> bool {
    let hovered = Ui::hovered(slot);
    let pulse = 0.35 + 0.65 * (get_time() as f32 * 4.).sin().abs();
    draw_rectangle(
        slot.x - 4.,
        slot.y - 4.,
        slot.w + 8.,
        slot.h + 8.,
        fade(ACCENT, pulse),
    );
    let rect = card(slot, color, hovered);
    draw_rectangle(rect.x + 4., rect.y + 4., rect.w - 8., rect.h - 8., color);
    draw_rectangle(rect.x + 4., rect.y + 4., rect.w - 8., 3., fade(WHITE, 0.35));
    let text = if color == MINT || color == CORAL || color == ACCENT {
        INK
    } else {
        CREAM
    };
    ui.labelled(key, label, rect, 16, text, true);
    let pressed =
        (hovered && is_mouse_button_pressed(MouseButton::Left)) || key.is_some_and(is_key_pressed);
    if pressed {
        sound::play(Sfx::Click);
    }
    pressed
}

/// A screen's main action: the coloured card while it can be pressed, a dull one otherwise.
pub fn action(
    ui: &Ui,
    slot: Rect,
    label: &str,
    color: Color,
    enabled: bool,
    key: Option<KeyCode>,
) -> bool {
    if enabled {
        color_button(ui, slot, label, color, key)
    } else {
        ui.button(slot, label, false, false, key)
    }
}

/// One block of the VS emblem's and the turn ribbon's pixel art.
const BLOCK: f32 = 4.;

/// Lettering ringed in ink one font pixel wide, from its left edge and baseline.
fn struck(ui: &Ui, text: &str, x: f32, y: f32, size: u16, color: Color) {
    let pixel = f32::from(size) / 8.;
    for dx in [-pixel, 0., pixel] {
        for dy in [-pixel, 0., pixel] {
            ui.body(text, x + dx, y + dy, size, INK);
        }
    }
    ui.body(text, x, y, size, color);
}

/// The small VS between two cards: each letter in its side's colour, V high and S low.
pub fn versus(ui: &Ui, x: f32, y: f32) {
    struck(ui, "V", x - 30., y + 10., 32, TEAM[0]);
    struck(ui, "S", x + 2., y + 22., 32, TEAM[1]);
}

/// The battle's VS emblem, built block by block: a gold-rimmed diamond cut by a slash
/// into the two sides' colours, with chunky letters struck across it.
pub fn emblem(ui: &Ui, x: f32, y: f32) {
    // The block at the diamond's centre. Everything else counts from it.
    let (left, top) = (x - BLOCK / 2., y - BLOCK / 2.);
    // One row of blocks, from column `from` to column `to` inclusive.
    let run = |from: i32, to: i32, row: i32, color: Color| {
        draw_rectangle(
            left + from as f32 * BLOCK,
            top + row as f32 * BLOCK,
            (to - from + 1) as f32 * BLOCK,
            BLOCK,
            color,
        );
    };
    // Shadow, outline, gold rim and inner line, each drawn over the last.
    for (radius, shift, color) in [
        (14, 1, fade(INK, 0.6)),
        (14, 0, INK),
        (13, 0, ACCENT),
        (11, 0, INK),
    ] {
        for row in -radius..=radius {
            let half: i32 = radius - i32::abs(row);
            run(shift - half, shift + half, row + shift, color);
        }
    }
    // Upper left is one side's colour, lower right the other's.
    for row in -9..=9 {
        let half: i32 = 9 - i32::abs(row);
        let cut = (-row).clamp(-half, half + 1);
        run(-half, cut - 1, row, HEAL);
        run(cut, half, row, ATTACK);
    }
    // The slash runs on past the rim.
    for column in -9..=9 {
        run(column - 2, column + 1, -column, INK);
        run(column - 1, column, -column, CREAM);
    }
    // V sits high and S low, as fighting games strike them. At this size one pixel of
    // the font is one block.
    for (letter, column, row) in [("V", -8, 3), ("S", 2, 7)] {
        let left = left + column as f32 * BLOCK;
        struck(ui, letter, left, top + row as f32 * BLOCK, 32, ACCENT);
    }
}

/// A gold ribbon with notched ends folded behind it, `y` at its top.
pub fn ribbon(ui: &Ui, text: &str, x: f32, y: f32) {
    let text_width = ui.body_width(text, 16);
    let width = text_width + 24.;
    let edge = width / 2.;
    // Each tail is eight rows of blocks, stepping in to a notch at its outer end.
    for (shift, color) in [(BLOCK, fade(INK, 0.6)), (0., BOOST)] {
        for row in 0..8 {
            let from = edge - 2. * BLOCK;
            let to = edge + (6 - row.min(7 - row)) as f32 * BLOCK;
            let top = y + (row + 2) as f32 * BLOCK + shift;
            draw_rectangle(x + from + shift, top, to - from, BLOCK, color);
            draw_rectangle(x - to + shift, top, to - from, BLOCK, color);
        }
    }
    let left = x - edge;
    draw_rectangle(left + BLOCK, y + BLOCK, width, 32., fade(INK, 0.6));
    draw_rectangle(left, y, width, 32., INK);
    draw_rectangle(left + BLOCK, y + BLOCK, width - 2. * BLOCK, 24., ACCENT);
    draw_rectangle(
        left + BLOCK,
        y + BLOCK,
        width - 2. * BLOCK,
        BLOCK,
        fade(WHITE, 0.5),
    );
    ui.body(text, x - text_width / 2., y + 24., 16, INK);
}
