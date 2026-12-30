//! The battle page: arena, fighters, health plates, move cards, dialogue and effects.
//! Combat rules live in battle.rs; this only plays back what they report.

use crate::kit::{
    GEAR, PIXEL, SHIELD, banner, card, chip, chip_width, ease_out, fade, frame, glow, icon,
    label_bar, lettering, measure, move_card, move_style, pixel_arrow, pixel_ellipse, platform,
    prose, section, shadow, shine, snap, struck, versus, well,
};
use crate::menus::volume_control;
use crate::sound::{self, Sfx};
use crate::theme::*;
use crate::{H, Ui, W};
use bulla_warfare::battle::{Battle, Character, FULL_HYPE, Fighter, GUARD, Move, Special};
use bulla_warfare::bot;
use bulla_warfare::gauntlet::Gauntlet;
use macroquad::prelude::*;
use std::{collections::VecDeque, f32::consts::PI};

/// Where fighters stand; high enough to leave the banner and boxes clear of the platforms.
const FLOOR: f32 = 476.;
/// Sprites are 32 x 32 art, so at this size one art pixel is `PIXEL` screen pixels.
const FIGHTER: f32 = 256.;
/// Fighters animate in steps, like an 8-bit game.
const FRAMES: f64 = 12.;
const CENTRES: [f32; 2] = [250., 850.];
/// Where the move cards go. The narration box fills exactly the same space.
const MOVES_Y: f32 = 570.;
const MOVE_HEIGHT: f32 = 88.;
/// The guard stands to the right of the four moves, as tall as both rows.
const GUARD_WIDTH: f32 = 144.;
const MOVE_WIDTH: f32 = (W - 2. * MARGIN - 2. * GAP - GUARD_WIDTH) / 2.;
const SPEECH: Rect = Rect {
    x: MARGIN,
    y: MOVES_Y,
    w: W - 2. * MARGIN,
    h: 2. * MOVE_HEIGHT + GAP,
};
/// Seconds between a move starting and it landing.
const IMPACT: f64 = 0.22;
/// A finger resting on a move this long is reading it, not choosing it.
const HOLD: f64 = 0.35;
/// How long the computer seems to think, so that its turn can be followed.
const THINK: f64 = 0.9;
/// Shubh's hand, as it is thrown: thumb up, two fingers out, two curled.
const HAND: [&str; 12] = [
    "..........##........",
    ".........###........",
    "........###.........",
    ".......####.........",
    "###########.#######.",
    "###################.",
    "#############.......",
    "################....",
    "###########..######.",
    "#############.......",
    "##########.###......",
    "#########...........",
];

/// What the player asked for; the caller owns navigation and the network.
#[derive(Clone, Copy)]
pub enum Action {
    Rematch,
    NextFight,
    CharacterSelect,
    Menu,
    ReturnLobby,
    Submit(usize),
}

/// Who is fighting whom. Against the computer, the player is the first seat.
#[derive(Clone, Copy)]
pub enum Kind {
    /// Two players at one screen.
    Local,
    Computer,
    Online,
    /// One fight of a run against the computer: which one, of how many, and the best
    /// streak saved before it.
    Gauntlet {
        fight: usize,
        fights: usize,
        best: usize,
    },
}

impl Kind {
    fn computer(self) -> bool {
        matches!(self, Self::Computer | Self::Gauntlet { .. })
    }
}

pub struct NetInfo<'a> {
    pub seat: usize,
    pub players: &'a [Option<String>; 2],
    /// Who has asked for another round.
    pub rematch: [bool; 2],
    /// The opponent has left.
    pub gone: bool,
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
    /// Results of moves that wait for the current one to be told.
    pending: VecDeque<Battle>,
    kind: Kind,
    /// Since when the computer has been deciding.
    thinking_since: Option<f64>,
    /// Whether the result has been handed to the caller.
    reported: bool,
    /// Online, our move is on its way to the server.
    submitted: bool,
    /// The current message, as pages of the speech box.
    pages: Vec<Vec<String>>,
    /// Moves played so far.
    turn: u32,
    /// Seat that made the latest move.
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
    /// Whether the victory or defeat jingle has played.
    fanfare: bool,
    paused: bool,
    /// The move card under a finger, and since when.
    held: Option<(usize, f64)>,
    /// The signature being shouted, and since when.
    shout: Option<(String, f64)>,
    /// Whose hand is flying across, and since when.
    hand: Option<(usize, f64)>,
}

/// Seconds a page of narration takes to type.
fn typing(lines: &[String]) -> f64 {
    let letters: usize = lines.iter().map(|line| line.chars().count() + 1).sum();
    letters as f64 * 0.05
}

fn approach(value: f32, target: f32, step: f32) -> f32 {
    value + (target - value).clamp(-step, step)
}

impl BattleScreen {
    pub fn new(battle: Battle, kind: Kind) -> Self {
        let sides = [
            Side::new(&battle.fighters[0]),
            Side::new(&battle.fighters[1]),
        ];
        Self {
            // A battle opens on the introduction.
            reading: true,
            impact_pending: true,
            battle,
            pending: VecDeque::new(),
            kind,
            thinking_since: None,
            reported: false,
            submitted: false,
            pages: Vec::new(),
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
            fanfare: false,
            paused: false,
            held: None,
            shout: None,
            hand: None,
        }
    }

