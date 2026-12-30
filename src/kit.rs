//! The pieces shared by the battle screen and the menus: cards, chips, icons and bouncing
//! bits. Their colours and measures come from [`crate::theme`].

use crate::sound::{self, Sfx};
use crate::theme::*;
use crate::{Ui, W};
use bulla_warfare::battle::{Move, Special};
use macroquad::prelude::*;

/// One art pixel of a fighter, in screen pixels.
pub const PIXEL: f32 = 8.;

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
pub const SHIELD: Icon = [
    "#########",
    "#####...#",
    "#####...#",
    "#####...#",
    "#####...#",
    ".####..#.",
    "..###.#..",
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

/// How to ask macroquad for letters `size` tall in the game's own units.
///
/// Left alone it makes them again as many times larger as the screen is dense. On a phone
/// that outgrows the largest sheet its graphics chip can hold, and text turns into black
/// boxes. So ask for them at about `size`, and let them be drawn up to the screen.
pub fn lettering(font: &Font, size: u16, color: Color) -> TextParams<'_> {
    let dpi = screen_dpi_scale();
    let small = (f32::from(size) / dpi).ceil();
    TextParams {
        font: Some(font),
        font_size: small as u16,
        // Macroquad rounds up to a whole size; the scale takes that back off.
        font_scale: f32::from(size) * dpi / (small * dpi).ceil(),
        color,
        ..Default::default()
    }
}

/// What `text` in `lettering` measures.
pub fn measure(text: &str, font: &Font, size: u16) -> TextDimensions {
    let params = lettering(font, size, WHITE);
    measure_text(text, params.font, params.font_size, params.font_scale)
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
    draw_rectangle(x, y + BORDER, width, height, INK);
    draw_rectangle(x, y, width, height, fill);
    draw_rectangle(x, y, width, BEVEL_TAG, SHINE);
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
    (measure(text, &ui.menu_font, size).width + 14.).round()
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
    let (color, symbol) = if m.signature {
        (ACCENT, &STAR)
    } else if m.damaging() {
        (ATTACK, &SWORD)
    } else if m.heal > 0 || m.outcomes.iter().any(|o| o.heal > 0) {
        (HEAL, &HEART)
    } else if m.self_attack > 0 || m.self_defense > 0 || m.special == Some(Special::Bhains) {
        (BOOST, &ARROW_UP)
    } else {
        (WEAKEN, &ARROW_DOWN)
    };
    (color, if random { &DICE } else { symbol })
}

