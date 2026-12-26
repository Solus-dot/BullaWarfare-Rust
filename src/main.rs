mod assets;
mod battle_screen;
#[cfg_attr(target_arch = "wasm32", path = "net_web.rs")]
mod net;
mod storage;
#[cfg(target_arch = "wasm32")]
mod web;

use battle_screen::{Action, BattleScreen, NetInfo};
use bulla_warfare::battle::{Battle, Character, load_characters};
use bulla_warfare::protocol::{Event, Phase, Request, Room};
use macroquad::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound,
};
use macroquad::prelude::*;
use std::collections::HashMap;

/// Tailscale Funnel address of the machine running `lobby-server`.
const DEFAULT_SERVER: &str = "wss://sohoms-macbook-pro.taild9aaa2.ts.net";
const W: f32 = 1100.;
const H: f32 = 800.;
const INK: Color = Color::from_rgba(15, 23, 42, 255);
const PANEL: Color = CREAM;
const EDGE: Color = Color::from_rgba(65, 83, 111, 255);
const CREAM: Color = Color::from_rgba(255, 240, 205, 255);
/// Line height of text box copy, as a multiple of its size.
const LEADING: f32 = 1.25;
const ACCENT: Color = Color::from_rgba(255, 200, 87, 255);
const TEXT_ACCENT: Color = Color::from_rgba(125, 73, 28, 255);
const MINT: Color = Color::from_rgba(128, 224, 177, 255);
const CORAL: Color = Color::from_rgba(255, 143, 143, 255);
const MUTED: Color = Color::from_rgba(81, 91, 111, 255);
const KEY_FACE: Color = Color::from_rgba(255, 250, 235, 255);
/// Light enough to show the key's depth on dark backgrounds too.
const KEY_SIDE: Color = Color::from_rgba(146, 160, 190, 255);
/// Space between a keycap and what follows it.
const CAP_GAP: f32 = 2.;
/// An arrow key's symbol, pointing left.
const ARROW: [&str; 7] = [
    "...#...", "..##...", ".######", "#######", ".######", "..##...", "...#...",
];

/// What is printed on the keycap of a key the game listens to.
fn key_name(key: KeyCode) -> &'static str {
    match key {
        KeyCode::Enter => "Enter",
        KeyCode::Space => "Space",
        KeyCode::Escape => "Esc",
        KeyCode::Key1 => "1",
        KeyCode::Key2 => "2",
        KeyCode::Key3 => "3",
        KeyCode::Key4 => "4",
        KeyCode::Key5 => "5",
        KeyCode::A => "A",
        KeyCode::C => "C",
        KeyCode::D => "D",
        KeyCode::F => "F",
        KeyCode::J => "J",
        KeyCode::L => "L",
        KeyCode::N => "N",
        KeyCode::O => "O",
        KeyCode::P => "P",
        KeyCode::Q => "Q",
        KeyCode::R => "R",
        KeyCode::V => "V",
        KeyCode::X => "X",
        KeyCode::Z => "Z",
        _ => "?",
    }
}

fn config() -> Conf {
    Conf {
        window_title: "BullaWarfare".into(),
        window_width: W as i32,
        window_height: H as i32,
        window_resizable: false,
        ..Default::default()
    }
}

struct Ui {
    textures: HashMap<&'static str, Texture2D>,
    /// 8-bit lettering for all body text. Crisp at multiples of 8.
    font: Font,
    /// Small capitals for stats, tags and the key hints.
    menu_font: Font,
    /// The title.
    jersey: Font,
}

impl Ui {
    fn centered(&self, text: &str, rect: Rect, font: &Font, size: u16, color: Color) {
        let mut size = size;
        while size > 8 && measure_text(text, Some(font), size, 1.).width > rect.w - 24. {
            size -= 1;
        }
        let bounds = measure_text(text, Some(font), size, 1.);
        draw_text_ex(
            text,
            (rect.x + (rect.w - bounds.width) / 2.).round(),
            (rect.y + (rect.h - bounds.height) / 2. + bounds.offset_y).round(),
            TextParams {
                font: Some(font),
                font_size: size,
                color,
                ..Default::default()
            },
        );
    }

    fn title(&self, rect: Rect, alpha: f32) {
        self.wordmark(
            Rect::new(rect.x + 4., rect.y + 5., rect.w, rect.h),
            118,
            Color::new(INK.r, INK.g, INK.b, alpha),
        );
        self.wordmark(rect, 118, Color::new(ACCENT.r, ACCENT.g, ACCENT.b, alpha));
    }

    /// The game's name in chunky small capitals, centred in `rect`.
    fn wordmark(&self, rect: Rect, size: u16, color: Color) {
        const NAME: &str = "BullaWarfare";
        // Jersey is narrow and light: widen it, and overprint it to thicken the strokes.
        let stretch = 1.25;
        let bold = f32::from(size) * 0.032;
        let small = (f32::from(size) * 0.8) as u16;
        let letter = |c: char, buffer: &mut [u8; 4]| {
            let letter_size = if c.is_uppercase() { size } else { small };
            let text: &str = c.to_ascii_uppercase().encode_utf8(buffer);
            let advance = measure_text(text, Some(&self.jersey), letter_size, 1.).width;
            (letter_size, advance * stretch + bold)
        };
        let mut buffer = [0; 4];
        let width: f32 = NAME.chars().map(|c| letter(c, &mut buffer).1).sum();
        let cap = measure_text("B", Some(&self.jersey), size, 1.).offset_y;
        let baseline = (rect.y + (rect.h + cap) / 2.).round();
        let mut x = rect.x + (rect.w - width) / 2.;
        for c in NAME.chars() {
            let (letter_size, advance) = letter(c, &mut buffer);
            let text: &str = c.to_ascii_uppercase().encode_utf8(&mut buffer);
            for (dx, dy) in [(0., 0.), (bold, 0.), (0., bold), (bold, bold)] {
                draw_text_ex(
                    text,
                    (x + dx).round(),
                    baseline + dy.round(),
                    TextParams {
                        font: Some(&self.jersey),
                        font_size: letter_size,
                        font_scale_aspect: stretch,
                        color,
                        ..Default::default()
                    },
                );
            }
            x += advance;
        }
    }

    fn menu_button(&self, rect: Rect, label: &str, key: KeyCode) -> bool {
        let hovered = Self::hovered(rect);
        let held = hovered && is_mouse_button_down(MouseButton::Left);
        let primary = label == "Play";
        let face = Rect::new(
            rect.x,
            rect.y
                + if held {
                    5.
                } else if hovered {
                    -2.
                } else {
                    0.
                },
            rect.w,
            rect.h,
        );
        let bright = primary || hovered;
        self.frame(
            face,
            if bright { ACCENT } else { CREAM },
            if bright { ACCENT } else { EDGE },
        );
        let size = if primary {
            32
        } else if face.w >= 200. {
            24
        } else {
            16
        };
        let inner = Rect::new(face.x + 6., face.y, face.w - 12., face.h);
        self.labelled(Some(key), label, inner, size, INK, true);
        if (primary || hovered) && face.w >= 250. {
            let step = if ((get_time() * 4.) as u64).is_multiple_of(2) {
                0.
            } else {
                2.
            };
            self.body_centered(
                ">",
                Rect::new(face.x + 14. + step, face.y, 40., face.h),
                24,
                INK,
            );
            self.body_centered(
                "<",
                Rect::new(face.right() - 54. - step, face.y, 40., face.h),
                24,
                INK,
            );
        }
        (hovered && is_mouse_button_pressed(MouseButton::Left)) || is_key_pressed(key)
    }

