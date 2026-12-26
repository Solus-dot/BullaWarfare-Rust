//! The battle page: arena, fighters, health plates, move cards, dialogue and effects.
//! Combat rules live in battle.rs; this only plays back what they report.

use crate::{ACCENT, CORAL, CREAM, H, INK, LEADING, MINT, TEXT_ACCENT, Ui, W, volume_control};
use bulla_warfare::battle::{Battle, Character, Fighter, Move};
use macroquad::prelude::*;
use std::f32::consts::PI;

const FLOOR: f32 = 500.;
/// Sprites are 32 x 32 art, so at this size one art pixel is `PIXEL` screen pixels.
const FIGHTER: f32 = 256.;
const PIXEL: f32 = 8.;
/// Fighters animate in steps, like an 8-bit game.
const FRAMES: f64 = 12.;
const CENTRES: [f32; 2] = [250., 850.];
const SPEECH: Rect = Rect {
    x: 16.,
    y: 558.,
    w: 1068.,
    h: 210.,
};
/// Seconds between a move starting and it landing.
const IMPACT: f64 = 0.22;
const TEAM: [Color; 2] = [MINT, CORAL];
const NIGHT: Color = Color::from_rgba(24, 33, 56, 255);
const NIGHT_LIGHT: Color = Color::from_rgba(43, 57, 90, 255);
const ATTACK: Color = Color::from_rgba(232, 88, 80, 255);
const HEAL: Color = Color::from_rgba(46, 170, 115, 255);
const BOOST: Color = Color::from_rgba(226, 150, 30, 255);
const WEAKEN: Color = Color::from_rgba(138, 102, 214, 255);
const GOOD: Color = Color::from_rgba(104, 232, 150, 255);
const BAD: Color = Color::from_rgba(255, 108, 108, 255);