pub fn move_tags(m: &Move) -> Vec<(String, Color)> {
    let mut tags = Vec::new();
    let random = !m.outcomes.is_empty();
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
    if m.true_damage > 0 {
        tags.push((format!("TRUE {}", m.true_damage), ATTACK));
    }
    if m.heal > 0 {
        tags.push((format!("HEAL {}%", m.heal), HEAL));
    }
    if m.opp_heal > 0 {
        tags.push((format!("FOE HEAL {}%", m.opp_heal), BAD));
    }
    if random {
        tags.push(("RANDOM".into(), WEAKEN));
    } else {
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
    if m.poison > 0 {
        tags.push((format!("POISON x{}", m.poison), POISON));
    }
    if m.blind > 0 {
        tags.push((format!("BLIND x{}", m.blind), WEAKEN));
    }
    if m.drain > 0 {
        tags.push((format!("DRAIN {}%", m.drain), HEAL));
    }
    if m.cleanse {
        tags.push(("CLEANSE".into(), HEAL));
    }
    if m.strip {
        tags.push(("STRIP BOOSTS".into(), WEAKEN));
    }
    if m.hype > 0 {
        tags.push((format!("HYPE +{}", m.hype), HEAL));
    }
    if m.opp_hype > 0 {
        tags.push((format!("FOE HYPE -{}", m.opp_hype), WEAKEN));
    }
    if m.counter {
        tags.push(("COUNTER".into(), BOOST));
    }
    if let Some(special) = m.special {
        let text = match special {
            Special::Confuse => "FOE RANDOM x2",
            Special::Vest => "STEAL BOOSTS",
            Special::Copy => "COPY",
            Special::Bhains => "NEXT x2",
            Special::Charge => "1 TURN CHARGE",
            Special::Summit => "UNTOUCHABLE",
            Special::Volley => "3 SHOTS",
            Special::TenPointer => "SURE CRIT x2",
            Special::AllIn => "COIN TOSS",
            Special::Comeback => "LOW HP = MORE",
        };
        tags.push((text.into(), BOOST));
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
pub const BOOK: Icon = [
    ".........",
    "###...###",
    "####.####",
    "####.####",
    "####.####",
    "####.####",
    "####.####",
    ".###.###.",
    "....#....",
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

/// The shadow every raised thing casts.
pub fn shadow(rect: Rect) {
    draw_rectangle(rect.x + SHADOW.x, rect.y + SHADOW.y, rect.w, rect.h, INK);
}

/// A surface's border and face.
pub fn frame(rect: Rect, edge: Color, fill: Color) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, edge);
    let inner = inside(rect);
    draw_rectangle(inner.x, inner.y, inner.w, inner.h, fill);
}

/// What a surface's border encloses.
pub fn inside(rect: Rect) -> Rect {
    Rect::new(
        rect.x + BORDER,
        rect.y + BORDER,
        rect.w - 2. * BORDER,
        rect.h - 2. * BORDER,
    )
}

/// The lit top edge of a surface, inside its border.
pub fn shine(rect: Rect) {
    draw_rectangle(
        rect.x + BORDER,
        rect.y + BORDER,
        rect.w - 2. * BORDER,
        BEVEL,
        SHINE,
    );
}

/// The gold ring around whatever wants pressing.
pub fn glow(rect: Rect, alpha: f32) {
    draw_rectangle(
        rect.x - BORDER,
        rect.y - BORDER,
        rect.w + 2. * BORDER,
        rect.h + 2. * BORDER,
        fade(ACCENT, alpha),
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
    shadow(slot);
    let edge = if hovered { ACCENT } else { edge };
    let fill = if hovered { NIGHT_LIGHT } else { NIGHT };
    frame(rect, edge, fill);
    rect
}

/// A sunken field: a dark slot edged in `edge`.
pub fn well(rect: Rect, edge: Color) {
    frame(rect, edge, INK);
}

/// A titled panel: a card edged in `color`, under a band of it with an icon and `title`.
pub fn section(ui: &Ui, rect: Rect, title: &str, symbol: &Icon, color: Color) {
    card(rect, color, false);
    draw_rectangle(
        rect.x + BORDER,
        rect.y + BORDER,
        rect.w - 2. * BORDER,
        TITLE_BAND,
        color,
    );
    shine(rect);
    icon(symbol, rect.x + INSET + 3., rect.y + 16., 4., INK);
    icon(symbol, rect.x + INSET, rect.y + 12., 4., CREAM);
    banner(
        ui,
        title,
        rect.x + rect.w / 2.,
        rect.y + 41.,
        TEXT_LARGE,
        CREAM,
    );
}

/// The tab that names what is happening: centred on the screen, `y` at its top.
pub fn label_bar(ui: &Ui, text: &str, y: f32, color: Color) {
    let width = ui.body_width(text, TEXT) + 48.;
    let rect = Rect::new((W - width) / 2., y, width, CONTROL_SMALL);
    shadow(rect);
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, color);
    ui.body_centered(text, rect, TEXT, INK);
}

/// Running copy, such as a move's description, in the narrow face so the longest fits.
/// `y` is the first baseline.
pub fn prose(ui: &Ui, lines: &[String], x: f32, y: f32) {
    for (row, line) in lines.iter().enumerate() {
        draw_text_ex(
            line,
            x.round(),
            (y + row as f32 * PROSE_LINE).round(),
            lettering(&ui.menu_font, TEXT, CREAM),
        );
    }
}

/// A card's coloured icon block on the left, `width` wide, its icon hopping on hover.
fn icon_block(rect: Rect, width: f32, symbol: &Icon, color: Color, hovered: bool) {
    draw_rectangle(
        rect.x + BORDER,
        rect.y + BORDER,
        width,
        rect.h - 2. * BORDER,
        color,
    );
    shine(rect);
    let pixel = ((width - 12.) / 9.).floor().min(6.);
    let bounce = if hovered {
        (get_time() as f32 * 11.).sin() * 4.
    } else {
        0.
    };
    let at = vec2(
        rect.x + BORDER + (width - 9. * pixel) / 2.,
        rect.y + (rect.h - 9. * pixel) / 2. + bounce,
    );
    icon(symbol, at.x + 3., at.y + 4., pixel, INK);
    icon(symbol, at.x, at.y, pixel, CREAM);
}

/// A move as the battle shows it: kind, name and effects. Without a number key it is the
/// smaller card of character select. A name or row of effects too long for its card is
/// set smaller.
pub fn move_card(ui: &Ui, m: &Move, slot: Rect, number: Option<&str>, hovered: bool) {
    let (color, symbol) = move_style(m);
    let rect = card(slot, color, hovered);
    let (block, name_size, tag_size) = if number.is_some() {
        (70., TEXT_LARGE, TEXT)
    } else {
        (56., TEXT, TAG_SMALL)
    };
    icon_block(rect, block, symbol, color, hovered);

    let left = rect.x + BORDER + block + GAP;
    let width = rect.right() - left - INSET_TIGHT;
    let baseline = |size: u16| rect.y + 29. + f32::from(size) * 0.44;
    match m.name.rsplit_once(' ') {
        // A name too long even at the middle size takes two lines, not tiny letters.
        Some((first, last)) if ui.body_width(&m.name, TEXT) > width => {
            ui.body(first, left, baseline(TEXT) - 10., TEXT, CREAM);
            ui.body(last, left, baseline(TEXT) + 10., TEXT, CREAM);
        }
        _ => {
            let size = ui.body_size(&m.name, width, name_size);
            ui.body(&m.name, left, baseline(name_size), size, CREAM);
        }
    }
    if let Some(number) = number {
        ui.keycap(
            number,
            rect.right() - INSET_TIGHT - 28.,
            rect.y + 52.,
            28.,
            true,
        );
    }
    let tags = move_tags(m);
    // The number key shares the tags' row.
    let key = if number.is_some() && !crate::touch() {
        28. + GAP_TIGHT
    } else {
        0.
    };
    let row: f32 = tags
        .iter()
        .map(|(text, _)| chip_width(ui, text, tag_size) + GAP_TIGHT)
        .sum();
    let tag_size = if row - GAP_TIGHT > width - key {
        TAG_SMALL
    } else {
        tag_size
    };
    let mut x = left;
    for (text, color) in &tags {
        x += chip(ui, text, x, rect.y + 52., tag_size, *color) + GAP_TIGHT;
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
    let block = rect.h - 2. * BORDER;
    icon_block(rect, block, symbol, color, hovered);
    let name = crate::key_name(key);
    let cap = ui.keycap_width(name, 24.);
    let cap_x = rect.right() - cap - INSET_TIGHT;
    ui.keycap(name, cap_x, rect.y + (rect.h - 24.) / 2., 24., true);
    let left = rect.x + BORDER + block + GAP;
    let largest = if rect.h >= 80. { 32 } else { TEXT_LARGE };
    let size = ui.body_size(label, cap_x - left - GAP_TIGHT, largest);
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
    glow(slot, pulse);
    let rect = card(slot, color, hovered);
    let face = inside(rect);
    draw_rectangle(face.x, face.y, face.w, face.h, color);
    shine(rect);
    let text = if color == MINT || color == CORAL || color == ACCENT {
        INK
    } else {
        CREAM
    };
    ui.labelled(key, label, rect, TEXT, text, true);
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

/// Lettering ringed in ink one font pixel wide, from its left edge and baseline.
pub fn struck(ui: &Ui, text: &str, x: f32, y: f32, size: u16, color: Color) {
    let pixel = f32::from(size) / 8.;
    for dx in [-pixel, 0., pixel] {
        for dy in [-pixel, 0., pixel] {
            ui.body(text, x + dx, y + dy, size, INK);
        }
    }
    ui.body(text, x, y, size, color);
}

/// The VS between the two sides: each letter in its side's colour, V high and S low,
/// centred on `x`, `y`.
pub fn versus(ui: &Ui, x: f32, y: f32, size: u16) {
    // The offsets are drawn at size 32 and grow with the letters.
    let scale = f32::from(size) / 32.;
    struck(ui, "V", x - 30. * scale, y + 10. * scale, size, TEAM[0]);
    struck(ui, "S", x + 2. * scale, y + 22. * scale, size, TEAM[1]);
}