    fn frame(&self, rect: Rect, fill: Color, edge: Color) {
        draw_rectangle(rect.x + 4., rect.y + 6., rect.w, rect.h, INK);
        draw_rectangle(rect.x + 4., rect.y, rect.w - 8., rect.h, edge);
        draw_rectangle(rect.x, rect.y + 4., rect.w, rect.h - 8., edge);
        draw_rectangle(rect.x + 3., rect.y + 4., rect.w - 6., rect.h - 8., fill);
        draw_rectangle(
            rect.x + 8.,
            rect.y + 4.,
            rect.w - 16.,
            2.,
            Color::new(1., 1., 1., 0.20),
        );
        draw_rectangle(
            rect.x + 8.,
            rect.bottom() - 6.,
            rect.w - 16.,
            2.,
            Color::new(INK.r, INK.g, INK.b, 0.25),
        );
    }

    fn panel(&self, rect: Rect) {
        self.frame(rect, PANEL, EDGE);
    }

    /// Keys as tall as a move card's carry larger lettering.
    fn keycap_text(height: f32) -> u16 {
        if height >= 28. { 16 } else { 8 }
    }

    fn keycap_width(&self, name: &str, height: f32) -> f32 {
        if matches!(name, "Left" | "Right" | "Up" | "Down") {
            height
        } else {
            (self.body_width(name, Self::keycap_text(height)) + 12.).max(height)
        }
    }

    /// A keyboard key with `name` on its raised face; the four arrows are drawn.
    fn keycap(&self, name: &str, x: f32, y: f32, height: f32, enabled: bool) {
        let width = self.keycap_width(name, height);
        let (x, y) = (x.round(), y.round());
        // Outline with clipped corners, the key's sides, then its face sitting high.
        draw_rectangle(x + 2., y, width - 4., height, INK);
        draw_rectangle(x, y + 2., width, height - 4., INK);
        draw_rectangle(x + 2., y + 2., width - 4., height - 4., KEY_SIDE);
        let face = Rect::new(x + 4., y + 2., width - 8., height - 8.);
        let fill = if enabled { KEY_FACE } else { PANEL };
        draw_rectangle(face.x, face.y, face.w, face.h, fill);
        let ink = if enabled { INK } else { MUTED };
        if matches!(name, "Left" | "Right" | "Up" | "Down") {
            let left = (x + (width - 7.) / 2.).round();
            let top = (face.y + (face.h - 7.) / 2.).round();
            for (row, line) in ARROW.iter().enumerate() {
                for (column, cell) in line.bytes().enumerate() {
                    if cell == b'#' {
                        let (column, row) = (column as f32, row as f32);
                        let (dx, dy) = match name {
                            "Left" => (column, row),
                            "Right" => (6. - column, row),
                            "Up" => (row, column),
                            _ => (row, 6. - column),
                        };
                        draw_rectangle(left + dx, top + dy, 1., 1., ink);
                    }
                }
            }
        } else {
            let size = Self::keycap_text(height);
            self.body(
                name,
                x + (width - self.body_width(name, size)) / 2.,
                face.y + (face.h + f32::from(size) * 0.875) / 2.,
                size,
                ink,
            );
        }
    }

    /// Text with keys in brackets, such as "[Esc] Back", centred in `rect`.
    fn keyline(
        &self,
        line: &str,
        rect: Rect,
        font: &Font,
        size: u16,
        color: Color,
        key_height: f32,
    ) {
        // Every second part was inside brackets.
        let parts = || line.split(['[', ']']).enumerate();
        let advance = |(i, part): (usize, &str)| {
            if i % 2 == 1 {
                self.keycap_width(part, key_height) + CAP_GAP
            } else {
                measure_text(part, Some(font), size, 1.).width
            }
        };
        let width: f32 = parts().map(advance).sum();
        let cap = measure_text("H", Some(font), size, 1.).offset_y;
        let baseline = (rect.y + (rect.h + cap) / 2.).round();
        let mut x = (rect.x + (rect.w - width) / 2.).round();
        for (i, part) in parts() {
            if i % 2 == 1 {
                let y = rect.y + (rect.h - key_height) / 2.;
                self.keycap(part, x, y, key_height, true);
            } else {
                draw_text_ex(
                    part,
                    x,
                    baseline,
                    TextParams {
                        font: Some(font),
                        font_size: size,
                        color,
                        ..Default::default()
                    },
                );
            }
            x += advance((i, part));
        }
    }

    /// A label centred in `rect`, shrinking to fit, behind the keycap that triggers it.
    fn labelled(
        &self,
        key: Option<KeyCode>,
        label: &str,
        rect: Rect,
        size: u16,
        color: Color,
        enabled: bool,
    ) {
        let Some(key) = key else {
            self.body_centered(label, rect, size, color);
            return;
        };
        let name = key_name(key);
        let cap = self.keycap_width(name, 24.);
        let gap = 10.;
        let size = self.body_size(label, rect.w - cap - gap, size);
        let width = cap + gap + self.body_width(label, size);
        let x = (rect.x + (rect.w - width) / 2.).round();
        self.keycap(name, x, rect.y + (rect.h - 24.) / 2., 24., enabled);
        self.body(
            label,
            x + cap + gap,
            rect.y + (rect.h + f32::from(size) * 0.875) / 2.,
            size,
            color,
        );
    }

    /// 8-bit text from its left edge and baseline.
    fn body(&self, s: &str, x: f32, y: f32, size: u16, color: Color) {
        draw_text_ex(
            s,
            x.round(),
            y.round(),
            TextParams {
                font: Some(&self.font),
                font_size: size,
                color,
                ..Default::default()
            },
        );
    }

    fn body_width(&self, s: &str, size: u16) -> f32 {
        measure_text(s, Some(&self.font), size, 1.).width
    }

    /// The largest size, stepping down from `size` by 8, at which `s` fits `width`.
    fn body_size(&self, s: &str, width: f32, mut size: u16) -> u16 {
        while size > 8 && self.body_width(s, size) > width {
            size -= 8;
        }
        size
    }

    /// 8-bit text centred in `rect`.
    fn body_centered(&self, s: &str, rect: Rect, size: u16, color: Color) {
        let size = self.body_size(s, rect.w, size);
        self.body(
            s,
            rect.x + (rect.w - self.body_width(s, size)) / 2.,
            // Capitals stand seven eighths of the size above the baseline.
            rect.y + (rect.h + f32::from(size) * 0.875) / 2.,
            size,
            color,
        );
    }