type Icon = [&'static str; 9];
const SWORD: Icon = [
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
const HEART: Icon = [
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
const ARROW_UP: Icon = [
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
const ARROW_DOWN: Icon = [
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
const DICE: Icon = [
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

/// What the player asked for; the caller owns navigation and the network.
pub enum Action {
    Rematch,
    CharacterSelect,
    Menu,
    ReturnLobby,
    Submit(usize),
}

pub struct NetInfo<'a> {
    pub seat: usize,
    pub players: &'a [Option<String>; 2],
    pub submitted: bool,
}

/// One fighter as currently on screen, which lags the rules until a move lands.
struct Side {
    shown: Fighter,
    bar: f32,
    /// Health just lost, drawn behind the bar until it drains.
    ghost: f32,
    changed_at: f64,
    hurt_at: f64,
    healed_at: f64,
    ko_at: Option<f64>,
}

impl Side {
    fn new(fighter: &Fighter) -> Self {
        Self {
            shown: fighter.clone(),
            bar: fighter.hp as f32,
            ghost: fighter.hp as f32,
            changed_at: -10.,
            hurt_at: -10.,
            healed_at: -10.,
            ko_at: None,
        }
    }
}

struct Popup {
    text: String,
    at: Vec2,
    color: Color,
    born: f64,
    size: u16,
}

struct Particle {
    at: Vec2,
    velocity: Vec2,
    gravity: f32,
    color: Color,
    size: f32,
    dies: f64,
}

pub struct BattleScreen {
    battle: Battle,
    networked: bool,
    /// Moves (offline) or rounds (online) played so far.
    turn: u32,
    /// Seat that made the latest offline move.
    acting: usize,
    /// Seconds of unpaused time; every animation runs on this.
    clock: f64,
    message: usize,
    reading: bool,
    message_started: f64,
    impact_pending: bool,
    sides: [Side; 2],
    popups: Vec<Popup>,
    particles: Vec<Particle>,
    shake: f32,
    choosing_since: Option<f64>,
    finished_at: Option<f64>,
    paused: bool,
}

fn approach(value: f32, target: f32, step: f32) -> f32 {
    value + (target - value).clamp(-step, step)
}

/// Moves a position onto the art's pixel grid.
fn snap(value: f32) -> f32 {
    (value / PIXEL).round() * PIXEL
}

/// An ellipse built from pixel rows.
fn pixel_ellipse(x: f32, y: f32, radius: Vec2, color: Color) {
    let rows = (radius.y / PIXEL) as i32;
    for row in -rows..rows {
        let top = row as f32 * PIXEL;
        let across = (top + PIXEL / 2.) / radius.y;
        let half = snap(radius.x * (1. - across * across).max(0.).sqrt());
        draw_rectangle(x - half, y + top, half * 2., PIXEL, color);
    }
}

/// A downward arrowhead seven blocks wide, `grow` pixels of outline around each row.
fn pixel_arrow(x: f32, y: f32, block: f32, grow: f32, color: Color) {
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

fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

fn fade(color: Color, alpha: f32) -> Color {
    Color::new(color.r, color.g, color.b, alpha)
}

/// Text with a hard drop shadow, centred on `x` with its baseline at `y`.
fn banner(ui: &Ui, text: &str, x: f32, y: f32, size: u16, color: Color) {
    // Whole multiples of the font's 8-pixel grid keep every block square.
    let size = ((f32::from(size) / 8.).round().max(1.) * 8.) as u16;
    let left = x - ui.body_width(text, size) / 2.;
    let depth = (f32::from(size) / 8.).max(2.);
    ui.body(text, left + depth, y + depth, size, fade(INK, color.a));
    ui.body(text, left, y, size, color);
}

/// A coloured tag. Returns its width.
fn chip(ui: &Ui, text: &str, x: f32, y: f32, size: u16, fill: Color) -> f32 {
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
        if fill == GOOD || fill == ACCENT || fill == CREAM || fill == MINT || fill == CORAL {
            INK
        } else {
            WHITE
        },
    );
    width
}

fn chip_width(ui: &Ui, text: &str, size: u16) -> f32 {
    (measure_text(text, Some(&ui.menu_font), size, 1.).width + 14.).round()
}

fn icon(rows: &Icon, x: f32, y: f32, pixel: f32, color: Color) {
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

fn move_style(m: &Move) -> (Color, &'static Icon) {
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

fn move_tags(m: &Move) -> Vec<(String, Color)> {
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

impl BattleScreen {
    pub fn new(battle: Battle, networked: bool) -> Self {
        let sides = [
            Side::new(&battle.fighters[0]),
            Side::new(&battle.fighters[1]),
        ];
        Self {
            // Offline battles open on the introduction; online ones on the move choice.
            reading: !networked,
            impact_pending: !networked,
            battle,
            networked,
            turn: 0,
            acting: 0,
            clock: 0.,
            message: 0,
            message_started: 0.,
            sides,
            popups: Vec::new(),
            particles: Vec::new(),
            shake: 0.,
            choosing_since: None,
            finished_at: None,
            paused: false,
        }
    }

    /// The server's result for an online round.
    pub fn receive(&mut self, battle: Battle) {
        self.battle = battle;
        self.turn += 1;
        self.play();
    }

    pub fn hint(&self) -> &'static str {
        if self.paused {
            "Space / Esc: resume   /   R: restart offline battle   /   Z: main menu"
        } else if self.finished_at.is_some() {
            if self.networked {
                "Space: return to lobby"
            } else {
                "R: rematch   /   X: character select   /   Z: main menu"
            }
        } else if self.networked {
            "Moves: 1-4 / Click   /   Results advance automatically   /   Pause: Esc"
        } else {
            "Moves: 1-4 / Click   /   Space: reveal move text   /   Pause: Esc"
        }
    }

    fn play(&mut self) {
        self.message = 0;
        self.reading = true;
        self.message_started = self.clock;
        self.impact_pending = true;
    }

    fn introduction(&self) -> bool {
        !self.networked && self.reading && self.turn == 0
    }

    /// Who made the move now being narrated, if the message narrates a move.
    fn actor(&self) -> Option<usize> {
        if !self.reading || self.turn == 0 {
            None
        } else if self.networked {
            // Online rounds report the host's move, then the guest's.
            Some(self.message.min(1))
        } else {
            (self.message == 0).then_some(self.acting)
        }
    }

    fn popup(&mut self, seat: usize, row: usize, text: String, color: Color, size: u16) {
        self.popups.push(Popup {
            text,
            at: vec2(CENTRES[seat], FLOOR - 170. + row as f32 * 46.),
            color,
            born: self.clock,
            size,
        });
    }

    fn burst(&mut self, at: Vec2, color: Color, count: usize, gravity: f32) {
        for _ in 0..count {
            let angle = rand::gen_range(0., PI * 2.);
            let speed = rand::gen_range(90., 340.);
            self.particles.push(Particle {
                at,
                velocity: vec2(angle.cos(), angle.sin()) * speed,
                gravity,
                color,
                size: if rand::gen_range(0, 2) == 0 {
                    4.
                } else {
                    PIXEL
                },
                dies: self.clock + rand::gen_range(0.35, 0.75),
            });
        }
    }

    /// Shows what the current message changed: damage, healing, stages and knock-outs.
    fn land(&mut self, roster: &[Character]) {
        self.impact_pending = false;
        let states = self.battle.message_states[self.message].clone();
        let flashes = self.battle.message_flashes[self.message];
        let critical = self.battle.messages[self.message].contains("crit hit");
        for (seat, new) in states.into_iter().enumerate() {
            let old = self.sides[seat].shown.clone();
            let body = vec2(CENTRES[seat], FLOOR - 110.);
            let change = new.hp - old.hp;
            let mut row = 0;
            if change < 0 {
                self.popup(seat, row, change.to_string(), BAD, 48);
                row += 1;
                if critical {
                    self.popup(seat, row, "CRITICAL!".into(), ACCENT, 24);
                    row += 1;
                }
                self.burst(body, WHITE, 14, 500.);
                self.burst(body, ACCENT, 14, 500.);
                let share = -change as f32 / roster[new.character].max_hp as f32;
                self.shake = (7. + share * 40.).min(22.);
                self.sides[seat].hurt_at = self.clock;
            } else if change > 0 || flashes[seat] > 0 {
                let text = if change > 0 {
                    format!("+{change}")
                } else {
                    "FULL HP".into()
                };
                self.popup(seat, row, text, GOOD, 40);
                row += 1;
                self.burst(body, GOOD, 22, -260.);
                self.sides[seat].healed_at = self.clock;
            } else if flashes[seat] < 0 {
                self.sides[seat].hurt_at = self.clock;
            }
            for (label, before, after) in [
                ("ATK", old.attack_stage, new.attack_stage),
                ("DEF", old.defense_stage, new.defense_stage),
            ] {
                if before != after {
                    let (word, color) = if after > before {
                        ("UP", GOOD)
                    } else {
                        ("DOWN", BAD)
                    };
                    self.popup(seat, row, format!("{label} {word}"), color, 24);
                    row += 1;
                }
            }
            if new.flinching && !old.flinching {
                self.popup(seat, row, "FLINCH!".into(), ACCENT, 24);
            }
            if new.hp == 0 && old.hp > 0 {
                self.sides[seat].ko_at = Some(self.clock);
                self.shake = 24.;
            }
            self.sides[seat].shown = new;
            self.sides[seat].changed_at = self.clock;
        }
    }

    fn update(&mut self, roster: &[Character], dt: f32) {
        self.clock += f64::from(dt);
        if self.reading {
            let delay = if self.actor().is_some() { IMPACT } else { 0. };
            if self.impact_pending && self.clock - self.message_started >= delay {
                self.land(roster);
            }
            let length = self.battle.messages[self.message].chars().count() as f64;
            let duration = if !self.networked {
                length * 0.05 + 2.
            } else if self.message + 1 == self.battle.messages.len() && self.battle.winner.is_none()
            {
                2.
            } else {
                1.
            };
            if self.clock - self.message_started >= duration {
                if self.message + 1 == self.battle.messages.len() {
                    self.reading = false;
                } else {
                    self.message += 1;
                    self.message_started = self.clock;
                    self.impact_pending = true;
                }
            }
        }
        for side in &mut self.sides {
            let max = roster[side.shown.character].max_hp as f32;
            side.bar = approach(side.bar, side.shown.hp as f32, max * 2. * dt);
            if self.clock - side.changed_at > 0.45 {
                side.ghost = approach(side.ghost, side.bar, max * 0.8 * dt);
            }
            side.ghost = side.ghost.max(side.bar);
        }
        let now = self.clock;
        self.popups.retain(|p| now - p.born < 1.3);
        for particle in &mut self.particles {
            particle.velocity.y += particle.gravity * dt;
            particle.at += particle.velocity * dt;
        }
        self.particles.retain(|p| p.dies > now);
        self.shake = approach(self.shake, 0., 60. * dt);
        if !self.reading && self.battle.winner.is_some() {
            if self.finished_at.is_none() {
                self.finished_at = Some(self.clock);
            }
            if dt > 0. {
                let color =
                    [ACCENT, MINT, CORAL, CREAM, WEAKEN][rand::gen_range(0, 5_u32) as usize];
                self.particles.push(Particle {
                    at: vec2(rand::gen_range(0., W), -10.),
                    velocity: vec2(rand::gen_range(-40., 40.), rand::gen_range(90., 190.)),
                    gravity: 20.,
                    color,
                    size: PIXEL,
                    dies: self.clock + 5.,
                });
            }
        }
    }

    pub fn draw(
        &mut self,
        ui: &Ui,
        roster: &[Character],
        net: Option<NetInfo>,
        volume: &mut u8,
    ) -> Option<Action> {
        if is_key_pressed(KeyCode::Escape) {
            self.paused = !self.paused;
        }
        let dt = if self.paused {
            0.
        } else {
            // A tab left in the background must not skip the whole exchange on return.
            get_frame_time().min(0.1)
        };
        self.update(roster, dt);

        let submitted = net.as_ref().is_some_and(|n| n.submitted);
        let choosing = !self.reading && self.battle.winner.is_none() && !submitted;
        let chooser = net.as_ref().map_or(self.battle.turn, |n| n.seat);
        if choosing {
            self.choosing_since.get_or_insert(self.clock);
        } else {
            self.choosing_since = None;
        }

        self.arena(ui);
        for seat in 0..2 {
            self.fighter(ui, roster, seat, choosing && chooser == seat);
        }
        self.effects(ui);
        for seat in 0..2 {
            let owner = net.as_ref().and_then(|n| n.players[seat].as_deref());
            let active = (choosing && chooser == seat) || self.actor() == Some(seat);
            self.plate(ui, roster, seat, owner, active);
        }
        self.badge(ui);
        self.splashes(ui);

        if self.paused {
            return self.pause_menu(ui, volume);
        }
        if choosing {
            self.moves(ui, roster, chooser, net.is_some())
        } else if self.reading {
            self.dialogue(ui, roster);
            None
        } else if let Some(winner) = self.battle.winner {
            self.victory(ui, roster, winner, net.as_ref())
        } else {
            self.waiting(ui);
            None
        }
    }

    fn arena(&self, ui: &Ui) {
        let jolt = vec2(
            snap((self.clock as f32 * 90.).sin() * self.shake),
            snap((self.clock as f32 * 117.).cos() * self.shake),
        );
        // Oversized so a shake never uncovers an edge.
        ui.image(
            "assets/ui/BattleScene/BGs/Corvid.png",
            Rect::new(
                -26. + jolt.x,
                -90. + jolt.y,
                W + 52.,
                (W + 52.) * 220. / 320.,
            ),
            false,
            WHITE,
        );
        // Shade the sky behind the plates and the ground behind the cards.
        for band in 0..12 {
            let step = band as f32;
            draw_rectangle(0., step * 15., W, 15., fade(INK, 0.4 * (1. - step / 12.)));
            draw_rectangle(
                0.,
                FLOOR + step * 25.,
                W,
                25.,
                fade(INK, (step * 0.09).min(0.75)),
            );
        }
        for centre in CENTRES {
            // Three screen pixels per art pixel.
            ui.image(
                "assets/ui/BattleScene/BattleStation.png",
                Rect::new(centre - 132. + jolt.x, FLOOR - 40. + jolt.y, 264., 81.),
                false,
                WHITE,
            );
        }
    }

    fn fighter(&self, ui: &Ui, roster: &[Character], seat: usize, choosing: bool) {
        let side = &self.sides[seat];
        // Every pose is picked from this stepped time, never from the smooth clock.
        let time = (self.clock * FRAMES).floor() / FRAMES;
        let since = |moment: f64| (time - moment).max(0.) as f32;
        let toward = if seat == 0 { 1. } else { -1. };
        // Entrance from the side, then a two-frame idle.
        let mut offset = vec2(
            (1. - ease_out(time as f32 / 0.9)) * -520. * toward,
            if (time * 2.4 + seat as f64 * 0.5) as u64 % 2 == 0 {
                0.
            } else {
                -PIXEL
            },
        );
        let mut rotation = 0.;
        let mut tint = WHITE;
        let attacking = since(self.message_started) / 0.44;
        if self.actor() == Some(seat) && attacking < 1. {
            let swing = (attacking * PI).sin();
            offset.x += swing * 112. * toward;
            offset.y -= swing * 32.;
        }
        let hurt = since(side.hurt_at);
        if hurt < 0.5 {
            let knock = if (hurt * 12.) as u32 % 2 == 0 {
                1.
            } else {
                -1.
            };
            offset.x += knock * 24. * (1. - hurt / 0.5);
            if (hurt / 0.12) as u32 % 2 == 0 {
                tint = RED;
            }
        }
        let healed = since(side.healed_at);
        if healed < 0.6 && (healed / 0.2) as u32 % 2 == 0 {
            tint = GREEN;
        }
        if let Some(at) = side.ko_at {
            // Three frames: upright, tipping, flat. Quarter turns keep pixels square.
            let frame = (since(at) / 0.25).min(2.).floor();
            rotation = -frame * PI / 4. * toward;
            offset.y += frame * 40.;
            let dim = 1. - 0.22 * frame;
            tint = Color::new(tint.r * dim, tint.g * dim, tint.b * dim, 1.);
        } else if self.finished_at.is_some() && (time * 4.) as u64 % 2 == 0 {
            offset.y -= 32.;
        }
        let x = snap(CENTRES[seat] - FIGHTER / 2. + offset.x);
        let height = (-offset.y).max(0.);
        pixel_ellipse(
            x + FIGHTER / 2.,
            FLOOR - 4.,
            vec2(snap(104. - height * 0.6).max(56.), 16.),
            fade(INK, 0.35),
        );
        if let Some(texture) = ui
            .textures
            .get(roster[side.shown.character].sprite.as_str())
        {
            draw_texture_ex(
                texture,
                x,
                FLOOR - FIGHTER + 22. + snap(offset.y),
                tint,
                DrawTextureParams {
                    dest_size: Some(vec2(FIGHTER, FIGHTER)),
                    rotation,
                    ..Default::default()
                },
            );
        }
        if choosing {
            let y = FLOOR - FIGHTER - 24.
                + if (time * 4.) as u64 % 2 == 0 {
                    0.
                } else {
                    PIXEL
                };
            pixel_arrow(CENTRES[seat], y, PIXEL, 4., INK);
            pixel_arrow(CENTRES[seat], y, PIXEL, 0., ACCENT);
        }
    }

    fn effects(&self, ui: &Ui) {
        for p in &self.particles {
            // Half-pixel grid, so sparks stay blocky without bunching up.
            let at = (p.at / (PIXEL / 2.)).round() * (PIXEL / 2.);
            draw_rectangle(at.x, at.y, p.size, p.size, p.color);
        }
        for p in &self.popups {
            let age = (self.clock - p.born) as f32;
            // Pop in large, settle, then climb in steps and blink out.
            let grow = if age < 0.08 {
                1.4
            } else if age < 0.16 {
                1.2
            } else {
                1.
            };
            if age > 1. && (age * 12.) as u32 % 2 == 0 {
                continue;
            }
            banner(
                ui,
                &p.text,
                p.at.x,
                p.at.y - snap(ease_out(age / 1.3) * 60.),
                (f32::from(p.size) * grow) as u16,
                p.color,
            );
        }
    }

    fn plate(&self, ui: &Ui, roster: &[Character], seat: usize, owner: Option<&str>, active: bool) {
        let side = &self.sides[seat];
        let fighter = &side.shown;
        let c = &roster[fighter.character];
        let mirrored = seat == 1;
        let hurt = (self.clock - side.hurt_at) as f32;
        let jolt = if hurt < 0.3 {
            (hurt * 80.).sin() * 5.
        } else {
            0.
        };
        let rect = Rect::new(if mirrored { 634. } else { 16. } + jolt, 14., 450., 108.);
        // Positions are given for the left plate and reflected for the right one.
        let place = |from: f32, width: f32| {
            if mirrored {
                rect.right() - from - width
            } else {
                rect.x + from
            }
        };
        if active {
            let pulse = 0.55 + 0.45 * (self.clock as f32 * 5.).sin().abs();
            draw_rectangle(
                rect.x - 5.,
                rect.y - 5.,
                rect.w + 10.,
                rect.h + 10.,
                fade(ACCENT, pulse),
            );
        }
        draw_rectangle(rect.x + 5., rect.y + 7., rect.w, rect.h, fade(INK, 0.6));
        draw_rectangle(rect.x, rect.y, rect.w, rect.h, TEAM[seat]);
        draw_rectangle(rect.x + 4., rect.y + 4., rect.w - 8., rect.h - 8., NIGHT);

        let portrait = place(10., 88.);
        draw_rectangle(portrait, rect.y + 10., 88., 88., TEAM[seat]);
        draw_rectangle(portrait + 3., rect.y + 13., 82., 82., NIGHT_LIGHT);
        ui.image(
            &c.sprite,
            Rect::new(portrait + 3., rect.y + 13., 82., 82.),
            false,
            if hurt < 0.3 { RED } else { WHITE },
        );

        const TEXT_X: f32 = 110.;
        const TEXT_W: f32 = 326.;
        let tag = owner.map_or_else(|| format!("P{}", seat + 1), str::to_uppercase);
        let tag_width = chip_width(ui, &tag, 14);
        let name_size = ui.body_size(&c.name, TEXT_W - tag_width - 8., 24);
        let name_width = ui.body_width(&c.name, name_size);
        ui.body(
            &c.name,
            place(TEXT_X, name_width),
            rect.y + 35.,
            name_size,
            CREAM,
        );
        chip(
            ui,
            &tag,
            place(TEXT_X + TEXT_W - tag_width, tag_width),
            rect.y + 14.,
            14,
            TEAM[seat],
        );

        let max = c.max_hp as f32;
        let ratio = side.bar / max;
        let bar = Rect::new(place(TEXT_X, TEXT_W), rect.y + 45., TEXT_W, 26.);
        draw_rectangle(bar.x, bar.y, bar.w, bar.h, CREAM);
        draw_rectangle(bar.x + 3., bar.y + 3., bar.w - 6., bar.h - 6., INK);
        let inner = Rect::new(bar.x + 3., bar.y + 3., bar.w - 6., bar.h - 6.);
        let fill = |amount: f32, color: Color| {
            let width = inner.w * (amount / max).clamp(0., 1.);
            let x = if mirrored {
                inner.right() - width
            } else {
                inner.x
            };
            draw_rectangle(x, inner.y, width, inner.h, color);
            draw_rectangle(x, inner.y, width, 5., fade(WHITE, 0.3));
        };
        fill(side.ghost, CREAM);
        let danger = (self.clock * 6.) as u32 % 2 == 0;
        fill(
            side.bar,
            if ratio > 0.5 {
                GOOD
            } else if ratio > 0.25 {
                ACCENT
            } else if danger {
                BAD
            } else {
                ATTACK
            },
        );
        for notch in 1..10 {
            draw_rectangle(
                inner.x + inner.w * notch as f32 / 10.,
                inner.y,
                2.,
                inner.h,
                fade(INK, 0.55),
            );
        }
        let health = format!("{} / {}", side.bar.round(), c.max_hp);
        let health_width = measure_text(&health, Some(&ui.menu_font), 19, 1.).width;
        draw_text_ex(
            &health,
            place(TEXT_X, health_width),
            rect.y + 93.,
            TextParams {
                font: Some(&ui.menu_font),
                font_size: 19,
                color: CREAM,
                ..Default::default()
            },
        );
        ui.body(
            "HP",
            place(TEXT_X + TEXT_W - 32., 32.),
            rect.y + 93.,
            16,
            TEAM[seat],
        );

        // Status tags hang below the plate, and only for what differs from normal.
        let mut tags = Vec::new();
        for (label, stage) in [
            ("ATK", fighter.attack_stage),
            ("DEF", fighter.defense_stage),
        ] {
            if stage != 0 {
                tags.push((
                    format!("{label} {stage:+}"),
                    if stage > 0 { HEAL } else { BAD },
                ));
            }
        }
        if fighter.recharge {
            tags.push(("RECHARGE".into(), BOOST));
        }
        if fighter.flinching {
            tags.push(("FLINCH".into(), WEAKEN));
        }
        let mut used = 0.;
        for (text, color) in tags {
            let width = chip_width(ui, &text, 16);
            chip(ui, &text, place(used, width), rect.bottom() + 8., 16, color);
            used += width + 8.;
        }
    }

    fn badge(&self, ui: &Ui) {
        draw_poly(554., 60., 4, 52., 0., fade(INK, 0.6));
        draw_poly(550., 54., 4, 52., 0., ACCENT);
        draw_poly(550., 54., 4, 45., 0., NIGHT);
        banner(ui, "VS", 552., 66., 24, ACCENT);
        let label = format!(
            "{} {}",
            if self.networked { "ROUND" } else { "TURN" },
            if self.battle.winner.is_some() && !self.reading {
                self.turn
            } else {
                self.turn + u32::from(!self.reading)
            }
            .max(1)
        );
        let width = chip_width(ui, &label, 15);
        chip(ui, &label, 550. - width / 2., 106., 15, CREAM);
    }

    /// Full-width shouts at the start and end of a battle.
    fn splashes(&self, ui: &Ui) {
        let clock = self.clock as f32;
        if self.turn == 0 && clock < 1.9 {
            let size = 88. + (0.35 - clock).max(0.) * 300.;
            let alpha = ((1.9 - clock) / 0.4).min(1.);
            banner(ui, "FIGHT!", 550., 330., size as u16, fade(ACCENT, alpha));
        }
        if let Some(at) = self.finished_at {
            let age = (self.clock - at) as f32;
            let size = 112. + (0.25 - age).max(0.) * 400.;
            banner(ui, "K.O.!", 550., 320., size as u16, ATTACK);
        }
    }

    fn moves(
        &mut self,
        ui: &Ui,
        roster: &[Character],
        chooser: usize,
        networked: bool,
    ) -> Option<Action> {
        let c = &roster[self.sides[chooser].shown.character];
        let title = format!("{}, pick your move!", c.name);
        let width = ui.body_width(&title, 16) + 48.;
        let ribbon = Rect::new(550. - width / 2., 524., width, 38.);
        draw_rectangle(ribbon.x + 4., ribbon.y + 5., ribbon.w, ribbon.h, INK);
        draw_rectangle(ribbon.x, ribbon.y, ribbon.w, ribbon.h, TEAM[chooser]);
        ui.body_centered(&title, ribbon, 16, INK);

        let since = self.choosing_since.unwrap_or(self.clock);
        let mut chosen = None;
        let mut hovered = None;
        for (i, m) in c.moves.iter().enumerate() {
            // Cards slide up one after another.
            let arrival = ease_out(((self.clock - since) as f32 - i as f32 * 0.05) / 0.22);
            let slot = Rect::new(
                16. + (i % 2) as f32 * 538.,
                572. + (i / 2) as f32 * 101. + (1. - arrival) * 260.,
                530.,
                92.,
            );
            if self.card(ui, m, i, slot) {
                chosen = Some(i);
            }
            if Ui::hovered(slot) {
                hovered = Some(m);
            }
        }
        // Drawn last so every card stays behind the floating description.
        if let Some(m) = hovered {
            tooltip(ui, m);
        }
        let index = chosen?;
        if networked {
            return Some(Action::Submit(index));
        }
        self.acting = self.battle.turn;
        self.battle
            .act(index, roster, |max| rand::gen_range(0, max));
        self.turn += 1;
        self.play();
        None
    }

    fn card(&self, ui: &Ui, m: &Move, index: usize, slot: Rect) -> bool {
        let hovered = Ui::hovered(slot);
        let held = hovered && is_mouse_button_down(MouseButton::Left);
        let lift = if held {
            3.
        } else if hovered {
            -5.
        } else {
            0.
        };
        let rect = Rect::new(slot.x, slot.y + lift, slot.w, slot.h);
        let (color, symbol) = move_style(m);
        draw_rectangle(slot.x + 5., slot.y + 7., slot.w, slot.h, INK);
        let edge = if hovered { ACCENT } else { color };
        draw_rectangle(rect.x, rect.y, rect.w, rect.h, edge);
        draw_rectangle(
            rect.x + 4.,
            rect.y + 4.,
            rect.w - 8.,
            rect.h - 8.,
            if hovered { NIGHT_LIGHT } else { NIGHT },
        );
        draw_rectangle(rect.x + 4., rect.y + 4., 70., rect.h - 8., color);
        draw_rectangle(rect.x + 4., rect.y + 4., rect.w - 8., 3., fade(WHITE, 0.2));
        let bounce = if hovered {
            (self.clock as f32 * 11.).sin() * 4.
        } else {
            0.
        };
        let at = vec2(rect.x + 12., rect.y + 19. + bounce);
        icon(symbol, at.x + 3., at.y + 4., 6., INK);
        icon(symbol, at.x, at.y, 6., CREAM);

        // Wide enough for the longest move name at full size.
        let name_size = ui.body_size(&m.name, rect.w - 90., 24);
        ui.body(
            &m.name,
            rect.x + 84.,
            rect.y + 29. + f32::from(name_size) * 0.44,
            name_size,
            CREAM,
        );
        let key = Rect::new(rect.right() - 40., rect.y + 52., 28., 28.);
        draw_rectangle(key.x, key.y + 4., key.w, key.h, INK);
        draw_rectangle(key.x, key.y, key.w, key.h, CREAM);
        ui.body_centered(&(index + 1).to_string(), key, 16, INK);

        let tags = move_tags(m);
        let room = rect.w - 130.;
        let mut size = 17;
        while size > 11
            && tags
                .iter()
                .map(|(text, _)| chip_width(ui, text, size) + 7.)
                .sum::<f32>()
                > room
        {
            size -= 1;
        }
        let mut x = rect.x + 84.;
        for (text, color) in &tags {
            x += chip(ui, text, x, rect.y + 55., size, *color) + 7.;
        }
        (hovered && is_mouse_button_pressed(MouseButton::Left))
            || is_key_pressed([KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4][index])
    }

    /// The box every narration sits in, with an optional name tab.
    fn speech_box(&self, ui: &Ui, speaker: Option<(&str, Color)>) {
        ui.panel(SPEECH);
        if let Some((name, color)) = speaker {
            let width = ui.body_width(name, 16) + 40.;
            let tab = Rect::new(36., SPEECH.y - 26., width, 40.);
            draw_rectangle(tab.x + 4., tab.y + 5., tab.w, tab.h, INK);
            draw_rectangle(tab.x, tab.y, tab.w, tab.h, color);
            ui.body_centered(name, tab, 16, INK);
        }
    }

    fn dialogue(&mut self, ui: &Ui, roster: &[Character]) {
        let speaker = match self.actor() {
            Some(seat) => Some((
                roster[self.sides[seat].shown.character].name.as_str(),
                TEAM[seat],
            )),
            None if self.introduction() => Some(("Battle start", ACCENT)),
            None => None,
        };
        self.speech_box(ui, speaker);
        let text = &self.battle.messages[self.message];
        let length = text.chars().count();
        let elapsed = self.clock - self.message_started;
        let visible = if self.networked {
            length
        } else {
            (elapsed / 0.05) as usize + 1
        };
        // Laid out from the whole message so the text never resizes while typing.
        let (size, lines) = ui.fit(text, vec2(984., 180.), 24);
        let mut left = visible;
        for (row, line) in lines.iter().enumerate() {
            let shown = line
                .char_indices()
                .nth(left)
                .map_or(line.as_str(), |(end, _)| &line[..end]);
            ui.body(
                shown,
                44.,
                SPEECH.y + 22. + f32::from(size) + row as f32 * f32::from(size) * LEADING,
                size,
                INK,
            );
            left = left.saturating_sub(line.chars().count() + 1);
            if left == 0 {
                break;
            }
        }
        let count = self.battle.messages.len();
        if count > 1 {
            // Progress pips sit above the box, clear of the text.
            for i in 0..count {
                let x = SPEECH.right() - (count - i) as f32 * 22.;
                draw_rectangle(x, SPEECH.y - 20., 14., 14., INK);
                draw_rectangle(
                    x + 3.,
                    SPEECH.y - 17.,
                    8.,
                    8.,
                    if i > self.message { MINT } else { CREAM },
                );
            }
        }
        if visible >= length {
            let y = 742.
                + if (self.clock * 4.) as u64 % 2 == 0 {
                    0.
                } else {
                    4.
                };
            pixel_arrow(1048., y, 4., 0., TEXT_ACCENT);
        }
        let skip = is_key_pressed(KeyCode::Space)
            || (Ui::hovered(SPEECH) && is_mouse_button_pressed(MouseButton::Left));
        if skip && !self.networked && !self.introduction() && visible < length {
            // Unity skips the reveal and its first wait, then waits one second.
            self.message_started = self.clock - length as f64 * 0.05 - 1.;
        }
    }

    fn waiting(&self, ui: &Ui) {
        self.speech_box(ui, None);
        let dots = &"..."[..(self.clock * 3.) as usize % 4];
        banner(
            ui,
            &format!("Waiting for opponent{dots:<3}"),
            550.,
            676.,
            24,
            ACCENT,
        );
    }

    fn victory(
        &mut self,
        ui: &Ui,
        roster: &[Character],
        winner: usize,
        net: Option<&NetInfo>,
    ) -> Option<Action> {
        let since = self.finished_at.unwrap_or(self.clock);
        let age = (self.clock - since) as f32;
        let owner = net.map_or_else(
            || format!("Player {}", winner + 1),
            |n| n.players[winner].clone().unwrap_or_else(|| "Player".into()),
        );
        let name = &roster[self.sides[winner].shown.character].name;
        self.speech_box(ui, Some((&owner, TEAM[winner])));
        let text = format!("{name} wins!");
        // Offline, the line types itself out; Space finishes it.
        let typed = if self.networked || is_key_down(KeyCode::Space) {
            text.len()
        } else {
            (age / 0.05) as usize + 1
        };
        let shown = text
            .char_indices()
            .nth(typed)
            .map_or(text.as_str(), |(end, _)| &text[..end]);
        banner(
            ui,
            shown,
            550.,
            648. + if (self.clock * 3.) as u64 % 2 == 0 {
                0.
            } else {
                4.
            },
            40,
            ACCENT,
        );
        if self.networked {
            return ui
                .button(
                    Rect::new(370., 690., 360., 52.),
                    "Space  Return to Lobby",
                    false,
                    true,
                    Some(KeyCode::Space),
                )
                .then_some(Action::ReturnLobby);
        }
        let mut action = None;
        for (x, label, key, result) in [
            (50., "R  Rematch", KeyCode::R, Action::Rematch),
            (
                390.,
                "X  Character Select",
                KeyCode::X,
                Action::CharacterSelect,
            ),
            (730., "Z  Main Menu", KeyCode::Z, Action::Menu),
        ] {
            if ui.button(Rect::new(x, 690., 320., 52.), label, false, true, Some(key)) {
                action = Some(result);
            }
        }
        action
    }

    fn pause_menu(&mut self, ui: &Ui, volume: &mut u8) -> Option<Action> {
        draw_rectangle(0., 0., W, H, Color::new(0., 0., 0., 0.7));
        ui.panel(Rect::new(180., 150., 740., 500.));
        ui.centered(
            "Paused",
            Rect::new(180., 180., 740., 60.),
            &ui.font,
            30,
            TEXT_ACCENT,
        );
        volume_control(ui, volume, Rect::new(220., 235., 660., 155.));
        if ui.button(
            Rect::new(370., 410., 360., 50.),
            "Space  Resume",
            false,
            true,
            Some(KeyCode::Space),
        ) {
            self.paused = false;
        }
        let mut action = None;
        if ui.button(
            Rect::new(370., 475., 360., 50.),
            "R  Restart Battle",
            false,
            !self.networked,
            Some(KeyCode::R),
        ) {
            action = Some(Action::Rematch);
        }
        if ui.button(
            Rect::new(370., 540., 360., 50.),
            "Z  Main Menu",
            false,
            true,
            Some(KeyCode::Z),
        ) {
            action = Some(Action::Menu);
        }
        action
    }
}

/// A move's description beside the pointer.
fn tooltip(ui: &Ui, m: &Move) {
    let lines = ui.wrapped_lines(&m.description, 468., 16);
    let height = 56. + lines.len() as f32 * 20.;
    let mouse = mouse_position();
    let pointer = vec2(mouse.0 * W / screen_width(), mouse.1 * H / screen_height());
    let x = if pointer.x + 518. > W - 12. {
        pointer.x - 518.
    } else {
        pointer.x + 18.
    };
    let y = if pointer.y - height - 14. >= 12. {
        pointer.y - height - 14.
    } else {
        pointer.y + 18.
    };
    let rect = Rect::new(
        x.clamp(12., W - 512.),
        y.clamp(12., H - height - 32.),
        500.,
        height,
    );
    ui.panel(rect);
    draw_rectangle(rect.x, rect.y, rect.w, 3., ACCENT);
    ui.body_centered(
        &m.name,
        Rect::new(rect.x + 8., rect.y + 10., rect.w - 16., 27.),
        16,
        TEXT_ACCENT,
    );
    for (row, line) in lines.iter().enumerate() {
        ui.body(line, rect.x + 16., rect.y + 60. + row as f32 * 20., 16, INK);
    }
}