    /// The server's result for an online move, by either player.
    pub fn receive(&mut self, battle: Battle) {
        self.pending.push_back(battle);
        self.submitted = false;
    }

    /// Whether the winner is already known, even if not yet shown.
    pub fn decided(&self) -> bool {
        self.pending.back().unwrap_or(&self.battle).winner.is_some()
    }

    /// The keys that no button or card shows.
    pub fn hint(&self) -> &'static str {
        if self.paused || self.finished_at.is_some() {
            ""
        } else if self.reading && !self.introduction() {
            "[Space] Next text   [Esc] Pause"
        } else {
            "[Esc] Pause"
        }
    }

    /// Whether the battle is decided and shown to be.
    pub fn over(&self) -> bool {
        self.finished_at.is_some()
    }

    /// The finished battle, handed out once, as soon as its end is on screen.
    pub fn result(&mut self) -> Option<&Battle> {
        (self.over() && !std::mem::replace(&mut self.reported, true)).then_some(&self.battle)
    }

    fn play_move(&mut self, index: usize, roster: &[Character]) {
        let mut next = self.battle.clone();
        next.act(index, roster, |max| rand::gen_range(0, max));
        self.pending.push_back(next);
    }

    fn wrap(&self, ui: &Ui) -> Vec<Vec<String>> {
        ui.pages(
            &self.battle.messages[self.message],
            SPEECH.w - 2. * INSET,
            TEXT_LARGE,
            5,
        )
    }

    /// The page showing `elapsed` seconds into a message, and the seconds into that page.
    fn page_at(&self, elapsed: f64) -> (usize, f64) {
        let mut left = elapsed;
        for (i, page) in self.pages.iter().enumerate().take(self.pages.len() - 1) {
            let time = typing(page) + 2.;
            if left < time {
                return (i, left);
            }
            left -= time;
        }
        (self.pages.len() - 1, left)
    }

    fn play(&mut self) {
        self.message = 0;
        self.reading = true;
        self.message_started = self.clock;
        self.impact_pending = true;
        self.pages.clear();
    }

    fn introduction(&self) -> bool {
        self.reading && self.turn == 0
    }

    /// Which message narrates the move chosen: a confused fighter's comes second.
    fn move_message(&self) -> usize {
        usize::from(self.battle.messages[0].contains("lost in the brainrot"))
    }

    /// Who made the move now being narrated, if the message narrates a move.
    fn actor(&self) -> Option<usize> {
        // Later messages report turns that were skipped.
        (self.reading && self.turn > 0 && self.message == self.move_message())
            .then_some(self.acting)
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
        let message = &self.battle.messages[self.message];
        let critical = message.contains("CRITICAL HIT!!");
        let poison_tick = message.ends_with("poison damage!");
        for seat in 0..2 {
            let name = self.battle.signature(seat, roster).name.to_uppercase();
            if message.contains(&format!("{name}! ")) {
                self.shout = Some((name, self.clock));
            }
        }
        if self.message == self.move_message() && message.contains("OYE BH*NCH*D!") {
            self.hand = Some((self.acting, self.clock));
        }
        for (seat, new) in states.into_iter().enumerate() {
            let old = self.sides[seat].shown.clone();
            let body = vec2(CENTRES[seat], FLOOR - 110.);
            let change = new.hp - old.hp;
            let mut row = 0;
            if change < 0 {
                self.popup(seat, row, change.to_string(), BAD, 48);
                row += 1;
                // Recoil from a critical hit is not one itself.
                let crit =
                    critical && !(self.message == self.move_message() && seat == self.acting);
                if crit {
                    self.popup(seat, row, "CRITICAL!".into(), ACCENT, 24);
                    row += 1;
                }
                let blocked = old.guarding && !new.guarding;
                if blocked {
                    self.popup(seat, row, "BLOCKED!".into(), BOOST, 24);
                    row += 1;
                }
                sound::play(if poison_tick {
                    Sfx::Poison
                } else if blocked {
                    Sfx::Guard
                } else if crit {
                    Sfx::Crit
                } else {
                    Sfx::Hit
                });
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
                sound::play(Sfx::Heal);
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
                    let (word, color, effect) = if after > before {
                        ("UP", GOOD, Sfx::Buff)
                    } else {
                        ("DOWN", BAD, Sfx::Debuff)
                    };
                    sound::play(effect);
                    self.popup(seat, row, format!("{label} {word}"), color, 24);
                    row += 1;
                }
            }
            if new.poison > old.poison {
                sound::play(Sfx::Poison);
            }
            if new.flinching && !old.flinching {
                self.popup(seat, row, "FLINCH!".into(), ACCENT, 24);
                row += 1;
            }
            for (gained, word, color) in [
                (new.guarding && !old.guarding, "GUARD!", BOOST),
                (new.confused > old.confused, "CONFUSED!", WEAKEN),
                (new.poison > old.poison, "POISONED!", POISON),
                (new.blind > old.blind, "BLINDED!", WEAKEN),
                (new.counter && !old.counter, "COUNTER!", BOOST),
            ] {
                if gained {
                    self.popup(seat, row, word.into(), color, 24);
                    row += 1;
                }
            }
            if new.hp == 0 && old.hp > 0 {
                self.sides[seat].ko_at = Some(self.clock);
                self.shake = 24.;
            }
            self.sides[seat].shown = new;
            self.sides[seat].changed_at = self.clock;
        }
    }

    fn update(&mut self, ui: &Ui, roster: &[Character], dt: f32) {
        self.clock += f64::from(dt);
        if !self.reading
            && let Some(next) = self.pending.pop_front()
        {
            self.acting = self.battle.turn;
            self.battle = next;
            self.turn += 1;
            self.play();
        }
        if self.reading {
            let delay = if self.actor().is_some() { IMPACT } else { 0. };
            if self.impact_pending && self.clock - self.message_started >= delay {
                self.land(roster);
            }
            if self.pages.is_empty() {
                self.pages = self.wrap(ui);
            }
            let (page, on_page) = self.page_at(self.clock - self.message_started);
            if page + 1 == self.pages.len() && on_page >= typing(&self.pages[page]) + 2. {
                if self.message + 1 == self.battle.messages.len() {
                    self.reading = false;
                    // Flags spent on a skipped turn clear after its message: show that.
                    for (side, fighter) in self.sides.iter_mut().zip(&self.battle.fighters) {
                        side.shown = fighter.clone();
                    }
                } else {
                    self.message += 1;
                    self.message_started = self.clock;
                    self.impact_pending = true;
                    self.pages = self.wrap(ui);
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
                sound::play(Sfx::GameOver);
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
            sound::play(Sfx::Click);
        }
        let dt = if self.paused {
            0.
        } else {
            // A tab left in the background must not skip the whole exchange on return.
            get_frame_time().min(0.1)
        };
        self.update(ui, roster, dt);

        let chooser = self.battle.turn;
        // Someone's move is awaited; `choosing` when it is for this screen to make it.
        let deciding = !self.reading && self.pending.is_empty() && self.battle.winner.is_none();
        let computing = deciding && self.kind.computer() && chooser == 1;
        let choosing = deciding
            && !computing
            && net
                .as_ref()
                .is_none_or(|n| n.seat == chooser && !self.submitted);
        if computing {
            let since = *self.thinking_since.get_or_insert(self.clock);
            if self.clock - since >= THINK {
                let effort = match self.kind {
                    Kind::Gauntlet { fight, .. } => Gauntlet::effort(fight - 1),
                    _ => bot::FULL,
                };
                let index =
                    bot::choose(&self.battle, roster, effort, |max| rand::gen_range(0, max));
                self.play_move(index, roster);
                self.thinking_since = None;
            }
        }
        if choosing {
            self.choosing_since.get_or_insert(self.clock);
        } else {
            self.choosing_since = None;
        }

        self.arena(ui);
        for seat in 0..2 {
            // The arrow shows both players whose turn it is, not just the one choosing.
            self.fighter(ui, roster, seat, deciding && chooser == seat);
        }
        self.effects(ui);
        for seat in 0..2 {
            let owner = match &net {
                Some(n) => n.players[seat].as_deref(),
                None => (self.kind.computer() && seat == 1).then_some("CPU"),
            };
            let active = (deciding && chooser == seat) || self.actor() == Some(seat);
            self.plate(ui, roster, seat, owner, active);
        }
        self.badge(ui);
        self.splashes(ui);
        // Without an Esc key, pausing needs a button.
        if crate::touch()
            && !self.paused
            && self.finished_at.is_none()
            && ui.button(
                Rect::new(490., 130., 120., CONTROL),
                "Pause",
                false,
                true,
                None,
            )
        {
            self.paused = true;
        }

        if self.paused {
            return self.pause_menu(ui, volume);
        }
        if choosing {
            self.moves(ui, roster, chooser, net.is_some())
        } else if self.reading {
            self.dialogue(ui);
            None
        } else if let Some(winner) = self.battle.winner {
            self.victory(ui, roster, winner, net.as_ref())
        } else {
            if computing {
                let name = &roster[self.sides[chooser].shown.character].name;
                self.waiting(ui, &format!("{name} is thinking"));
            } else {
                self.waiting(ui, "Waiting for opponent");
            }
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
            platform(ui, centre + jolt.x, FLOOR + jolt.y, 264.);
        }
    }

    fn fighter(&self, ui: &Ui, roster: &[Character], seat: usize, deciding: bool) {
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
        // Raising a guard or starting a charge is no lunge.
        let still = |fighter: &Fighter| fighter.guarding || fighter.charging;
        if self.actor() == Some(seat)
            && attacking < 1.
            && !still(&self.battle.message_states[self.message][seat])
        {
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
        let shown = &side.shown;
        if shown.charging {
            if self.battle.signature(seat, roster).special == Some(Special::Summit) {
                offset.y -= 120.;
            } else if (time * 6.) as u64 % 2 == 0 {
                tint = YELLOW;
            }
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
                    // The right-hand fighter faces back at the left, as in character select.
                    flip_x: seat == 1,
                    rotation,
                    ..Default::default()
                },
            );
        }
        let centre = CENTRES[seat];
        let time = time as f32;
        if shown.guarding {
            pixel_ellipse(centre, FLOOR - 100., vec2(128., 112.), fade(BOOST, 0.3));
        }
        if shown.poison > 0 {
            // Bubbles rising off the sick, outlined so they show on any backdrop.
            const SLIME: Color = Color::new(0.62, 0.86, 0.2, 1.);
            for i in 0..11 {
                let rise = (time * 70. + (i * 37) as f32) % 230.;
                let x = snap(centre - 130. + (i * 71 % 260) as f32);
                let y = snap(FLOOR - 30. - rise);
                let size = PIXEL * (2. + (i % 2) as f32);
                let fading = 1. - (rise - 150.).max(0.) / 80.;
                draw_rectangle(x, y, size, size, fade(INK, fading));
                draw_rectangle(x + 4., y + 4., size - 8., size - 8., fade(SLIME, fading));
                draw_rectangle(x + 4., y + 4., 4., 4., fade(WHITE, fading));
            }
        }
        if shown.confused > 0 {
            let bob = (time * 6.).sin() * 6.;
            // Split around the turn arrow.
            banner(ui, "?     ?", centre, FLOOR - 232. + bob, 32, WEAKEN);
        }
        if deciding {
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
        // Shubh's midwinter: a short flurry over the arena.
        if let Some((name, at)) = &self.shout
            && name == "IN THE BLEAK MIDWINTER"
            && self.clock - at < 2.5
        {
            for i in 0..90 {
                let x = (i * 197 % 1100) as f32;
                let y = ((self.clock - at) as f32 * 160. + (i * 41) as f32) % FLOOR;
                draw_rectangle(snap(x), snap(y), PIXEL, PIXEL, fade(WHITE, 0.85));
            }
        }
        // Manas's monsoon: mosquitoes swarm whoever it was sent at.
        if let Some((name, at)) = &self.shout
            && name == "MOSQUITO MONSOON"
            && self.clock - at < 2.5
        {
            let time = (self.clock - at) as f32;
            let centre = CENTRES[1 - self.acting];
            for i in 0..14 {
                let turn = time * 5. + i as f32 * 2.3;
                let x = centre + turn.cos() * (60. + i as f32 * 8.);
                let y = FLOOR - 120. + (turn * 1.7).sin() * 90.;
                draw_rectangle(snap(x), snap(y), 10., 6., INK);
                draw_rectangle(snap(x) + 2., snap(y) - 6., 6., 6., fade(WHITE, 0.7));
            }
        }
        if let Some((seat, at)) = self.hand
            && self.clock - at < 0.9
        {
            // It flies from its owner at the other fighter, then hangs there.
            let flown = ease_out((self.clock - at) as f32 / 0.3);
            const DOT: f32 = 10.;
            // Snapped once: rounding each square by itself would leave seams.
            let x = snap(CENTRES[seat] + (CENTRES[1 - seat] - CENTRES[seat]) * flown * 0.75);
            for (dx, dy, color) in [
                (-DOT / 2., 0., INK),
                (DOT / 2., 0., INK),
                (0., -DOT / 2., INK),
                (0., DOT / 2., INK),
                (0., 0., Color::new(0.94, 0.68, 0.51, 1.)),
            ] {
                for (row, line) in HAND.iter().enumerate() {
                    for (column, cell) in line.bytes().enumerate() {
                        if cell == b'#' {
                            let column = if seat == 0 { column } else { 19 - column };
                            draw_rectangle(
                                x - 100. + column as f32 * DOT + dx,
                                FLOOR - 180. + row as f32 * DOT + dy,
                                DOT,
                                DOT,
                                color,
                            );
                        }
                    }
                }
            }
        }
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
        const WIDTH: f32 = 450.;
        let left = if mirrored { W - MARGIN - WIDTH } else { MARGIN };
        let rect = Rect::new(left + jolt, MARGIN, WIDTH, 108.);
        // Positions are given for the left plate and reflected for the right one.
        let place = |from: f32, width: f32| {
            if mirrored {
                rect.right() - from - width
            } else {
                rect.x + from
            }
        };
        if active {
            glow(rect, 0.55 + 0.45 * (self.clock as f32 * 5.).sin().abs());
        }
        shadow(rect);
        frame(rect, TEAM[seat], NIGHT);

        const TEXT_X: f32 = INSET;
        const TEXT_W: f32 = WIDTH - 2. * INSET;
        // A player named after their fighter needs no second copy of the name.
        let tag = match owner {
            Some(owner) if owner.eq_ignore_ascii_case(&c.name) => None,
            Some(owner) => Some(owner.to_uppercase()),
            None => Some(format!("P{}", seat + 1)),
        };
        let tag_width = tag.as_ref().map_or(0., |tag| chip_width(ui, tag, TEXT));
        let name_size = ui.body_size(&c.name, TEXT_W - tag_width - GAP_TIGHT, TEXT_LARGE);
        let name_width = ui.body_width(&c.name, name_size);
        ui.body(
            &c.name,
            place(TEXT_X, name_width),
            rect.y + 37.,
            name_size,
            CREAM,
        );
        if let Some(tag) = &tag {
            chip(
                ui,
                tag,
                place(TEXT_X + TEXT_W - tag_width, tag_width),
                rect.y + INSET_TIGHT,
                TEXT,
                TEAM[seat],
            );
        }

        let max = c.max_hp as f32;
        let ratio = side.bar / max;
        let bar = Rect::new(place(TEXT_X, TEXT_W), rect.y + 44., TEXT_W, 26.);
        well(bar, EDGE);
        let inner = crate::kit::inside(bar);
        let fill = |amount: f32, color: Color| {
            let width = inner.w * (amount / max).clamp(0., 1.);
            let x = if mirrored {
                inner.right() - width
            } else {
                inner.x
            };
            draw_rectangle(x, inner.y, width, inner.h, color);
            draw_rectangle(x, inner.y, width, BEVEL, SHINE);
        };
        fill(side.ghost, WHITE);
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
        let health_width = measure(&health, &ui.menu_font, TEXT).width;
        draw_text_ex(
            &health,
            place(TEXT_X, health_width),
            rect.y + 94.,
            lettering(&ui.menu_font, TEXT, CREAM),
        );
        // The hype bar takes the rest of the health's row.
        let from = TEXT_X + health_width + 2. * GAP;
        let width = TEXT_X + TEXT_W - from;
        let slot = Rect::new(place(from, width), rect.y + 74., width, 28.);
        well(slot, EDGE);
        let inner = crate::kit::inside(slot);
        let full = fighter.hype >= FULL_HYPE;
        let filled = inner.w * f32::from(fighter.hype) / f32::from(FULL_HYPE);
        let x = if mirrored {
            inner.right() - filled
        } else {
            inner.x
        };
        let lit = full && (self.clock * 4.) as u32 % 2 == 0;
        draw_rectangle(
            x,
            inner.y,
            filled,
            inner.h,
            if lit { CREAM } else { ACCENT },
        );
        ui.centered(
            if full { "SIGNATURE READY" } else { "HYPE" },
            slot,
            &ui.menu_font,
            TEXT,
            if full { INK } else { CREAM },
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
        for (applies, text, color) in [
            (fighter.recharge, "RECHARGE", BOOST),
            (fighter.flinching, "FLINCH", WEAKEN),
            (fighter.guarding, "GUARD", BOOST),
            (fighter.charging, "CHARGING", ACCENT),
            (fighter.doubled, "NEXT x2", HEAL),
            (fighter.sure > 0, "SURE CRIT", HEAL),
            (fighter.confused > 0, "CONFUSED", WEAKEN),
            (fighter.poison > 0, "POISON", POISON),
            (fighter.blind > 0, "BLIND", WEAKEN),
            (fighter.counter, "COUNTER", BOOST),
        ] {
            if applies {
                tags.push((text.into(), color));
            }
        }
        // They wrap within the plate's width, clear of the other fighter's.
        let (mut used, mut row) = (0., 0.);
        for (text, color) in tags {
            // Small enough that two rows stay above the turn arrow.
            let width = chip_width(ui, &text, TAG_SMALL);
            if used + width > WIDTH {
                used = 0.;
                row += 1.;
            }
            chip(
                ui,
                &text,
                place(used, width),
                rect.bottom() + GAP + row * 24.,
                TAG_SMALL,
                color,
            );
            used += width + GAP_TIGHT;
        }
    }

    fn badge(&self, ui: &Ui) {
        versus(ui, 550., 54., 48);
        let label = if let Kind::Gauntlet { fight, fights, .. } = self.kind {
            // It has only the gap between the two plates.
            format!("{fight} OF {fights}")
        } else {
            let turn = if self.battle.winner.is_some() && !self.reading {
                self.turn
            } else {
                self.turn + u32::from(!self.reading)
            };
            format!("TURN {}", turn.max(1))
        };
        let left = 550. - ui.body_width(&label, TEXT) / 2.;
        struck(ui, &label, left, 112., TEXT, CREAM);
    }

    /// Full-width shouts at the start and end of a battle.
    fn splashes(&self, ui: &Ui) {
        let clock = self.clock as f32;
        if let Some((name, at)) = &self.shout {
            let age = (self.clock - at) as f32;
            if age < 1.6 {
                let alpha = ((1.6 - age) / 0.4).min(1.);
                // Stacked in the gap between the fighters, clear of plates and numbers.
                let mut lines: Vec<String> = Vec::new();
                for word in name.split(' ') {
                    match lines.last_mut() {
                        Some(line) if line.len() + 1 + word.len() <= 13 => {
                            line.push(' ');
                            line.push_str(word);
                        }
                        _ => lines.push(word.into()),
                    }
                }
                for (row, line) in lines.iter().enumerate() {
                    let y = 290. + row as f32 * 36.;
                    banner(ui, line, 550., y, TEXT_LARGE, fade(ACCENT, alpha));
                }
            }
        }
        if self.turn == 0 && clock < 1.9 {
            let size = 88. + (0.35 - clock).max(0.) * 300.;
            let alpha = ((1.9 - clock) / 0.4).min(1.);
            banner(ui, "FIGHT!", 550., 330., size as u16, fade(ACCENT, alpha));
        }
        if let Some(at) = self.finished_at {
            let age = (self.clock - at) as f32;
            // Lands in the band between the plates and the winner's face.
            let size = 80. + (0.25 - age).max(0.) * 400.;
            banner(ui, "K.O.!", 550., 214., size as u16, ATTACK);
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
        let prompt = if self.sides[chooser].shown.confused > 0 {
            format!("{}: random pick!", c.name)
        } else {
            format!("{}'s move", c.name)
        };
        label_bar(ui, &prompt, MOVES_Y - GAP - CONTROL_SMALL, TEAM[chooser]);

        let since = self.choosing_since.unwrap_or(self.clock);
        let mut chosen = None;
        let mut hovered = None;
        let fighter = &self.sides[chooser].shown;
        let signature = (fighter.hype >= FULL_HYPE).then(|| self.battle.signature(chooser, roster));
        // It slides up after the last card.
        let arrival = ease_out(((self.clock - since) as f32 - 0.2) / 0.22);
        let guard = Rect::new(
            W - MARGIN - GUARD_WIDTH,
            MOVES_Y + (1. - arrival) * 260.,
            GUARD_WIDTH,
            SPEECH.h,
        );
        if guard_card(ui, guard, self.battle.allowed(GUARD, roster)) {
            chosen = Some(GUARD);
        }
        for (i, m) in c.moves.iter().enumerate() {
            let (m, unleashed) = match signature {
                Some(signature) if i == 3 => (signature, true),
                _ => (m, false),
            };
            // Cards slide up one after another.
            let arrival = ease_out(((self.clock - since) as f32 - i as f32 * 0.05) / 0.22);
            let slot = Rect::new(
                MARGIN + (i % 2) as f32 * (MOVE_WIDTH + GAP),
                MOVES_Y + (i / 2) as f32 * (MOVE_HEIGHT + GAP) + (1. - arrival) * 260.,
                MOVE_WIDTH,
                MOVE_HEIGHT,
            );
            if unleashed {
                glow(slot, 0.55 + 0.45 * (self.clock as f32 * 5.).sin().abs());
            }
            if self.card(ui, m, i, slot, self.battle.allowed(i, roster)) {
                chosen = Some(i);
            }
            // A pointer reads a move by hovering over it, a finger by holding it.
            let reading = !crate::touch() || self.held_for().is_some_and(|time| time >= HOLD);
            if reading && Ui::hovered(slot) {
                hovered = Some((m, slot.x));
            }
        }
        if is_mouse_button_released(MouseButton::Left) {
            self.held = None;
        }
        // Drawn last so every card stays behind the floating description.
        if let Some((m, x)) = hovered {
            tooltip(ui, m, x);
        }
        let index = chosen?;
        sound::play(Sfx::Click);
        if networked {
            self.submitted = true;
            return Some(Action::Submit(index));
        }
        self.play_move(index, roster);
        None
    }

    /// How long the finger has rested on a move card.
    fn held_for(&self) -> Option<f64> {
        self.held.map(|(_, since)| self.clock - since)
    }

    fn card(&mut self, ui: &Ui, m: &Move, index: usize, slot: Rect, usable: bool) -> bool {
        let hovered = Ui::hovered(slot);
        let number = ["1", "2", "3", "4"][index];
        move_card(ui, m, slot, Some(number), hovered && usable);
        if !usable {
            draw_rectangle(slot.x, slot.y, slot.w, slot.h, fade(INK, 0.7));
            let x = slot.x + (slot.w - chip_width(ui, "NOT ENOUGH HP", TEXT)) / 2.;
            chip(ui, "NOT ENOUGH HP", x.round(), slot.y + 32., TEXT, BAD);
            return false;
        }
        let pressed = hovered && is_mouse_button_pressed(MouseButton::Left);
        let clicked = if crate::touch() {
            if pressed {
                self.held = Some((index, self.clock));
            }
            // A tap chooses on the way up; a finger that stayed to read, or slid off,
            // chooses nothing.
            hovered
                && is_mouse_button_released(MouseButton::Left)
                && self.held.is_some_and(|(card, _)| card == index)
                && self.held_for().is_some_and(|time| time < HOLD)
        } else {
            pressed
        };
        clicked
            || is_key_pressed([KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4][index])
    }

    fn dialogue(&mut self, ui: &Ui) {
        // The narration box is edged in the colour of whoever it is about.
        card(
            SPEECH,
            self.actor().map_or(ACCENT, |seat| TEAM[seat]),
            false,
        );
        let elapsed = self.clock - self.message_started;
        let (page, on_page) = self.page_at(elapsed);
        let lines = &self.pages[page];
        let length: usize = lines.iter().map(|line| line.chars().count() + 1).sum();
        let visible = (on_page / 0.05) as usize + 1;
        let mut left = visible;
        for (row, line) in lines.iter().enumerate() {
            let shown = line
                .char_indices()
                .nth(left)
                .map_or(line.as_str(), |(end, _)| &line[..end]);
            ui.body(
                shown,
                SPEECH.x + INSET,
                // The first line's capitals, 21 tall, start at the inset.
                SPEECH.y + INSET + 21. + row as f32 * f32::from(TEXT_LARGE) * LEADING,
                TEXT_LARGE,
                CREAM,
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
                    if i > self.message { MINT } else { MUTED },
                );
            }
        }
        if visible >= length {
            let y = SPEECH.bottom() - INSET - 16.
                + if (self.clock * 4.) as u64 % 2 == 0 {
                    0.
                } else {
                    4.
                };
            pixel_arrow(SPEECH.right() - INSET - 14., y, 4., 0., ACCENT);
        }
        let skip = is_key_pressed(KeyCode::Space)
            || (Ui::hovered(SPEECH) && is_mouse_button_pressed(MouseButton::Left));
        if skip && !self.introduction() {
            // Finish typing this page, then turn to the next; the last leaves a second.
            let page_started = self.message_started + (elapsed - on_page);
            let wait = if visible < length {
                Some(typing(lines) + 1.)
            } else {
                (page + 1 < self.pages.len()).then(|| typing(lines) + 2.)
            };
            if let Some(wait) = wait {
                let turned = page_started - self.message_started;
                self.message_started = self.clock - turned - wait;
                sound::play(Sfx::Blip);
            }
        }
    }

    fn waiting(&self, ui: &Ui, what: &str) {
        card(SPEECH, ACCENT, false);
        let dots = &"..."[..(self.clock * 3.) as usize % 4];
        banner(
            ui,
            &format!("{what}{dots:<3}"),
            550.,
            SPEECH.y + SPEECH.h / 2. + 10.,
            TEXT_LARGE,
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
        // After the game-over sting: a player who lost to another or to the computer
        // hears their defeat.
        if age > 0.9 && !self.fanfare {
            self.fanfare = true;
            let lost = net.is_some_and(|n| n.seat != winner) || self.kind.computer() && winner == 1;
            sound::play(if lost { Sfx::Defeat } else { Sfx::Victory });
        }
        let fighter = &self.sides[winner].shown;
        let c = &roster[fighter.character];
        card(SPEECH, TEAM[winner], false);
        let mut text = format!("{} wins!", c.name);
        // A second line, under the winner's.
        let mut note = String::new();
        let mut buttons = vec![
            ("Rematch", KeyCode::R, true, Action::Rematch),
            (
                "Character Select",
                KeyCode::X,
                true,
                Action::CharacterSelect,
            ),
            ("Main Menu", KeyCode::Z, true, Action::Menu),
        ];
        match self.kind {
            Kind::Local | Kind::Computer => {}
            Kind::Online => {
                buttons = vec![("Return to Lobby", KeyCode::Space, true, Action::ReturnLobby)];
                if let Some(n) = net {
                    let (mine, theirs) = (n.rematch[n.seat], n.rematch[1 - n.seat]);
                    if n.gone {
                        note = "Your opponent has left".into();
                    } else {
                        let label = if mine { "Waiting..." } else { "Rematch" };
                        buttons.insert(0, (label, KeyCode::R, !mine, Action::Rematch));
                        if theirs {
                            note = "Your opponent wants a rematch!".into();
                        }
                    }
                }
            }
            Kind::Gauntlet {
                fight,
                fights,
                best,
            } => {
                if winner == 1 {
                    let streak = fight - 1;
                    note = format!("Streak: {streak}   Best: {}", best.max(streak));
                    buttons[0].0 = "Try Again";
                } else if fight == fights {
                    text = "Gauntlet cleared!".into();
                    note = format!("All {fights} beaten");
                    buttons.remove(0);
                } else {
                    text = format!("Round {fight} cleared!");
                    let health = Gauntlet::recovered(fighter.hp, c.max_hp);
                    note = format!("Next fight: {health} / {} health", c.max_hp);
                    buttons = vec![
                        ("Next Fight", KeyCode::Space, true, Action::NextFight),
                        ("Main Menu", KeyCode::Z, true, Action::Menu),
                    ];
                }
            }
        }
        // The line types itself out.
        let typed = (age / 0.05) as usize + 1;
        let shown = text
            .char_indices()
            .nth(typed)
            .map_or(text.as_str(), |(end, _)| &text[..end]);
        banner(
            ui,
            shown,
            550.,
            SPEECH.y
                + if note.is_empty() { 72. } else { 60. }
                + if (self.clock * 3.) as u64 % 2 == 0 {
                    0.
                } else {
                    4.
                },
            40,
            ACCENT,
        );
        if !note.is_empty() {
            banner(ui, &note, 550., SPEECH.y + 100., TEXT, CREAM);
        }
        // Space also skips narration: a last tap must not skip the result too.
        if !self.fanfare && buttons.iter().any(|b| b.1 == KeyCode::Space) {
            return None;
        }
        let buttons_y = SPEECH.bottom() - INSET - CONTROL;
        let count = buttons.len() as f32;
        let width = ((SPEECH.w - 2. * INSET - (count - 1.) * GAP) / count).min(360.);
        let left = 550. - (count * width + (count - 1.) * GAP) / 2.;
        let mut action = None;
        for (i, (label, key, enabled, result)) in buttons.into_iter().enumerate() {
            let x = left + i as f32 * (width + GAP);
            let slot = Rect::new(x, buttons_y, width, CONTROL);
            if ui.button(slot, label, false, enabled, Some(key)) {
                action = Some(result);
            }
        }
        action
    }

    fn pause_menu(&mut self, ui: &Ui, volume: &mut u8) -> Option<Action> {
        draw_rectangle(0., 0., W, H, Color::new(0., 0., 0., 0.7));
        // Restarting would undo a bad gauntlet fight, and online it takes two.
        let restart = matches!(self.kind, Kind::Local | Kind::Computer);
        let height = if restart { 386. } else { 330. };
        let panel = modal(150., height);
        section(ui, panel, "Paused", &GEAR, WEAKEN);
        volume_control(
            ui,
            volume,
            Rect::new(
                panel.x + INSET,
                panel.y + PANEL_TOP,
                panel.w - 2. * INSET,
                114.,
            ),
        );
        let button = |y: f32| Rect::new(370., y, 360., CONTROL);
        if ui.button(button(360.), "Resume", false, true, Some(KeyCode::Space)) {
            self.paused = false;
        }
        let mut action = None;
        let mut y = 360. + CONTROL + GAP;
        if restart {
            if ui.button(button(y), "Restart Battle", false, true, Some(KeyCode::R)) {
                action = Some(Action::Rematch);
            }
            y += CONTROL + GAP;
        }
        if ui.button(button(y), "Main Menu", false, true, Some(KeyCode::Z)) {
            action = Some(Action::Menu);
        }
        action
    }
}

/// The fifth choice: a shield over its name, greyed out on the turn after it was used.
/// Returns whether it was chosen.
fn guard_card(ui: &Ui, slot: Rect, free: bool) -> bool {
    let hovered = free && Ui::hovered(slot);
    let rect = if free {
        card(slot, DEFENCE, hovered)
    } else {
        shadow(slot);
        frame(slot, EDGE, DISABLED);
        slot
    };
    // The icon on its block of colour, as the move cards have it, but across the top.
    draw_rectangle(
        rect.x + BORDER,
        rect.y + BORDER,
        rect.w - 2. * BORDER,
        100.,
        if free { DEFENCE } else { EDGE },
    );
    shine(rect);
    let bounce = if hovered {
        (get_time() as f32 * 11.).sin() * 4.
    } else {
        0.
    };
    let at = vec2(rect.x + (rect.w - 9. * 6.) / 2., rect.y + 27. + bounce);
    icon(&SHIELD, at.x + 3., at.y + 4., 6., INK);
    icon(&SHIELD, at.x, at.y, 6., if free { CREAM } else { MUTED });
    ui.body_centered(
        "Guard",
        Rect::new(rect.x, rect.y + 112., rect.w, 24.),
        TEXT_LARGE,
        if free { CREAM } else { MUTED },
    );
    let (label, fill) = if free { ("-50%", HEAL) } else { ("WAIT", EDGE) };
    // A touch screen has no key to show, so the tag takes the middle.
    let x = if crate::touch() {
        rect.x + (rect.w - chip_width(ui, label, TEXT)) / 2.
    } else {
        rect.x + INSET_TIGHT
    };
    chip(ui, label, x.round(), rect.y + 148., TEXT, fill);
    ui.keycap(
        "5",
        rect.right() - INSET_TIGHT - 28.,
        rect.y + 148.,
        28.,
        free,
    );
    free && (hovered && is_mouse_button_pressed(MouseButton::Left) || is_key_pressed(KeyCode::Key5))
}

/// A move's description above its card's column, clear of the cards and the ribbon.
fn tooltip(ui: &Ui, m: &Move, x: f32) {
    let lines = ui.wrapped_lines(&m.description, &ui.menu_font, MOVE_WIDTH - 2. * INSET, TEXT);
    // The card below already names the move. The narrow face's capitals are 11 tall.
    let height = 2. * INSET + 11. + (lines.len() - 1) as f32 * PROSE_LINE;
    let bottom = MOVES_Y - 2. * GAP - CONTROL_SMALL;
    let rect = Rect::new(x, bottom - height, MOVE_WIDTH, height);
    card(rect, move_style(m).0, false);
    prose(ui, &lines, rect.x + INSET, rect.y + INSET + 11.);
}