    fn wrapped_lines(&self, s: &str, width: f32, size: u16) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in s.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let next = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if self.body_width(&next, size) > width && !line.is_empty() {
                    lines.push(line);
                    line = word.to_owned();
                } else {
                    line = next;
                }
            }
            lines.push(line);
        }
        lines
    }

    /// The largest size up to `size` at which `s` wraps inside `area`, and its lines.
    fn fit(&self, s: &str, area: Vec2, mut size: u16) -> (u16, Vec<String>) {
        loop {
            let lines = self.wrapped_lines(s, area.x, size);
            if lines.len() as f32 * f32::from(size) * LEADING <= area.y || size <= 12 {
                return (size, lines);
            }
            size = if size > 16 { 16 } else { 12 };
        }
    }

    fn wrap(&self, s: &str, rect: Rect, size: u16) {
        let (size, lines) = self.fit(s, rect.size(), size);
        for (row, line) in lines.iter().enumerate() {
            let y = rect.y + f32::from(size) + row as f32 * f32::from(size) * LEADING;
            if y > rect.bottom() {
                break;
            }
            self.body(line, rect.x, y, size, INK);
        }
    }

    fn roster_layout(count: usize) -> (usize, f32) {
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

    fn roster_grid(
        &self,
        roster: &[Character],
        y: f32,
        selected: [Option<usize>; 2],
        enabled: bool,
    ) -> Option<usize> {
        let (columns, side) = Self::roster_layout(roster.len());
        let rows = roster.len().div_ceil(columns);
        let mut chosen = None;
        for (i, c) in roster.iter().enumerate() {
            let row = i / columns;
            let row_count = (roster.len() - row * columns).min(columns);
            let rect = Rect::new(
                (W - row_count as f32 * side) / 2. + (i % columns) as f32 * side + 2.,
                y + (180. - rows as f32 * side) / 2. + row as f32 * side + 2.,
                side - 4.,
                side - 4.,
            );
            if self.button(rect, "", selected.contains(&Some(i)), enabled, None) {
                chosen = Some(i);
            }
            let portrait = if side >= 70. {
                rect.h - 24.
            } else {
                rect.h - 8.
            };
            self.image(
                &c.sprite,
                Rect::new(
                    rect.x + (rect.w - portrait) / 2.,
                    rect.y + 3.,
                    portrait,
                    portrait,
                ),
                false,
                WHITE,
            );
            if side >= 70. {
                self.body_centered(
                    &c.name,
                    Rect::new(rect.x, rect.bottom() - 22., rect.w, 20.),
                    8,
                    INK,
                );
            }
            for (player, picked) in selected.iter().enumerate() {
                if *picked == Some(i) {
                    let badge = Rect::new(
                        if player == 0 {
                            rect.x
                        } else {
                            rect.right() - 22.
                        },
                        rect.y,
                        22.,
                        17.,
                    );
                    draw_rectangle(
                        badge.x,
                        badge.y,
                        badge.w,
                        badge.h,
                        if player == 0 { MINT } else { CORAL },
                    );
                    self.body(
                        &format!("P{}", player + 1),
                        badge.x + 3.,
                        badge.y + 12.,
                        8,
                        INK,
                    );
                }
            }
        }
        chosen
    }

    fn roster_navigation(current: usize, count: usize) -> Option<usize> {
        let columns = Self::roster_layout(count).0 as isize;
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
        Some((current as isize + step).rem_euclid(count as isize) as usize)
    }

    fn move_preview(
        &self,
        c: &Character,
        index: &mut usize,
        controls: Rect,
        description: Rect,
        keys: [Option<KeyCode>; 2],
    ) {
        if self.button(
            Rect::new(controls.x, controls.y, 64., controls.h),
            "<",
            false,
            true,
            keys[0],
        ) {
            *index = (*index + 3) % 4;
        }
        if self.button(
            Rect::new(controls.right() - 64., controls.y, 64., controls.h),
            ">",
            false,
            true,
            keys[1],
        ) {
            *index = (*index + 1) % 4;
        }
        let m = &c.moves[*index];
        self.body_centered(
            &m.name,
            Rect::new(controls.x + 72., controls.y, controls.w - 144., controls.h),
            16,
            INK,
        );
        self.wrap(&m.description, description, 16);
    }

    fn image(&self, path: &str, rect: Rect, flip: bool, color: Color) {
        if let Some(texture) = self.textures.get(path) {
            draw_texture_ex(
                texture,
                rect.x,
                rect.y,
                color,
                DrawTextureParams {
                    dest_size: Some(vec2(rect.w, rect.h)),
                    flip_x: flip,
                    ..Default::default()
                },
            );
        }
    }

    fn hovered(rect: Rect) -> bool {
        let mouse = mouse_position();
        rect.contains(vec2(
            mouse.0 * W / screen_width(),
            mouse.1 * H / screen_height(),
        ))
    }

    fn button(
        &self,
        rect: Rect,
        label: &str,
        selected: bool,
        enabled: bool,
        key: Option<KeyCode>,
    ) -> bool {
        let hovered = enabled && Self::hovered(rect);
        let held = hovered && is_mouse_button_down(MouseButton::Left);
        let face = Rect::new(rect.x, rect.y + if held { 3. } else { 0. }, rect.w, rect.h);
        let portrait = label.is_empty();
        let fill = if portrait || !enabled {
            PANEL
        } else if hovered || selected {
            ACCENT
        } else {
            CREAM
        };
        self.frame(
            face,
            fill,
            if enabled && (selected || hovered) {
                ACCENT
            } else {
                EDGE
            },
        );
        if selected {
            draw_rectangle(face.x + 3., face.y + 5., 4., face.h - 10., ACCENT);
        }
        self.labelled(
            key,
            label,
            Rect::new(face.x + 6., face.y, face.w - 12., face.h),
            16,
            if enabled { INK } else { MUTED },
            enabled,
        );
        enabled
            && ((hovered && is_mouse_button_pressed(MouseButton::Left))
                || key.is_some_and(is_key_pressed))
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Menu,
    Play,
    Selection,
    Battle,
    Options,
    Credits,
    Online,
    Disconnected,
}

struct Selection {
    selected: [usize; 2],
    confirmed: [bool; 2],
    previewed: [bool; 2],
    moves: [usize; 2],
}

impl Selection {
    fn new() -> Self {
        Self {
            selected: [0, 1],
            confirmed: [false; 2],
            previewed: [false; 2],
            moves: [0; 2],
        }
    }

    fn draw(&mut self, ui: &Ui, roster: &[Character]) -> bool {
        let player = if self.confirmed[0] { 1 } else { 0 };
        for index in &mut self.selected {
            *index = (*index).min(roster.len() - 1);
        }
        if !self.confirmed[1] {
            if let Some(index) = Ui::roster_navigation(self.selected[player], roster.len()) {
                self.selected[player] = index;
                self.previewed[player] = true;
            }
            if is_key_pressed(KeyCode::Enter) {
                if self.previewed[player] {
                    self.confirmed[player] = true;
                } else {
                    self.previewed[player] = true;
                }
            }
        }
        ui.body_centered(
            if self.confirmed[1] {
                "Both players ready. Start your battle."
            } else if player == 0 {
                "Player 1: choose your fighter"
            } else {
                "Player 2: choose your fighter"
            },
            Rect::new(40., 78., 1020., 40.),
            24,
            ACCENT,
        );
        if let Some(i) = ui.roster_grid(
            roster,
            125.,
            std::array::from_fn(|p| self.previewed[p].then_some(self.selected[p])),
            !self.confirmed[1],
        ) {
            if self.previewed[player] && self.selected[player] == i {
                self.confirmed[player] = true;
            } else {
                self.selected[player] = i;
                self.previewed[player] = true;
            }
        }
        for p in 0..2 {
            let x = 40. + p as f32 * 520.;
            let c = &roster[self.selected[p]];
            ui.panel(Rect::new(x, 315., 500., 368.));
            if !self.previewed[p] {
                ui.body_centered(
                    &format!("Player {}: Choose a Character", p + 1),
                    Rect::new(x + 16., 325., 468., 48.),
                    16,
                    INK,
                );
                continue;
            }
            ui.body_centered(
                &format!(
                    "P{} {}{}",
                    p + 1,
                    c.name,
                    if self.confirmed[p] {
                        " / Confirmed"
                    } else {
                        ""
                    }
                ),
                Rect::new(x + 16., 323., 468., 36.),
                16,
                TEXT_ACCENT,
            );
            ui.image(
                &c.sprite,
                Rect::new(x + 16., 355., 128., 128.),
                p == 1,
                WHITE,
            );
            ui.centered(
                &format!("HP: {}  ATK: {}  DEF: {}", c.max_hp, c.attack, c.defense),
                Rect::new(x + 160., 365., 310., 42.),
                &ui.menu_font,
                21,
                INK,
            );
            if ui.button(
                Rect::new(x + 160., 412., 310., 42.),
                if self.confirmed[p] {
                    "Confirmed"
                } else {
                    "Confirm"
                },
                self.confirmed[p],
                !self.confirmed[p] && p == player,
                (!self.confirmed[p]).then_some(if p == 0 { KeyCode::Q } else { KeyCode::P }),
            ) {
                self.confirmed[p] = true;
            }
            ui.move_preview(
                c,
                &mut self.moves[p],
                Rect::new(x + 16., 494., 468., 42.),
                Rect::new(x + 20., 552., 460., 116.),
                [
                    Some(if p == 0 { KeyCode::A } else { KeyCode::J }),
                    Some(if p == 0 { KeyCode::D } else { KeyCode::L }),
                ],
            );
        }
        if ui.button(
            Rect::new(40., 710., 320., 46.),
            "Reset Selections",
            false,
            true,
            Some(KeyCode::F),
        ) {
            *self = Self::new();
        }
        ui.button(
            Rect::new(650., 710., 410., 46.),
            "Start Battle",
            false,
            self.confirmed.iter().all(|c| *c),
            Some(KeyCode::Space),
        )
    }
}

/// Seconds to wait for the server's welcome before calling it down.
const CONNECT_TIMEOUT: f64 = 10.;

/// The server-down picture, one letter per pixel block: `#` outline, `o` case,
/// `s` slot, `r` light, `y` spark or prong, `g` cable.
const SAD_SERVER: [&str; 22] = [
    "......####################......",
    ".....#oooooooooooooooooooo#.....",
    ".....#oorroooooossssssssoo#.....",
    ".....#oorroooooossssssssoo#.....",
    ".....#oooooooooooooooooooo#.....",
    ".....######################.....",
    ".....#oooooooooooooooooooo#.....",
    ".....#ooo#ooo#oooo#ooo#ooo#.....",
    ".....#oooo#o#oooooo#o#oooo#.....",
    ".....#ooooo#oooooooo#ooooo#.....",
    ".....#oooo#o#oooooo#o#oooo#.....",
    ".....#ooo#ooo#oooo#ooo#ooo#.....",
    ".....#oooooooooooooooooooo#.....",
    ".....#ooooooo######ooooooo#.....",
    ".....#oooooo#oooooo#oooooo#.....",
    ".....#ooooo#oooooooo#ooooo#.....",
    ".....#oooooooooooooooooooo#.....",
    ".....######################.....",
    ".....#oossssssssssssssssoo#.....",
    ".....#oooooooooooooooooooo#.....",
    "......####################......",
    ".......####..........####.......",
];
const SPARK: [&str; 7] = [
    "...yy", "..yy.", ".yy..", "yyyyy", "..yy.", ".yy..", "yy...",
];
const UNPLUGGED: [&str; 7] = [
    "gggg........",
    "...g........",
    "...g..###...",
    "...g.#####yy",
    "...g.#####..",
    "...ggg####yy",
    "......###...",
];

struct Online {
    name: String,
    room_name: String,
    code: String,
    private: bool,
    connection: Option<net::Connection>,
    connected: bool,
    status: String,
    /// Why the server-down screen is showing, when it is.
    down: Option<&'static str>,
    connecting_since: f64,
    rooms: Vec<Room>,
    room: Option<Room>,
    seat: usize,
    countdown: u8,
    focus: usize,
    list_page: usize,
    last_list: f64,
    move_index: [usize; 2],
}
impl Online {
    fn new() -> Self {
        let name = storage::load("player.txt")
            .filter(|name| bulla_warfare::protocol::valid_name(name))
            .unwrap_or_else(|| "Player".into());
        Self {
            name,
            room_name: "BullaWarfare".into(),
            code: String::new(),
            private: false,
            connection: None,
            connected: false,
            status: String::new(),
            down: None,
            connecting_since: 0.,
            rooms: Vec::new(),
            room: None,
            seat: 0,
            countdown: 3,
            focus: 0,
            list_page: 0,
            last_list: 0.,
            move_index: [0; 2],
        }
    }
    fn connect(&mut self) {
        let endpoint =
            std::env::var("BULLAWARFARE_SERVER").unwrap_or_else(|_| DEFAULT_SERVER.into());
        self.down = None;
        self.status.clear();
        self.connecting_since = get_time();
        self.connection = Some(net::Connection::connect(endpoint, self.name.clone()));
    }
    /// Forgets the connection and anything learned through it.
    fn disconnect(&mut self) {
        self.connection = None;
        self.connected = false;
        self.room = None;
        self.rooms.clear();
        self.down = None;
        self.status.clear();
    }
    /// The server stopped answering, or never did.
    fn server_down(&mut self) {
        let why = if self.connected {
            "The connection to the server dropped."
        } else {
            "The lobby server is not answering."
        };
        self.disconnect();
        self.down = Some(why);
    }
    fn draw_server_down(&mut self, ui: &Ui, why: &str) {
        let paint = |rows: &[&str], x: f32, y: f32| {
            for (row, line) in rows.iter().enumerate() {
                for (column, cell) in line.bytes().enumerate() {
                    let color = match cell {
                        b'#' => INK,
                        b'o' => Color::from_rgba(183, 193, 214, 255),
                        b's' => MUTED,
                        // The case lights blink.
                        b'r' if get_time() % 1. < 0.5 => CORAL,
                        b'r' => EDGE,
                        b'y' => ACCENT,
                        b'g' => MUTED,
                        _ => continue,
                    };
                    draw_rectangle(x + column as f32 * 8., y + row as f32 * 8., 8., 8., color);
                }
            }
        };
        ui.panel(Rect::new(180., 110., 740., 530.));
        paint(&SAD_SERVER, 422., 144.);
        paint(&UNPLUGGED, 638., 280.);
        if get_time() % 0.6 < 0.4 {
            paint(&SPARK, 390., 136.);
            paint(&SPARK, 674., 160.);
        }
        ui.body_centered("Server down", Rect::new(200., 344., 700., 48.), 32, INK);
        ui.body_centered(why, Rect::new(200., 412., 700., 28.), 16, MUTED);
        ui.body_centered(
            "Offline play still works.",
            Rect::new(200., 444., 700., 28.),
            16,
            MUTED,
        );
        if ui.button(
            Rect::new(370., 540., 360., 52.),
            "Try Again",
            false,
            true,
            Some(KeyCode::Enter),
        ) {
            self.connect();
        }
    }
    fn send(&mut self, request: Request) -> bool {
        if self.connection.as_ref().is_some_and(|c| c.send(request)) {
            true
        } else {
            self.status = "Cannot send to the lobby server".into();
            false
        }
    }
    fn input(
        ui: &Ui,
        rect: Rect,
        value: &mut String,
        focus: &mut usize,
        field: usize,
        limit: usize,
    ) {
        if Ui::hovered(rect) && is_mouse_button_pressed(MouseButton::Left) {
            *focus = field;
        }
        ui.frame(
            rect,
            Color::from_rgba(244, 225, 187, 255),
            if *focus == field { ACCENT } else { EDGE },
        );
        if *focus == field {
            if (is_key_down(KeyCode::LeftSuper) || is_key_down(KeyCode::LeftControl))
                && is_key_pressed(KeyCode::A)
            {
                value.clear();
            }
            if is_key_pressed(KeyCode::Backspace) {
                value.pop();
            }
            while let Some(c) = get_char_pressed() {
                if !c.is_control() && value.chars().count() < limit {
                    value.push(c);
                }
            }
        }
        let mut shown = value.as_str();
        while ui.body_width(shown, 16) > rect.w - 24. {
            shown = &shown[shown.chars().next().map_or(0, char::len_utf8)..];
        }
        // Capitals stand seven eighths of the size above the baseline.
        ui.body(shown, rect.x + 12., rect.y + (rect.h + 14.) / 2., 16, INK);
        if *focus == field && get_time() % 1. < 0.5 {
            let x = rect.x + 14. + ui.body_width(shown, 16);
            draw_rectangle(x, rect.y + (rect.h - 18.) / 2., 2., 18., INK);
        }
    }
    fn draw(&mut self, ui: &Ui, roster: &[Character]) {
        let previous = self.name.clone();
        if self.connected && is_key_pressed(KeyCode::Tab) {
            self.focus = match self.focus {
                3 => 4,
                4 => 0,
                _ => 3,
            };
        }
        if let Some(why) = self.down {
            self.draw_server_down(ui, why);
        } else if !self.connected {
            let panel = Rect::new(180., 190., 740., 370.);
            let content = Rect::new(panel.x + 40., panel.y, panel.w - 80., panel.h);
            ui.panel(panel);
            ui.body_centered(
                "Play Together",
                Rect::new(content.x, panel.y + 28., content.w, 48.),
                24,
                TEXT_ACCENT,
            );
            ui.body(
                "Player Name (15 Characters)",
                content.x,
                panel.y + 120.,
                16,
                INK,
            );
            // The only field, so it always has the keyboard.
            self.focus = 2;
            Self::input(
                ui,
                Rect::new(content.x, panel.y + 140., content.w, 45.),
                &mut self.name,
                &mut self.focus,
                2,
                15,
            );
            ui.body_centered(
                "Your friend will see this name.",
                Rect::new(content.x, panel.y + 300., content.w, 42.),
                16,
                MUTED,
            );
            if ui.button(
                Rect::new(panel.x + (panel.w - 360.) / 2., panel.y + 220., 360., 52.),
                if self.connection.is_some() {
                    "Connecting..."
                } else {
                    "Connect"
                },
                false,
                self.connection.is_none(),
                Some(KeyCode::Enter),
            ) {
                if bulla_warfare::protocol::valid_name(&self.name) {
                    self.connect();
                } else {
                    self.status = "Enter a player name".into();
                }
            }
        } else if let Some(room) = self.room.clone() {
            ui.body_centered(
                &format!("{} / Code: {}", room.name, room.code),
                Rect::new(40., 78., 1020., 48.),
                24,
                ACCENT,
            );
            match room.phase {
                Phase::Lobby => {
                    ui.panel(Rect::new(180., 150., 740., 390.));
                    ui.body_centered(
                        if room.players[1].is_none() {
                            "Share the code above to invite a friend."
                        } else if self.seat == 0 {
                            "Both players are here. Start selection."
                        } else {
                            "Waiting for the host to start."
                        },
                        Rect::new(220., 160., 660., 40.),
                        16,
                        MUTED,
                    );
                    for p in 0..2 {
                        ui.body_centered(
                            &format!(
                                "{}: {}",
                                if p == 0 { "Host" } else { "Guest" },
                                room.players[p].as_deref().unwrap_or("Waiting...")
                            ),
                            Rect::new(220., 205. + p as f32 * 55., 660., 44.),
                            24,
                            INK,
                        );
                    }
                    if ui.button(
                        Rect::new(370., 350., 360., 52.),
                        "Start Game",
                        false,
                        self.seat == 0 && room.players[1].is_some(),
                        Some(KeyCode::Enter),
                    ) {
                        self.send(Request::Start);
                    }
                    if ui.button(
                        Rect::new(370., 420., 360., 52.),
                        "Remove Guest",
                        false,
                        self.seat == 0 && room.players[1].is_some(),
                        None,
                    ) {
                        self.send(Request::Kick);
                    }
                }
                Phase::Selection | Phase::Countdown => {
                    if room.phase == Phase::Selection && !room.ready[self.seat] {
                        let current = room.selected[self.seat].unwrap_or(0);
                        let character = Ui::roster_navigation(current, roster.len())
                            .or_else(|| is_key_pressed(KeyCode::Enter).then_some(current));
                        if let Some(character) = character {
                            self.send(Request::Select { character });
                        }
                    }
                    if let Some(character) = ui.roster_grid(
                        roster,
                        140.,
                        room.selected,
                        room.phase == Phase::Selection && !room.ready[self.seat],
                    ) {
                        self.send(Request::Select { character });
                    }
                    for p in 0..2 {
                        let x = 40. + p as f32 * 520.;
                        ui.panel(Rect::new(x, 328., 500., 352.));
                        ui.body_centered(
                            &format!(
                                "{} / {}",
                                room.players[p].as_deref().unwrap_or("Player"),
                                if room.ready[p] { "Ready" } else { "Not ready" }
                            ),
                            Rect::new(x + 16., 338., 468., 38.),
                            16,
                            TEXT_ACCENT,
                        );
                        if let Some(i) = room.selected[p] {
                            let c = &roster[i];
                            ui.image(
                                &c.sprite,
                                Rect::new(x + 16., 380., 128., 128.),
                                false,
                                WHITE,
                            );
                            ui.body_centered(
                                &c.name,
                                Rect::new(x + 160., 380., 324., 45.),
                                24,
                                INK,
                            );
                            ui.centered(
                                &format!("HP {}  ATK {}  DEF {}", c.max_hp, c.attack, c.defense),
                                Rect::new(x + 160., 425., 324., 40.),
                                &ui.menu_font,
                                22,
                                INK,
                            );
                            ui.move_preview(
                                c,
                                &mut self.move_index[p],
                                Rect::new(x + 16., 510., 468., 40.),
                                Rect::new(x + 20., 566., 460., 104.),
                                [None; 2],
                            );
                        }
                    }
                    if room.phase == Phase::Countdown {
                        ui.body_centered(
                            &format!("Starting in {}...", self.countdown),
                            Rect::new(40., 704., 1020., 48.),
                            32,
                            ACCENT,
                        );
                    } else if ui.button(
                        Rect::new(370., 704., 360., 48.),
                        if room.ready[self.seat] {
                            "Not Ready"
                        } else {
                            "Ready"
                        },
                        false,
                        room.selected[self.seat].is_some(),
                        Some(KeyCode::Space),
                    ) {
                        self.send(Request::Ready {
                            ready: !room.ready[self.seat],
                        });
                    }
                }
                _ => {}
            }
            if ui.button(
                Rect::new(830., 20., 230., 40.),
                "Leave Room",
                false,
                true,
                Some(KeyCode::Escape),
            ) {
                self.send(Request::Leave);
            }
        } else {
            ui.panel(Rect::new(24., 95., 505., 180.));
            ui.panel(Rect::new(544., 95., 532., 180.));
            ui.body("Room Name", 40., 135., 16, INK);
            Self::input(
                ui,
                Rect::new(40., 145., 470., 45.),
                &mut self.room_name,
                &mut self.focus,
                3,
                15,
            );
            if ui.button(
                Rect::new(40., 205., 180., 45.),
                if self.private { "Private" } else { "Public" },
                self.private,
                true,
                None,
            ) {
                self.private = !self.private;
            }
            if ui.button(
                Rect::new(230., 205., 280., 45.),
                "Create Room",
                false,
                true,
                (self.focus != 4).then_some(KeyCode::Enter),
            ) {
                self.send(Request::Create {
                    name: self.room_name.trim().to_owned(),
                    private: self.private,
                });
            }
            ui.body("Join with a six-character code", 560., 135., 16, INK);
            Self::input(
                ui,
                Rect::new(560., 145., 500., 45.),
                &mut self.code,
                &mut self.focus,
                4,
                6,
            );
            if ui.button(
                Rect::new(560., 205., 500., 45.),
                "Join Room",
                false,
                self.code.len() == 6,
                (self.focus == 4).then_some(KeyCode::Enter),
            ) {
                self.send(Request::Join {
                    code: self.code.clone(),
                });
            }
            self.code = self.code.trim().to_ascii_uppercase();
            ui.body("Open Rooms", 40., 320., 24, ACCENT);
            if self.rooms.is_empty() {
                ui.panel(Rect::new(40., 350., 1020., 180.));
                ui.body_centered(
                    "No open rooms yet",
                    Rect::new(64., 385., 972., 45.),
                    24,
                    INK,
                );
                ui.body_centered(
                    "Create a room, or ask your friend for a join code.",
                    Rect::new(64., 439., 972., 40.),
                    16,
                    MUTED,
                );
            }
            self.list_page = self.list_page.min(self.rooms.len().saturating_sub(1) / 5);
            if get_time() - self.last_list > 2. {
                self.send(Request::List);
                self.last_list = get_time();
            }
            let visible: Vec<_> = self
                .rooms
                .iter()
                .skip(self.list_page * 5)
                .take(5)
                .cloned()
                .collect();
            for (row, room) in visible.iter().enumerate() {
                if ui.button(
                    Rect::new(40., 350. + row as f32 * 52., 1020., 45.),
                    &format!(
                        "{} / {} / 1 of 2 players",
                        room.name,
                        room.players[0].as_deref().unwrap_or("Host")
                    ),
                    false,
                    true,
                    (self.focus == 0).then_some(
                        [
                            KeyCode::Key1,
                            KeyCode::Key2,
                            KeyCode::Key3,
                            KeyCode::Key4,
                            KeyCode::Key5,
                        ][row],
                    ),
                ) {
                    self.send(Request::Join {
                        code: room.code.clone(),
                    });
                }
            }
            if ui.button(
                Rect::new(40., 630., 260., 45.),
                "Previous Rooms",
                false,
                self.list_page > 0,
                None,
            ) {
                self.list_page -= 1;
            }
            if ui.button(
                Rect::new(800., 630., 260., 45.),
                "Next Rooms",
                false,
                (self.list_page + 1) * 5 < self.rooms.len(),
                None,
            ) {
                self.list_page += 1;
            }
        }
        if previous != self.name && bulla_warfare::protocol::valid_name(&self.name) {
            storage::save("player.txt", &self.name);
        }
        if !self.status.is_empty() {
            draw_rectangle(40., 734., 1020., 28., PANEL);
            ui.body_centered(&self.status, Rect::new(52., 734., 996., 28.), 16, INK);
        }
    }
}

fn valid_room(room: &Room, count: usize) -> bool {
    room.code.len() == 6
        && room.code.bytes().all(|b| b.is_ascii_uppercase())
        && bulla_warfare::protocol::valid_name(&room.name)
        && room
            .players
            .iter()
            .flatten()
            .all(|p| bulla_warfare::protocol::valid_name(p))
        && room.selected.iter().flatten().all(|i| *i < count)
}

fn volume_control(ui: &Ui, volume: &mut u8, rect: Rect) {
    ui.centered(
        &format!("Volume: {}%", volume),
        Rect::new(rect.x, rect.y, rect.w, 48.),
        &ui.menu_font,
        34,
        INK,
    );
    let bar = Rect::new(rect.x + 90., rect.y + 82., rect.w - 180., 30.);
    ui.frame(bar, INK, EDGE);
    let inner = Rect::new(bar.x + 8., bar.y + 8., bar.w - 16., bar.h - 16.);
    draw_rectangle(inner.x, inner.y, inner.w, inner.h, INK);
    draw_rectangle(
        inner.x,
        inner.y,
        inner.w * f32::from(*volume) / 100.,
        inner.h,
        ACCENT,
    );
    let knob = inner.x + inner.w * f32::from(*volume) / 100.;
    ui.frame(
        Rect::new(knob - 9., bar.y - 5., 18., bar.h + 10.),
        CREAM,
        ACCENT,
    );
    let previous = *volume;
    if (Ui::hovered(Rect::new(
        bar.x - 12.,
        bar.y - 16.,
        bar.w + 24.,
        bar.h + 32.,
    ))) && is_mouse_button_down(MouseButton::Left)
    {
        let mouse_x = mouse_position().0 * W / screen_width();
        *volume = (((mouse_x - inner.x) / inner.w * 10.).round().clamp(0., 10.) as u8) * 10;
    }
    if is_key_pressed(KeyCode::Left) {
        *volume = volume.saturating_sub(10);
    }
    if is_key_pressed(KeyCode::Right) {
        *volume = (*volume + 10).min(100);
    }
    ui.keyline(
        "[Left][Right] Adjust Volume",
        Rect::new(rect.x, rect.y + 140., rect.w, 35.),
        &ui.font,
        16,
        MUTED,
        24.,
    );
    if *volume != previous {
        storage::save("volume.txt", &volume.to_string());
    }
}

#[macroquad::main(config)]
async fn main() {
    rand::srand(macroquad::miniquad::date::now().to_bits());
    let roster = match load_characters(include_str!("../assets/characters.json")) {
        Ok(roster) => roster,
        Err(error) => {
            eprintln!("Cannot load characters: {error}");
            return;
        }
    };
    let mut textures = HashMap::new();
    for &(path, bytes) in assets::TEXTURES {
        let texture = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
        texture.set_filter(FilterMode::Nearest);
        textures.insert(path, texture);
    }
    if let Some(c) = roster
        .iter()
        .find(|c| !textures.contains_key(c.sprite.as_str()))
    {
        eprintln!("Missing sprite: {}", c.sprite);
        return;
    }
    let font = match load_ttf_font_from_bytes(include_bytes!(
        "../assets/fonts/PressStart2P-Regular.ttf"
    )) {
        Ok(font) => font,
        Err(error) => {
            eprintln!("Cannot load font: {error}");
            return;
        }
    };
    let menu_font =
        match load_ttf_font_from_bytes(include_bytes!("../assets/fonts/Silkscreen-Regular.ttf")) {
            Ok(font) => font,
            Err(error) => {
                eprintln!("Cannot load menu font: {error}");
                return;
            }
        };
    let jersey =
        match load_ttf_font_from_bytes(include_bytes!("../assets/fonts/Jersey25-Regular.ttf")) {
            Ok(font) => font,
            Err(error) => {
                eprintln!("Cannot load Jersey font: {error}");
                return;
            }
        };
    let mut ui = Ui {
        textures,
        font,
        menu_font,
        jersey,
    };
    ui.font.set_filter(FilterMode::Nearest);
    ui.menu_font.set_filter(FilterMode::Nearest);
    ui.jersey.set_filter(FilterMode::Nearest);
    let mut music: Vec<Option<Sound>> = Vec::new();
    for bytes in [
        include_bytes!("../assets/menu.wav").as_slice(),
        include_bytes!("../assets/selection.wav").as_slice(),
        include_bytes!("../assets/battle.wav").as_slice(),
    ] {
        music.push(match load_sound_from_bytes(bytes).await {
            Ok(sound) => Some(sound),
            Err(error) => {
                eprintln!("Music unavailable: {error}");
                None
            }
        });
    }
    let mut track = None;
    let mut volume: u8 = storage::load("volume.txt")
        .and_then(|v| v.parse().ok())
        .filter(|v| *v <= 100)
        .unwrap_or(100);
    let mut page = Page::Menu;
    let mut selection = Selection::new();
    let mut battle: Option<BattleScreen> = None;
    let mut online = Online::new();
    let mut menu_started = get_time();
    let mut was_menu_scene = true;
    let mut disconnected_until = 0.;
    // Everything is loaded, music included: the page can offer to start.
    #[cfg(target_arch = "wasm32")]
    web::ready();
    loop {
        while let Some(event) = online.connection.as_ref().and_then(net::Connection::poll) {
            let event = match event {
                Ok(event) => event,
                Err(error) => {
                    eprintln!("Lobby connection lost: {error}");
                    if page == Page::Battle || online.room.is_some() {
                        page = Page::Online;
                        battle = None;
                    }
                    online.server_down();
                    break;
                }
            };
            match event {
                Event::Welcome => {
                    online.connected = true;
                    online.focus = 0;
                    online.status = "Connected".into();
                    online.send(Request::List);
                }
                Event::Rooms { rooms }
                    if rooms.len() <= 64 && rooms.iter().all(|r| valid_room(r, roster.len())) =>
                {
                    online.rooms = rooms;
                }
                Event::Room { room, seat } if seat < 2 && valid_room(&room, roster.len()) => {
                    if room.phase == Phase::Lobby {
                        page = Page::Online;
                        battle = None;
                    }
                    online.seat = seat;
                    online.room = Some(room);
                    online.status.clear();
                }
                Event::Countdown { seconds } if seconds <= 3 => {
                    online.countdown = seconds;
                }
                Event::Started { selected }
                    if selected.iter().all(|i| *i < roster.len()) && online.room.is_some() =>
                {
                    battle = Some(BattleScreen::new(Battle::new(selected, &roster), true));
                    page = Page::Battle;
                }
                Event::Battle {
                    round,
                    battle: state,
                } if online.room.as_ref().is_some_and(|r| {
                    state.valid_snapshot(&roster, r.selected) && round == r.round + 1
                }) =>
                {
                    if let Some(screen) = &mut battle {
                        screen.receive(state);
                    }
                    if let Some(room) = &mut online.room {
                        room.round = round;
                        room.submitted = [false; 2];
                    }
                }
                Event::Left { reason } => {
                    page = if online.room.is_some() || page == Page::Battle {
                        disconnected_until = get_time() + 2.;
                        Page::Disconnected
                    } else {
                        Page::Online
                    };
                    online.room = None;
                    online.status = reason;
                    battle = None;
                }
                Event::Error { message: error } => {
                    // Refused before the welcome: let the player try again.
                    if !online.connected {
                        online.connection = None;
                    }
                    online.status = error;
                }
                _ => {
                    online.status = "Invalid message from server".into();
                    online.connection = None;
                    online.connected = false;
                    online.room = None;
                    page = Page::Online;
                    battle = None;
                    break;
                }
            }
        }
        if !online.connected
            && online.connection.is_some()
            && get_time() - online.connecting_since > CONNECT_TIMEOUT
        {
            online.server_down();
        }
        let menu_scene = matches!(
            page,
            Page::Menu | Page::Play | Page::Options | Page::Credits
        );
        if menu_scene && !was_menu_scene {
            menu_started = get_time();
        }
        was_menu_scene = menu_scene;
        clear_background(INK);
        set_camera(&Camera2D {
            target: vec2(W / 2., H / 2.),
            zoom: vec2(2. / W, 2. / H),
            ..Default::default()
        });
        let desired_track = if page == Page::Battle {
            2
        } else if page == Page::Selection
            || (page == Page::Online
                && online
                    .room
                    .as_ref()
                    .is_some_and(|r| matches!(r.phase, Phase::Selection | Phase::Countdown)))
        {
            1
        } else {
            0
        };
        if track != Some(desired_track) {
            if let Some(old) = track
                && let Some(sound) = &music[old]
            {
                stop_sound(sound);
            }
            if let Some(sound) = &music[desired_track] {
                play_sound(
                    sound,
                    PlaySoundParams {
                        looped: true,
                        volume: f32::from(volume) / 100.,
                    },
                );
            }
            track = Some(desired_track);
        }
        if let Some(sound) = &music[desired_track] {
            set_sound_volume(sound, f32::from(volume) / 100.);
        }
        if page != Page::Battle {
            ui.image(
                if page == Page::Selection {
                    "assets/ui/CharacterSelect/CharacterSelectBG.png"
                } else {
                    "assets/ui/MainMenuScene/MainMenuBG.png"
                },
                Rect::new(0., 0., W, H),
                false,
                WHITE,
            );
            draw_rectangle(0., 0., W, H, Color::new(INK.r, INK.g, INK.b, 0.30));
        }
        if matches!(
            page,
            Page::Menu | Page::Play | Page::Options | Page::Credits
        ) {
            ui.title(
                Rect::new(90., 55., 920., 130.),
                (((get_time() - menu_started) / 0.4).floor() as f32 + 1.).min(5.) / 5.,
            );
        } else if page != Page::Battle {
            ui.wordmark(Rect::new(28., 12., 340., 55.), 46, ACCENT);
        }
        let mut start_local_battle = false;
        match page {
            Page::Menu => {
                for (y, label, key, destination) in [
                    (300., "Play", KeyCode::Enter, Page::Play),
                    (380., "Options", KeyCode::V, Page::Options),
                ] {
                    if ui.menu_button(Rect::new(380., y, 340., 62.), label, key) {
                        page = destination;
                    }
                }
                // A browser tab cannot be closed by the game, so it has no Exit button.
                let web = cfg!(target_arch = "wasm32");
                if !web && ui.menu_button(Rect::new(380., 460., 340., 62.), "Exit", KeyCode::Escape)
                {
                    break;
                }
                let row = if web { 468. } else { 548. };
                if ui.menu_button(Rect::new(380., row, 164., 54.), "Credits", KeyCode::C) {
                    page = Page::Credits;
                }
                if ui.menu_button(Rect::new(556., row, 164., 54.), "Lobby", KeyCode::N) {
                    page = Page::Online;
                }
                if is_key_pressed(KeyCode::O) {
                    selection = Selection::new();
                    page = Page::Selection;
                }
            }
            Page::Play => {
                for (x, image, label, note, key, destination) in [
                    (
                        260.,
                        "OfflineButton.png",
                        "Offline Play",
                        "Two on One Keyboard",
                        KeyCode::O,
                        Page::Selection,
                    ),
                    (
                        680.,
                        "OnlineButton.png",
                        "Online Play",
                        "Join a Friend's Room",
                        KeyCode::N,
                        Page::Online,
                    ),
                ] {
                    let card = Rect::new(x - 110., 290., 380., 320.);
                    let hovered = Ui::hovered(card);
                    let offset = if hovered && is_mouse_button_down(MouseButton::Left) {
                        3.
                    } else {
                        0.
                    };
                    ui.frame(
                        Rect::new(card.x, card.y + offset, card.w, card.h),
                        if hovered { ACCENT } else { PANEL },
                        if hovered { ACCENT } else { EDGE },
                    );
                    ui.image(
                        &format!("assets/ui/MainMenuScene/{image}"),
                        Rect::new(x, 320. + offset, 160., 160.),
                        false,
                        WHITE,
                    );
                    ui.labelled(
                        Some(key),
                        label,
                        Rect::new(x - 100., 510. + offset, 360., 45.),
                        24,
                        INK,
                        true,
                    );
                    ui.body_centered(note, Rect::new(x - 100., 562. + offset, 360., 35.), 16, INK);
                    if (hovered && is_mouse_button_pressed(MouseButton::Left))
                        || is_key_pressed(key)
                    {
                        page = destination;
                        if page == Page::Selection {
                            selection = Selection::new();
                        }
                    }
                }
            }
            Page::Options => {
                let panel = Rect::new(220., 235., 660., 430.);
                ui.panel(panel);
                ui.body_centered(
                    "Options",
                    Rect::new(panel.x, panel.y + 26., panel.w, 48.),
                    24,
                    TEXT_ACCENT,
                );
                volume_control(
                    &ui,
                    &mut volume,
                    Rect::new(panel.x + 40., panel.y + 120., panel.w - 80., 190.),
                );
                ui.body_centered(
                    "Volume Is Saved Automatically",
                    Rect::new(panel.x, panel.y + 350., panel.w, 35.),
                    16,
                    MUTED,
                );
            }
            Page::Credits => {
                let panel = Rect::new(220., 215., 660., 475.);
                ui.panel(panel);
                ui.body_centered(
                    "Credits",
                    Rect::new(panel.x, panel.y + 24., panel.w, 45.),
                    24,
                    TEXT_ACCENT,
                );
                for (row, (role, name)) in [
                    ("Moveset Concepts and Messages", "HVA"),
                    ("Sprites", "Khushal"),
                    ("Characters", "Sabun Users and Co."),
                    ("Everything Else (That Guy)", "Sohom"),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = panel.y + 94. + row as f32 * 94.;
                    ui.body_centered(
                        role,
                        Rect::new(panel.x + 32., y, panel.w - 64., 30.),
                        16,
                        MUTED,
                    );
                    ui.body_centered(
                        name,
                        Rect::new(panel.x + 32., y + 32., panel.w - 64., 36.),
                        24,
                        INK,
                    );
                }
            }
            Page::Online => online.draw(&ui, &roster),
            Page::Disconnected => {
                draw_rectangle(0., 0., W, H, Color::new(0., 0., 0., 0.55));
                ui.panel(Rect::new(200., 270., 700., 230.));
                ui.body_centered(
                    &online.status,
                    Rect::new(224., 300., 652., 70.),
                    24,
                    TEXT_ACCENT,
                );
                ui.body_centered(
                    "Returning to Lobby...",
                    Rect::new(224., 390., 652., 50.),
                    24,
                    INK,
                );
                if get_time() >= disconnected_until {
                    page = Page::Online;
                }
            }
            Page::Selection => {
                if selection.draw(&ui, &roster) {
                    start_local_battle = true;
                }
            }
            Page::Battle => {
                let net = online.room.as_ref().map(|room| NetInfo {
                    seat: online.seat,
                    players: &room.players,
                    submitted: room.submitted[online.seat],
                });
                let action = battle
                    .as_mut()
                    .and_then(|screen| screen.draw(&ui, &roster, net, &mut volume));
                match action {
                    Some(Action::Rematch) => start_local_battle = true,
                    Some(Action::CharacterSelect) => {
                        page = Page::Selection;
                        selection = Selection::new();
                    }
                    Some(Action::Menu) => {
                        page = Page::Menu;
                        if online.room.is_some() {
                            online.connection = None;
                            online.connected = false;
                            online.room = None;
                        }
                    }
                    Some(Action::ReturnLobby) => {
                        online.send(Request::ReturnLobby);
                    }
                    Some(Action::Submit(index)) => {
                        let round = online.room.as_ref().map_or(0, |r| r.round);
                        if online.send(Request::Move { round, index })
                            && let Some(room) = &mut online.room
                        {
                            room.submitted[online.seat] = true;
                        }
                    }
                    None => {}
                }
            }
        }
        if start_local_battle {
            battle = Some(BattleScreen::new(
                Battle::new(selection.selected, &roster),
                false,
            ));
            page = Page::Battle;
        }
        if page != Page::Menu
            && page != Page::Battle
            && page != Page::Disconnected
            && online.room.is_none()
            && if matches!(page, Page::Play | Page::Options | Page::Credits) {
                ui.menu_button(Rect::new(430., 722., 240., 48.), "Back", KeyCode::Escape)
            } else {
                ui.button(
                    Rect::new(920., 20., 140., 40.),
                    "Back",
                    false,
                    true,
                    Some(KeyCode::Escape),
                )
            }
        {
            if page == Page::Online {
                online.disconnect();
            }
            page = Page::Menu;
        }
        draw_rectangle(0., 776., W, 24., INK);
        let hint = match page {
            Page::Battle => battle.as_ref().map_or("", BattleScreen::hint),
            Page::Disconnected => "Returning to the lobby...",
            Page::Online if online.room.is_some() => {
                "[Left][Up][Down][Right] Choose fighter   [Enter] Select or start   [Space] Ready   [Esc] Leave room"
            }
            Page::Online if online.down.is_some() => "[Enter] Try again   [Esc] Back",
            Page::Online if !online.connected => "[Enter] Connect   [Esc] Back",
            Page::Online => {
                "[Tab] Change input   [Enter] Create or join   [1]-[5] Public room   [Esc] Back"
            }
            Page::Selection => {
                "[Left][Up][Down][Right] Preview   [Enter] Confirm   [Space] Start   [F] Reset   Or click a fighter twice"
            }
            Page::Menu => "[Enter] Play   [V] Options   [C] Credits   [N] Lobby",
            Page::Play => "[O] Offline play   [N] Online play   [Esc] Back",
            Page::Options | Page::Credits => "[Esc] Back",
        };
        ui.keyline(
            hint,
            Rect::new(16., 776., W - 32., 24.),
            &ui.menu_font,
            16,
            WHITE,
            20.,
        );
        while get_char_pressed().is_some() {}
        next_frame().await;
    }
}
