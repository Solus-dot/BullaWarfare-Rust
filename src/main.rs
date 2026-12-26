mod assets;
#[cfg_attr(target_arch = "wasm32", path = "net_web.rs")]
mod net;
mod storage;
#[cfg(target_arch = "wasm32")]
mod web;

use bulla_warfare::battle::{Battle, Character, Move, load_characters};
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
const ACCENT: Color = Color::from_rgba(255, 200, 87, 255);
const TEXT_ACCENT: Color = Color::from_rgba(125, 73, 28, 255);
const MINT: Color = Color::from_rgba(128, 224, 177, 255);
const CORAL: Color = Color::from_rgba(255, 143, 143, 255);
const MUTED: Color = Color::from_rgba(81, 91, 111, 255);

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
    font: Font,
    menu_font: Font,
    title_font: Font,
}

impl Ui {
    fn text(&self, s: &str, x: f32, y: f32, size: u16, color: Color) {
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

    fn centered(&self, text: &str, rect: Rect, font: &Font, size: u16, color: Color) {
        // Pixelify Sans draws '*' as a single dot, which reads as an apostrophe.
        let font = if text.contains('*') {
            &self.menu_font
        } else {
            font
        };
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
            let advance = measure_text(text, Some(&self.title_font), letter_size, 1.).width;
            (letter_size, advance * stretch + bold)
        };
        let mut buffer = [0; 4];
        let width: f32 = NAME.chars().map(|c| letter(c, &mut buffer).1).sum();
        let cap = measure_text("B", Some(&self.title_font), size, 1.).offset_y;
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
                        font: Some(&self.title_font),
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
        self.centered(label, face, &self.font, if primary { 32 } else { 26 }, INK);
        if (primary || hovered) && face.w >= 250. {
            let step = if ((get_time() * 4.) as u64).is_multiple_of(2) {
                0.
            } else {
                2.
            };
            self.centered(
                ">",
                Rect::new(face.x + 14. + step, face.y, 40., face.h),
                &self.font,
                26,
                INK,
            );
            self.centered(
                "<",
                Rect::new(face.right() - 54. - step, face.y, 40., face.h),
                &self.font,
                26,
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
                if measure_text(&next, Some(&self.font), size, 1.).width > width && !line.is_empty()
                {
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

    fn wrap(&self, s: &str, rect: Rect, size: u16) {
        let mut size = size;
        let lines = loop {
            let lines = self.wrapped_lines(s, rect.w, size);
            if lines.len() as f32 * f32::from(size) * 1.15 <= rect.h || size <= 16 {
                break lines;
            }
            size -= 1;
        };
        for (row, line) in lines.iter().enumerate() {
            let y = rect.y + f32::from(size) + row as f32 * f32::from(size) * 1.15;
            if y > rect.bottom() {
                break;
            }
            self.text(line, rect.x, y, size, INK);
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
                self.centered(
                    &c.name,
                    Rect::new(rect.x, rect.bottom() - 22., rect.w, 20.),
                    &self.font,
                    16,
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
                    self.text(
                        &format!("P{}", player + 1),
                        badge.x + 3.,
                        badge.y + 13.,
                        12,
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

    fn move_button(&self, rect: Rect, m: &Move, index: usize) -> bool {
        let hovered = Self::hovered(rect);
        let held = hovered && is_mouse_button_down(MouseButton::Left);
        let y = rect.y + if held { 3. } else { 0. };
        self.frame(
            Rect::new(rect.x, y, rect.w, rect.h),
            if hovered { ACCENT } else { CREAM },
            if hovered { ACCENT } else { EDGE },
        );
        self.centered(
            &(index + 1).to_string(),
            Rect::new(rect.x + 10., y + 12., 32., 28.),
            &self.menu_font,
            16,
            INK,
        );
        self.centered(
            &m.name,
            Rect::new(rect.x + 42., y + 8., rect.w - 60., 34.),
            &self.font,
            26,
            INK,
        );
        let mut stats = Vec::new();
        if m.damaging {
            stats.push(format!("Power {}", m.damage));
        }
        if m.true_damage > 0 {
            stats.push(format!("True damage {}", m.true_damage));
        }
        if m.healing && m.heal > 0 {
            stats.push(format!("Heal {}%", m.heal));
        }
        if m.healing && m.opp_heal > 0 {
            stats.push(format!("Foe heals {}%", m.opp_heal));
        }
        if m.outcomes.is_empty() {
            if m.stat_change {
                for (label, value) in [
                    ("ATK", m.self_attack),
                    ("DEF", m.self_defense),
                    ("Foe ATK", m.opp_attack),
                    ("Foe DEF", m.opp_defense),
                ] {
                    if value != 0 {
                        stats.push(format!("{label} {value:+}"));
                    }
                }
            }
            if m.flinch > 0 {
                stats.push(format!("Flinch {}%", m.flinch));
            }
        } else {
            stats.push("Random effect".into());
        }
        stats.push(format!("Hit {}%", m.accuracy));
        if m.recoil > 0. {
            stats.push(format!("Recoil {:.0}%", m.recoil * 100.));
        }
        if m.recharge {
            stats.push("Recharge".into());
        }
        let width = (rect.w - 36.) / stats.len() as f32;
        for (slot, text) in stats.iter().enumerate() {
            let badge = Rect::new(rect.x + 18. + slot as f32 * width, y + 48., width - 4., 25.);
            draw_rectangle(
                badge.x,
                badge.y,
                badge.w,
                badge.h,
                Color::new(0.12, 0.20, 0.29, 0.09),
            );
            self.centered(text, badge, &self.menu_font, 13, INK);
        }
        (hovered && is_mouse_button_pressed(MouseButton::Left))
            || is_key_pressed([KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4][index])
    }

    fn move_tooltip(&self, m: &Move) {
        let lines = self.wrapped_lines(&m.description, 308., 20);
        let height = 55. + lines.len() as f32 * 23.;
        let mouse = mouse_position();
        let pointer = vec2(mouse.0 * W / screen_width(), mouse.1 * H / screen_height());
        let x = if pointer.x + 18. + 340. > W - 12. {
            pointer.x - 358.
        } else {
            pointer.x + 18.
        };
        let y = if pointer.y - height - 14. >= 12. {
            pointer.y - height - 14.
        } else {
            pointer.y + 18.
        };
        let rect = Rect::new(
            x.clamp(12., W - 352.),
            y.clamp(12., H - height - 32.),
            340.,
            height,
        );
        self.panel(rect);
        draw_rectangle(rect.x, rect.y, rect.w, 3., ACCENT);
        self.centered(
            &m.name,
            Rect::new(rect.x + 8., rect.y + 10., rect.w - 16., 27.),
            &self.font,
            22,
            TEXT_ACCENT,
        );
        for (row, line) in lines.iter().enumerate() {
            self.text(line, rect.x + 16., rect.y + 55. + row as f32 * 23., 20, INK);
        }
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
            Rect::new(controls.x, controls.y, 80., controls.h),
            "< Move",
            false,
            true,
            keys[0],
        ) {
            *index = (*index + 3) % 4;
        }
        if self.button(
            Rect::new(controls.right() - 96., controls.y, 96., controls.h),
            "Move >",
            false,
            true,
            keys[1],
        ) {
            *index = (*index + 1) % 4;
        }
        let m = &c.moves[*index];
        self.centered(
            &m.name,
            Rect::new(controls.x + 88., controls.y, 276., controls.h),
            &self.font,
            23,
            INK,
        );
        self.wrap(&m.description, description, 21);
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
        self.centered(
            label,
            face,
            &self.font,
            24,
            if enabled { INK } else { MUTED },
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
        ui.centered(
            if self.confirmed[1] {
                "Both players ready. Start your battle."
            } else if player == 0 {
                "01  /  Player 1: choose your fighter"
            } else {
                "02  /  Player 2: choose your fighter"
            },
            Rect::new(40., 78., 1020., 40.),
            &ui.font,
            28,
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
            ui.panel(Rect::new(x, 315., 500., 350.));
            if !self.previewed[p] {
                ui.centered(
                    &format!("Player {}: Choose a Character", p + 1),
                    Rect::new(x + 16., 325., 468., 48.),
                    &ui.font,
                    28,
                    INK,
                );
                continue;
            }
            ui.centered(
                &format!(
                    "P{}  {}{}",
                    p + 1,
                    c.name,
                    if self.confirmed[p] {
                        " / Confirmed"
                    } else {
                        ""
                    }
                ),
                Rect::new(x + 16., 323., 468., 36.),
                &ui.font,
                26,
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
                    "Confirm  /  Enter"
                },
                self.confirmed[p],
                !self.confirmed[p] && p == player,
                Some(if p == 0 { KeyCode::Q } else { KeyCode::P }),
            ) {
                self.confirmed[p] = true;
            }
            ui.move_preview(
                c,
                &mut self.moves[p],
                Rect::new(x + 16., 491., 468., 42.),
                Rect::new(x + 16., 544., 465., 110.),
                [
                    Some(if p == 0 { KeyCode::A } else { KeyCode::J }),
                    Some(if p == 0 { KeyCode::D } else { KeyCode::L }),
                ],
            );
        }
        if ui.button(
            Rect::new(40., 694., 230., 48.),
            "F  Reset Selections",
            false,
            true,
            Some(KeyCode::F),
        ) {
            *self = Self::new();
        }
        ui.button(
            Rect::new(650., 694., 410., 48.),
            "Space  Start Battle",
            false,
            self.confirmed.iter().all(|c| *c),
            Some(KeyCode::Space),
        )
    }
}

fn hud(ui: &Ui, b: &Battle, roster: &[Character], p: usize, x: f32, choosing: bool, hp: f32) {
    let f = &b.fighters[p];
    let c = &roster[f.character];
    ui.panel(Rect::new(x, 90., 410., 110.));
    draw_rectangle(x + 8., 97., 4., 24., if p == 0 { MINT } else { CORAL });
    ui.text(
        &format!("P{}  {}", p + 1, c.name),
        x + 16.,
        120.,
        28,
        if choosing && b.turn == p {
            TEXT_ACCENT
        } else {
            INK
        },
    );
    ui.centered(
        &format!("{} / {} HP", f.hp, c.max_hp),
        Rect::new(x + 230., 100., 180., 28.),
        &ui.menu_font,
        18,
        INK,
    );
    let fraction = hp / c.max_hp as f32;
    draw_rectangle(x + 16., 134., 378., 14., INK);
    draw_rectangle(
        x + 16.,
        134.,
        378. * fraction,
        14.,
        if fraction > 0.5 {
            MINT
        } else if fraction > 0.2 {
            ACCENT
        } else {
            CORAL
        },
    );
    for (offset, label, value, stage, up, down) in [
        (
            16.,
            "ATK",
            f.attack(roster),
            f.attack_stage,
            "AttackIncrease",
            "AttackDecrease",
        ),
        (
            188.,
            "DEF",
            f.defense(roster),
            f.defense_stage,
            "DefenseIncrease",
            "DefenseDecrease",
        ),
    ] {
        ui.centered(
            &format!("{label} {value}"),
            Rect::new(x + offset - 12., 156., 102., 25.),
            &ui.menu_font,
            16,
            INK,
        );
        if stage != 0 {
            let rect = Rect::new(x + offset + 88., 156., 25., 25.);
            ui.image(
                &format!(
                    "assets/ui/BuffIcons/{}.png",
                    if stage > 0 { up } else { down }
                ),
                rect,
                false,
                WHITE,
            );
            ui.centered(
                &format!("{stage:+}"),
                Rect::new(rect.right() - 5., 156., 56., 25.),
                &ui.menu_font,
                16,
                if stage > 0 {
                    Color::from_rgba(30, 107, 74, 255)
                } else {
                    Color::from_rgba(169, 48, 57, 255)
                },
            );
        }
    }
    if f.recharge {
        let rect = Rect::new(x + 366., 156., 28., 28.);
        ui.image("assets/ui/BuffIcons/Cooldown.png", rect, false, WHITE);
    }
    if f.flinching {
        ui.text("Flinch", x + 325., 198., 16, TEXT_ACCENT);
    }
}

struct Online {
    endpoint: String,
    name: String,
    room_name: String,
    code: String,
    private: bool,
    connection: Option<net::Connection>,
    connected: bool,
    status: String,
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
        let saved = storage::load("online.json")
            .and_then(|s| serde_json::from_str::<(String, String)>(&s).ok())
            .filter(|(endpoint, name)| {
                endpoint.len() <= 200 && bulla_warfare::protocol::valid_name(name)
            });
        let (endpoint, name) = saved.unwrap_or_else(|| (DEFAULT_SERVER.into(), "Player".into()));
        Self {
            endpoint: std::env::var("BULLAWARFARE_SERVER").unwrap_or(endpoint),
            name,
            room_name: "BullaWarfare".into(),
            code: String::new(),
            private: false,
            connection: None,
            connected: false,
            status: String::new(),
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
        while measure_text(shown, Some(&ui.font), 25, 1.).width > rect.w - 32. {
            shown = &shown[shown.chars().next().map_or(0, char::len_utf8)..];
        }
        let bounds = measure_text(shown, Some(&ui.font), 25, 1.);
        let baseline = rect.y + (rect.h - bounds.height) / 2. + bounds.offset_y;
        ui.text(shown, rect.x + 14., baseline.round(), 25, INK);
        if *focus == field && get_time() % 1. < 0.5 {
            let x = rect.x + 16. + measure_text(shown, Some(&ui.font), 25, 1.).width;
            draw_rectangle(x, rect.y + (rect.h - 25.) / 2., 2., 25., INK);
        }
    }
    fn draw(&mut self, ui: &Ui, roster: &[Character]) {
        let previous = (self.endpoint.clone(), self.name.clone());
        if is_key_pressed(KeyCode::Tab) {
            self.focus = if self.connected {
                match self.focus {
                    3 => 4,
                    4 => 0,
                    _ => 3,
                }
            } else {
                match self.focus {
                    1 => 2,
                    2 => 0,
                    _ => 1,
                }
            };
        }
        if !self.connected {
            let panel = Rect::new(180., 160., 740., 500.);
            let content = Rect::new(panel.x + 40., panel.y, panel.w - 80., panel.h);
            ui.panel(panel);
            ui.centered(
                "Play Together",
                Rect::new(content.x, panel.y + 28., content.w, 48.),
                &ui.font,
                26,
                TEXT_ACCENT,
            );
            ui.text("Lobby Server", content.x, panel.y + 110., 28, INK);
            Self::input(
                ui,
                Rect::new(content.x, panel.y + 125., content.w, 45.),
                &mut self.endpoint,
                &mut self.focus,
                1,
                200,
            );
            ui.text(
                "Player Name (15 Characters)",
                content.x,
                panel.y + 210.,
                28,
                INK,
            );
            Self::input(
                ui,
                Rect::new(content.x, panel.y + 225., content.w, 45.),
                &mut self.name,
                &mut self.focus,
                2,
                15,
            );
            ui.centered(
                "Connect to the same lobby as your friend.",
                Rect::new(content.x, panel.y + 410., content.w, 42.),
                &ui.font,
                24,
                MUTED,
            );
            if ui.button(
                Rect::new(panel.x + (panel.w - 360.) / 2., panel.y + 320., 360., 52.),
                if self.connection.is_some() {
                    "Connecting..."
                } else {
                    "Enter  Connect"
                },
                false,
                self.connection.is_none(),
                Some(KeyCode::Enter),
            ) {
                if bulla_warfare::protocol::valid_name(&self.name) {
                    self.status = "Connecting to the lobby server...".into();
                    self.connection = Some(net::Connection::connect(
                        self.endpoint.clone(),
                        self.name.clone(),
                    ));
                } else {
                    self.status = "Enter a player name".into();
                }
            }
        } else if let Some(room) = self.room.clone() {
            ui.centered(
                &format!("{} / Code: {}", room.name, room.code),
                Rect::new(40., 78., 1020., 48.),
                &ui.font,
                32,
                ACCENT,
            );
            match room.phase {
                Phase::Lobby => {
                    ui.panel(Rect::new(180., 150., 740., 390.));
                    ui.centered(
                        if room.players[1].is_none() {
                            "Share the code above to invite a friend."
                        } else if self.seat == 0 {
                            "Both players are here. Start character selection."
                        } else {
                            "Waiting for the host to start character selection."
                        },
                        Rect::new(220., 160., 660., 40.),
                        &ui.font,
                        24,
                        MUTED,
                    );
                    for p in 0..2 {
                        ui.centered(
                            &format!(
                                "{}: {}",
                                if p == 0 { "Host" } else { "Guest" },
                                room.players[p]
                                    .as_deref()
                                    .unwrap_or("Waiting for a player...")
                            ),
                            Rect::new(220., 205. + p as f32 * 55., 660., 44.),
                            &ui.font,
                            32,
                            INK,
                        );
                    }
                    if ui.button(
                        Rect::new(370., 350., 360., 52.),
                        "Enter  Start Game",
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
                        ui.panel(Rect::new(x, 330., 500., 340.));
                        ui.centered(
                            &format!(
                                "{} / {}",
                                room.players[p].as_deref().unwrap_or("Player"),
                                if room.ready[p] { "Ready" } else { "Not ready" }
                            ),
                            Rect::new(x + 16., 338., 468., 38.),
                            &ui.font,
                            28,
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
                            ui.centered(
                                &c.name,
                                Rect::new(x + 160., 380., 324., 45.),
                                &ui.font,
                                28,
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
                                Rect::new(x + 16., 515., 468., 40.),
                                Rect::new(x + 16., 562., 468., 100.),
                                [None; 2],
                            );
                        }
                    }
                    if room.phase == Phase::Countdown {
                        ui.centered(
                            &format!("Starting in {}...", self.countdown),
                            Rect::new(40., 690., 1020., 52.),
                            &ui.font,
                            36,
                            ACCENT,
                        );
                    } else if ui.button(
                        Rect::new(370., 690., 360., 52.),
                        if room.ready[self.seat] {
                            "Space  Not Ready"
                        } else {
                            "Space  Ready"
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
                Rect::new(750., 20., 180., 40.),
                "Esc  Leave Room",
                false,
                true,
                Some(KeyCode::Escape),
            ) {
                self.send(Request::Leave);
            }
        } else {
            ui.panel(Rect::new(24., 95., 505., 180.));
            ui.panel(Rect::new(544., 95., 532., 180.));
            ui.text("Room Name", 40., 135., 25, INK);
            Self::input(
                ui,
                Rect::new(40., 145., 470., 45.),
                &mut self.room_name,
                &mut self.focus,
                3,
                15,
            );
            if ui.button(
                Rect::new(40., 205., 225., 45.),
                if self.private {
                    "Private room"
                } else {
                    "Public room"
                },
                self.private,
                true,
                None,
            ) {
                self.private = !self.private;
            }
            if ui.button(
                Rect::new(285., 205., 225., 45.),
                "Enter  Create Room",
                false,
                true,
                (self.focus != 4).then_some(KeyCode::Enter),
            ) {
                self.send(Request::Create {
                    name: self.room_name.trim().to_owned(),
                    private: self.private,
                });
            }
            ui.text("Join with a six-character code", 560., 135., 25, INK);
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
                "Enter  Join Room",
                false,
                self.code.len() == 6,
                (self.focus == 4).then_some(KeyCode::Enter),
            ) {
                self.send(Request::Join {
                    code: self.code.clone(),
                });
            }
            self.code = self.code.trim().to_ascii_uppercase();
            ui.text("Open Rooms", 40., 320., 32, ACCENT);
            if self.rooms.is_empty() {
                ui.panel(Rect::new(40., 350., 1020., 180.));
                ui.centered(
                    "No open rooms yet",
                    Rect::new(64., 385., 972., 45.),
                    &ui.font,
                    32,
                    INK,
                );
                ui.centered(
                    "Create a room, or ask your friend for a join code.",
                    Rect::new(64., 439., 972., 40.),
                    &ui.font,
                    24,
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
                Rect::new(40., 630., 240., 45.),
                "Previous Rooms",
                false,
                self.list_page > 0,
                None,
            ) {
                self.list_page -= 1;
            }
            if ui.button(
                Rect::new(820., 630., 240., 45.),
                "Next Rooms",
                false,
                (self.list_page + 1) * 5 < self.rooms.len(),
                None,
            ) {
                self.list_page += 1;
            }
        }
        if previous != (self.endpoint.clone(), self.name.clone())
            && bulla_warfare::protocol::valid_name(&self.name)
        {
            match serde_json::to_string(&(&self.endpoint, &self.name)) {
                Ok(text) => storage::save("online.json", &text),
                Err(error) => eprintln!("Cannot encode connection details: {error}"),
            }
        }
        if !self.status.is_empty() {
            draw_rectangle(40., 744., 1020., 28., PANEL);
            ui.centered(
                &self.status,
                Rect::new(52., 744., 996., 28.),
                &ui.font,
                21,
                INK,
            );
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
    ui.centered(
        "Left / Right: Adjust Volume",
        Rect::new(rect.x, rect.y + 140., rect.w, 35.),
        &ui.font,
        24,
        MUTED,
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
    let font =
        match load_ttf_font_from_bytes(include_bytes!("../assets/fonts/PixelifySans-Bold.ttf")) {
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
    let title_font =
        match load_ttf_font_from_bytes(include_bytes!("../assets/fonts/Jersey25-Regular.ttf")) {
            Ok(font) => font,
            Err(error) => {
                eprintln!("Cannot load title font: {error}");
                return;
            }
        };
    let mut ui = Ui {
        textures,
        font,
        menu_font,
        title_font,
    };
    ui.font.set_filter(FilterMode::Nearest);
    ui.menu_font.set_filter(FilterMode::Nearest);
    ui.title_font.set_filter(FilterMode::Nearest);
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
    let mut battle: Option<Battle> = None;
    let mut message = 0;
    let mut reading = false;
    let mut effect_pending = false;
    let mut message_started = get_time();
    let mut paused = false;
    let mut online = Online::new();
    let mut previous_hp = [0; 2];
    let mut displayed_hp = [0; 2];
    let mut flash = [-1.0_f64; 2];
    let mut flash_kind = [0_i8; 2];
    let mut hp_started = [-1_f64; 2];
    let mut battle_started = get_time();
    let mut idle_next = 0.;
    let mut idle_offset = [Vec2::ZERO; 2];
    let mut menu_started = get_time();
    let mut was_menu_scene = true;
    let mut disconnected_until = 0.;
    loop {
        while let Some(event) = online.connection.as_ref().and_then(net::Connection::poll) {
            let event = match event {
                Ok(event) => event,
                Err(error) => {
                    if page == Page::Battle || online.room.is_some() {
                        page = Page::Disconnected;
                        disconnected_until = get_time() + 2.;
                        battle = None;
                        paused = false;
                    }
                    online.status = error;
                    online.connection = None;
                    online.connected = false;
                    online.room = None;
                    break;
                }
            };
            match event {
                Event::Welcome => {
                    online.connected = true;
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
                        reading = false;
                        paused = false;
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
                    battle = Some(Battle::new(selected, &roster));
                    selection.selected = selected;
                    previous_hp = selected.map(|i| roster[i].max_hp);
                    displayed_hp = previous_hp;
                    page = Page::Battle;
                    reading = false;
                    message = 0;
                    paused = false;
                }
                Event::Battle {
                    round,
                    battle: state,
                } if online.room.as_ref().is_some_and(|r| {
                    state.valid_snapshot(&roster, r.selected) && round == r.round + 1
                }) =>
                {
                    battle = Some(state);
                    message = 0;
                    reading = true;
                    effect_pending = true;
                    message_started = get_time();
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
                    paused = false;
                }
                Event::Error { message: error } => {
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
        } else {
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
                        "Two Players, One Keyboard",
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
                    ui.centered(
                        label,
                        Rect::new(x - 100., 510. + offset, 360., 45.),
                        &ui.font,
                        24,
                        INK,
                    );
                    ui.centered(
                        note,
                        Rect::new(x - 100., 562. + offset, 360., 35.),
                        &ui.font,
                        25,
                        INK,
                    );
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
                ui.centered(
                    "Options",
                    Rect::new(panel.x, panel.y + 26., panel.w, 48.),
                    &ui.font,
                    28,
                    TEXT_ACCENT,
                );
                volume_control(
                    &ui,
                    &mut volume,
                    Rect::new(panel.x + 40., panel.y + 120., panel.w - 80., 190.),
                );
                ui.centered(
                    "Volume Is Saved Automatically",
                    Rect::new(panel.x, panel.y + 350., panel.w, 35.),
                    &ui.font,
                    24,
                    MUTED,
                );
            }
            Page::Credits => {
                let panel = Rect::new(220., 215., 660., 500.);
                ui.panel(panel);
                ui.centered(
                    "Credits",
                    Rect::new(panel.x, panel.y + 24., panel.w, 45.),
                    &ui.font,
                    28,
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
                    ui.centered(
                        role,
                        Rect::new(panel.x + 32., y, panel.w - 64., 30.),
                        &ui.font,
                        22,
                        MUTED,
                    );
                    ui.centered(
                        name,
                        Rect::new(panel.x + 32., y + 32., panel.w - 64., 36.),
                        &ui.font,
                        28,
                        INK,
                    );
                }
            }
            Page::Online => online.draw(&ui, &roster),
            Page::Disconnected => {
                draw_rectangle(0., 0., W, H, Color::new(0., 0., 0., 0.55));
                ui.panel(Rect::new(200., 270., 700., 230.));
                ui.centered(
                    &online.status,
                    Rect::new(224., 300., 652., 70.),
                    &ui.font,
                    30,
                    TEXT_ACCENT,
                );
                ui.centered(
                    "Returning to Lobby...",
                    Rect::new(224., 390., 652., 50.),
                    &ui.font,
                    28,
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
                if is_key_pressed(KeyCode::Escape) {
                    paused = !paused;
                }
                if paused {
                    message_started += f64::from(get_frame_time());
                    battle_started += f64::from(get_frame_time());
                    idle_next += f64::from(get_frame_time());
                    for start in &mut hp_started {
                        *start += f64::from(get_frame_time());
                    }
                    for until in &mut flash {
                        *until += f64::from(get_frame_time());
                    }
                }
                if let Some(b) = &mut battle {
                    ui.image(
                        "assets/ui/BattleScene/BGs/Corvid.png",
                        Rect::new(0., 205., W, 300.),
                        false,
                        WHITE,
                    );
                    let networked = online.room.is_some();
                    let mut visible_battle = b.clone();
                    if reading {
                        visible_battle
                            .fighters
                            .clone_from(&b.message_states[message]);
                    }
                    for p in 0..2 {
                        let hp = visible_battle.fighters[p].hp;
                        if displayed_hp[p] != hp {
                            previous_hp[p] = displayed_hp[p];
                            displayed_hp[p] = hp;
                            hp_started[p] = get_time();
                        }
                        if reading && effect_pending && b.message_flashes[message][p] != 0 {
                            flash_kind[p] = b.message_flashes[message][p];
                            flash[p] = get_time() + 0.6;
                        }
                    }
                    effect_pending = false;
                    let introduction = !networked
                        && reading
                        && b.messages[0].starts_with("An intense battle between ");
                    if !paused && !networked && !introduction && get_time() >= idle_next {
                        for offset in &mut idle_offset {
                            *offset = vec2(rand::gen_range(-0.1, 0.1), rand::gen_range(-0.1, 0.1))
                                * (H / 11.);
                        }
                        idle_next = get_time() + 0.8;
                    }
                    let choosing = !paused && !reading && b.winner.is_none() && !networked;
                    for p in 0..2 {
                        hud(
                            &ui,
                            &visible_battle,
                            &roster,
                            p,
                            if p == 0 { 40. } else { 650. },
                            choosing,
                            {
                                let steps =
                                    ((get_time() - hp_started[p]) / 0.14).floor() as f32 + 1.;
                                let progress = (steps / 5.).clamp(0., 1.);
                                previous_hp[p] as f32
                                    + (displayed_hp[p] - previous_hp[p]) as f32 * progress
                            },
                        );
                        let remaining = if networked {
                            0.
                        } else {
                            (5.25
                                - (((get_time() - battle_started) / 0.2).floor() as f32 + 1.)
                                    * 0.25)
                                .max(0.)
                        };
                        let entry = remaining * (H / 11.) * if p == 0 { -1. } else { 1. };
                        let x = if p == 0 { 120. } else { 724. } + entry;
                        ui.image(
                            "assets/ui/BattleScene/BattleStation.png",
                            Rect::new(x - 15., 455., 286., 45.),
                            false,
                            WHITE,
                        );
                        if choosing && b.turn == p {
                            draw_rectangle(x + 48., 496., 160., 4., ACCENT);
                        }
                        let f = &visible_battle.fighters[p];
                        let phase = ((get_time() - (flash[p] - 0.6)) / 0.2).floor() as i32;
                        let tint = if get_time() < flash[p] && (phase == 0 || phase == 2) {
                            if flash_kind[p] < 0 { RED } else { GREEN }
                        } else {
                            WHITE
                        };
                        let bob = if networked || introduction {
                            Vec2::ZERO
                        } else {
                            idle_offset[p]
                        };
                        ui.image(
                            &roster[f.character].sprite,
                            Rect::new(x + bob.x, 208. + bob.y, 256., 256.),
                            false,
                            tint,
                        );
                    }
                    ui.panel(Rect::new(
                        40.,
                        510.,
                        1020.,
                        if !reading && b.winner.is_none() {
                            250.
                        } else {
                            165.
                        },
                    ));
                    if !paused {
                        if reading {
                            ui.text(
                                &format!("Battle Log {}/{}", message + 1, b.messages.len()),
                                56.,
                                536.,
                                22,
                                TEXT_ACCENT,
                            );
                            let text = &b.messages[message];
                            let elapsed = get_time() - message_started;
                            let visible = if networked {
                                text.chars().count()
                            } else {
                                (elapsed / 0.05) as usize + 1
                            };
                            let shown: String = text.chars().take(visible).collect();
                            ui.wrap(&shown, Rect::new(56., 546., 985., 120.), 24);
                            let duration = if networked {
                                if message + 1 == b.messages.len() && b.winner.is_none() {
                                    2.0
                                } else {
                                    1.0
                                }
                            } else {
                                text.chars().count() as f64 * 0.05 + 2.0
                            };
                            if !networked
                                && !introduction
                                && visible < text.chars().count()
                                && is_key_pressed(KeyCode::Space)
                            {
                                // Unity skips the reveal and its first wait, then waits one second.
                                message_started =
                                    get_time() - text.chars().count() as f64 * 0.05 - 1.0;
                            }
                            if elapsed >= duration {
                                message += 1;
                                effect_pending = true;
                                message_started = get_time();
                                if message == b.messages.len() {
                                    reading = false;
                                }
                            }
                        } else if let Some(winner) = b.winner {
                            let text = format!(
                                "{} ({}) has Won!",
                                roster[b.fighters[winner].character].name,
                                if networked {
                                    online
                                        .room
                                        .as_ref()
                                        .and_then(|r| r.players[winner].clone())
                                        .unwrap_or_else(|| "Player".into())
                                } else {
                                    format!("Player {}", winner + 1)
                                }
                            );
                            if !networked && is_key_pressed(KeyCode::Space) {
                                message_started = get_time() - text.chars().count() as f64 * 0.05;
                            }
                            let shown: String = text
                                .chars()
                                .take(if networked {
                                    text.chars().count()
                                } else {
                                    ((get_time() - message_started) / 0.05) as usize + 1
                                })
                                .collect();
                            let bounds = measure_text(&text, Some(&ui.font), 36, 1.);
                            ui.text(
                                &shown,
                                550. - bounds.width / 2.,
                                583. + bounds.offset_y - bounds.height / 2.,
                                36,
                                TEXT_ACCENT,
                            );
                            if networked {
                                if ui.button(
                                    Rect::new(370., 700., 360., 52.),
                                    "Space  Return to Lobby",
                                    false,
                                    true,
                                    Some(KeyCode::Space),
                                ) {
                                    online.send(Request::ReturnLobby);
                                }
                            } else {
                                if ui.button(
                                    Rect::new(40., 700., 320., 52.),
                                    "R  Rematch",
                                    false,
                                    true,
                                    Some(KeyCode::R),
                                ) {
                                    start_local_battle = true;
                                }
                                if ui.button(
                                    Rect::new(390., 700., 320., 52.),
                                    "X  Character Select",
                                    false,
                                    true,
                                    Some(KeyCode::X),
                                ) {
                                    page = Page::Selection;
                                    selection = Selection::new();
                                }
                                if ui.button(
                                    Rect::new(740., 700., 320., 52.),
                                    "Z  Main Menu",
                                    false,
                                    true,
                                    Some(KeyCode::Z),
                                ) {
                                    page = Page::Menu;
                                }
                            }
                        } else {
                            let actor = if networked { online.seat } else { b.turn };
                            let c = &roster[b.fighters[actor].character];
                            let waiting = networked
                                && online.room.as_ref().is_some_and(|r| r.submitted[actor]);
                            ui.text(
                                &if networked {
                                    format!("{}, pick your move.", online.name)
                                } else {
                                    format!("Player {}'s Turn: Choose an action.", actor + 1)
                                },
                                56.,
                                541.,
                                28,
                                TEXT_ACCENT,
                            );
                            if waiting {
                                ui.centered(
                                    "Waiting for opponent...",
                                    Rect::new(56., 563., 988., 80.),
                                    &ui.font,
                                    32,
                                    INK,
                                );
                            } else {
                                let mut chosen = None;
                                let mut hovered_move = None;
                                for (i, m) in c.moves.iter().enumerate() {
                                    let rect = Rect::new(
                                        40. + (i % 2) as f32 * 520.,
                                        562. + (i / 2) as f32 * 98.,
                                        500.,
                                        88.,
                                    );
                                    if ui.move_button(rect, m, i) {
                                        chosen = Some(i);
                                    }
                                    if Ui::hovered(rect) {
                                        hovered_move = Some(m);
                                    }
                                }
                                // Draw last so every button stays behind the floating description.
                                if let Some(m) = hovered_move {
                                    ui.move_tooltip(m);
                                }
                                if let Some(i) = chosen {
                                    if networked {
                                        let round = online.room.as_ref().map_or(0, |r| r.round);
                                        if online.send(Request::Move { round, index: i })
                                            && let Some(room) = &mut online.room
                                        {
                                            room.submitted[actor] = true;
                                        }
                                    } else {
                                        b.act(i, &roster, |max| rand::gen_range(0, max));
                                        message = 0;
                                        reading = true;
                                        effect_pending = true;
                                        message_started = get_time();
                                    }
                                }
                            }
                        }
                    } else {
                        draw_rectangle(0., 0., W, H, Color::new(0., 0., 0., 0.7));
                        ui.panel(Rect::new(180., 150., 740., 500.));
                        ui.centered(
                            "Paused",
                            Rect::new(180., 180., 740., 60.),
                            &ui.font,
                            30,
                            TEXT_ACCENT,
                        );
                        volume_control(&ui, &mut volume, Rect::new(220., 235., 660., 155.));
                        if ui.button(
                            Rect::new(370., 410., 360., 50.),
                            "Space  Resume",
                            false,
                            true,
                            Some(KeyCode::Space),
                        ) {
                            paused = false;
                        }
                        if ui.button(
                            Rect::new(370., 475., 360., 50.),
                            "R  Restart Battle",
                            false,
                            !networked,
                            Some(KeyCode::R),
                        ) {
                            start_local_battle = true;
                        }
                        if ui.button(
                            Rect::new(370., 540., 360., 50.),
                            "Z  Main Menu",
                            false,
                            true,
                            Some(KeyCode::Z),
                        ) {
                            page = Page::Menu;
                            paused = false;
                            if networked {
                                online.connection = None;
                                online.connected = false;
                                online.room = None;
                            }
                        }
                    }
                }
            }
        }
        if start_local_battle {
            battle = Some(Battle::new(selection.selected, &roster));
            battle_started = get_time();
            idle_next = 0.;
            idle_offset = [Vec2::ZERO; 2];
            flash = [-1.; 2];
            previous_hp = selection.selected.map(|c| roster[c].max_hp);
            displayed_hp = previous_hp;
            message = 0;
            reading = true;
            effect_pending = true;
            message_started = get_time();
            paused = false;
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
                    Rect::new(950., 20., 110., 40.),
                    "Back",
                    false,
                    true,
                    Some(KeyCode::Escape),
                )
            }
        {
            if page == Page::Online {
                online.connection = None;
                online.connected = false;
            }
            page = Page::Menu;
        }
        draw_rectangle(0., 776., W, 24., INK);
        ui.text(
            if page == Page::Battle && paused {
                "Space / Esc: resume   /   R: restart offline battle   /   Z: main menu"
            } else if page == Page::Battle {
                if !reading && battle.as_ref().is_some_and(|b| b.winner.is_some()) {
                    if online.room.is_some() { "Space: return to lobby" }
                    else { "R: rematch   /   X: character select   /   Z: main menu" }
                } else if online.room.is_some() {
                    "Moves: 1-4 / Click   /   Results advance automatically   /   Pause: Esc"
                } else {
                    "Moves: 1-4 / Click   /   Space: reveal move text   /   Pause: Esc"
                }
            } else if page == Page::Disconnected {
                "Returning to the lobby..."
            } else if page == Page::Online {
                if online.room.is_some() { "Arrows: choose fighter   /   Enter: select or start   /   Space: ready   /   Esc: leave room" }
                else { "Tab: change input   /   Enter: connect, create or join   /   1-5: public room   /   Esc: back" }
            } else if page == Page::Selection {
                "Arrows: preview   /   Enter: confirm   /   Space: start   /   F: reset   /   Or click a fighter twice"
            } else {
                if page == Page::Menu { "Enter: Play   /   V: Options   /   C: Credits   /   N: Lobby" }
                else if page == Page::Play { "O: Offline Play   /   N: Online Play   /   Esc: Back" }
                else { "Esc: Back" }
            },
            40.,
            794.,
            19,
            WHITE,
        );
        while get_char_pressed().is_some() {}
        next_frame().await;
    }
}
