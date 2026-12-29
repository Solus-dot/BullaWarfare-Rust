//! Online play: the connection to the lobby server, what it says, and the screens for
//! connecting, finding a room and waiting in one.

use crate::battle_screen::{BattleScreen, Kind};
use crate::select::{self, Side};
use crate::sound::{self, Sfx};
use crate::theme::*;
use crate::{Page, Ui, W, kit, net, storage};
use bulla_warfare::battle::{Battle, Character};
use bulla_warfare::protocol::{Event, Phase, Request, Room};
use macroquad::prelude::*;

/// Tailscale Funnel address of the machine running `lobby-server`.
const DEFAULT_SERVER: &str = "wss://sohoms-macbook-pro.taild9aaa2.ts.net";
/// How often a connection asks for the room list, so the server knows it is still there.
const KEEP_ALIVE: f64 = 60.;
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

pub struct Online {
    name: String,
    room_name: String,
    code: String,
    private: bool,
    pub connection: Option<net::Connection>,
    pub connected: bool,
    pub status: String,
    /// Why the server-down screen is showing, when it is.
    down: Option<&'static str>,
    connecting_since: f64,
    rooms: Vec<Room>,
    pub room: Option<Room>,
    pub seat: usize,
    countdown: u8,
    focus: usize,
    list_page: usize,
    last_list: f64,
    move_index: [usize; 2],
    /// Fighter asked for and not yet confirmed by the server, so quick presses add up.
    picking: Option<usize>,
    /// The room is gone, but its finished battle is still being watched.
    pub closed: bool,
}

impl Online {
    pub fn new() -> Self {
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
            move_index: Default::default(),
            picking: None,
            closed: false,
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
    pub fn disconnect(&mut self) {
        self.connection = None;
        self.connected = false;
        self.room = None;
        self.rooms.clear();
        self.down = None;
        self.status.clear();
        self.picking = None;
        self.closed = false;
    }
    fn pick(&mut self, character: usize) {
        if self.send(Request::Select { character }) {
            self.picking = Some(character);
        }
    }
    /// The server stopped answering, or never did.
    fn server_down(&mut self) {
        let what = if self.connected {
            "Connection lost"
        } else {
            "Server down"
        };
        self.disconnect();
        self.down = Some(what);
    }
    fn draw_server_down(&mut self, ui: &Ui, what: &str) {
        let paint = |rows: &[&str], x: f32, y: f32| {
            for (row, line) in rows.iter().enumerate() {
                for (column, cell) in line.bytes().enumerate() {
                    let color = match cell {
                        b'#' => INK,
                        b'o' => Color::from_rgba(183, 193, 214, 255),
                        // The case lights blink.
                        b'r' if get_time() % 1. < 0.5 => CORAL,
                        b's' | b'r' => EDGE,
                        b'y' => ACCENT,
                        b'g' => MUTED,
                        _ => continue,
                    };
                    draw_rectangle(x + column as f32 * 8., y + row as f32 * 8., 8., 8., color);
                }
            }
        };
        // Ends one inset below the button.
        let panel = modal(110., 500. + CONTROL + INSET - 110.);
        kit::section(ui, panel, what, &kit::GLOBE, ATTACK);
        paint(&SAD_SERVER, 422., 200.);
        paint(&UNPLUGGED, 638., 336.);
        if get_time() % 0.6 < 0.4 {
            paint(&SPARK, 390., 192.);
            paint(&SPARK, 674., 216.);
        }
        ui.body_centered(
            "Offline play still works.",
            Rect::new(200., 426., 700., 28.),
            16,
            CREAM,
        );
        if kit::color_button(
            ui,
            Rect::new(370., 500., 360., CONTROL),
            "Try Again",
            BOOST,
            Some(KeyCode::Enter),
        ) {
            self.connect();
        }
    }
    pub fn send(&mut self, request: Request) -> bool {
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
        // A phone's keyboard only opens for the page, so it asks in a box of its own. On
        // release, or the lifted finger would be lost to that box.
        #[cfg(target_arch = "wasm32")]
        if crate::touch() && Ui::hovered(rect) && is_mouse_button_released(MouseButton::Left) {
            let question = match field {
                2 => "Your name",
                3 => "Room name",
                _ => "Room code",
            };
            if let Some(typed) = crate::web::prompt(question, value) {
                *value = typed
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(limit)
                    .collect();
            }
        }
        kit::well(rect, if *focus == field { ACCENT } else { EDGE });
        if *focus == field {
            let command = [
                KeyCode::LeftSuper,
                KeyCode::RightSuper,
                KeyCode::LeftControl,
                KeyCode::RightControl,
            ]
            .into_iter()
            .any(is_key_down);
            if command && is_key_pressed(KeyCode::A) {
                value.clear();
            }
            if is_key_pressed(KeyCode::Backspace) {
                value.pop();
            }
            while let Some(c) = get_char_pressed() {
                // macOS reports arrow and function keys as private-use characters.
                let symbol = c.is_control() || ('\u{F700}'..='\u{F8FF}').contains(&c);
                if !command && !symbol && value.chars().count() < limit {
                    value.push(c);
                }
            }
        }
        let mut shown = value.as_str();
        while ui.body_width(shown, TEXT) > rect.w - 2. * INSET_TIGHT {
            shown = &shown[shown.chars().next().map_or(0, char::len_utf8)..];
        }
        // Capitals stand seven eighths of the size above the baseline.
        ui.body(
            shown,
            rect.x + INSET_TIGHT,
            rect.y + (rect.h + 14.) / 2.,
            TEXT,
            CREAM,
        );
        if *focus == field && get_time() % 1. < 0.5 {
            let x = rect.x + INSET_TIGHT + 2. + ui.body_width(shown, TEXT);
            draw_rectangle(x, rect.y + (rect.h - 18.) / 2., 2., 18., CREAM);
        }
    }
    pub fn draw(&mut self, ui: &Ui, roster: &[Character], age: f64) {
        let previous = self.name.clone();
        if self.connected && is_key_pressed(KeyCode::Tab) {
            self.focus = match self.focus {
                3 => 4,
                4 => 0,
                _ => 3,
            };
        }
        if let Some(what) = self.down {
            self.draw_server_down(ui, what);
        } else if !self.connected {
            self.draw_connect(ui);
        } else if let Some(room) = self.room.clone() {
            match room.phase {
                Phase::Lobby => self.draw_lobby(ui, &room),
                Phase::Selection | Phase::Countdown => self.draw_selection(ui, roster, &room, age),
                _ => {}
            }
            if ui.button(
                Rect::new(W - MARGIN - 160., MARGIN, 160., CONTROL),
                "Leave",
                false,
                true,
                Some(KeyCode::Escape),
            ) {
                self.send(Request::Leave);
            }
        } else {
            self.draw_room_list(ui);
        }
        if previous != self.name && bulla_warfare::protocol::valid_name(&self.name) {
            storage::save("player.txt", &self.name);
        }
        if !self.status.is_empty() {
            let toast = Rect::new(MARGIN, BOTTOM_ROW, W - 2. * MARGIN, CONTROL);
            kit::card(toast, ACCENT, false);
            let text = Rect::new(toast.x + INSET, toast.y, toast.w - 2. * INSET, toast.h);
            ui.body_centered(&self.status, text, TEXT, CREAM);
        }
    }

    /// The name field and the button that connects.
    fn draw_connect(&mut self, ui: &Ui) {
        let panel = modal(240., 226.);
        let content = Rect::new(panel.x + INSET, panel.y, panel.w - 2. * INSET, panel.h);
        kit::section(ui, panel, "Play Together", &kit::GLOBE, BOOST);
        ui.body(
            "Your name",
            content.x,
            panel.y + PANEL_TOP + 14.,
            TEXT,
            CREAM,
        );
        // The only field, so it always has the keyboard.
        self.focus = 2;
        Self::input(
            ui,
            Rect::new(content.x, panel.y + 98., content.w, CONTROL),
            &mut self.name,
            &mut self.focus,
            2,
            15,
        );
        if kit::action(
            ui,
            Rect::new(
                panel.x + (panel.w - 360.) / 2.,
                panel.y + 162.,
                360.,
                CONTROL,
            ),
            if self.connection.is_some() {
                "Connecting..."
            } else {
                "Connect"
            },
            BOOST,
            self.connection.is_none(),
            Some(KeyCode::Enter),
        ) {
            if bulla_warfare::protocol::valid_name(&self.name) {
                self.connect();
            } else {
                self.status = "Enter a player name".into();
            }
        }
    }

    /// The room's code and who is in it.
    fn draw_lobby(&mut self, ui: &Ui, room: &Room) {
        let header = modal(90., 130.);
        kit::section(ui, header, &room.name, &kit::GLOBE, BOOST);
        kit::banner(ui, &room.code, 550., 202., 48, ACCENT);
        // One card a side, in the colours the two will fight in.
        let cards = Rect::new(header.x, header.bottom() + GROUP_GAP, header.w, 150.);
        let width = (cards.w - VS_GAP) / 2.;
        for (p, player) in room.players.iter().enumerate() {
            let x = cards.x + p as f32 * (width + VS_GAP);
            let slot = Rect::new(x, cards.y, width, cards.h);
            kit::card(slot, TEAM[p], false);
            let tag = ["HOST", "GUEST"][p];
            let tag_width = kit::chip_width(ui, tag, TEXT);
            let x = slot.x + (slot.w - tag_width) / 2.;
            kit::chip(ui, tag, x, slot.y + INSET, TEXT, TEAM[p]);
            ui.body_centered(
                player.as_deref().unwrap_or("Waiting..."),
                Rect::new(slot.x + INSET, slot.y + 70., slot.w - 2. * INSET, 48.),
                TEXT_LARGE,
                if player.is_some() { CREAM } else { MUTED },
            );
        }
        kit::versus(ui, 550., cards.y + cards.h / 2., 32);
        let first = Rect::new(370., cards.bottom() + GROUP_GAP, 360., CONTROL);
        if self.seat != 0 {
            kit::card(first, ACCENT, false);
            ui.body_centered("Waiting for the host", first, TEXT, CREAM);
        } else {
            let full = room.players[1].is_some();
            if kit::action(ui, first, "Start Game", HEAL, full, Some(KeyCode::Enter)) {
                self.send(Request::Start);
            }
            if full
                && ui.button(
                    Rect::new(first.x, first.bottom() + GAP, first.w, CONTROL),
                    "Remove Guest",
                    false,
                    true,
                    None,
                )
            {
                self.send(Request::Kick);
            }
        }
    }

    /// Character select, with each side's choice and whether it is ready.
    fn draw_selection(&mut self, ui: &Ui, roster: &[Character], room: &Room, age: f64) {
        let selecting = room.phase == Phase::Selection;
        let mine = room.selected[self.seat];
        let ready = room.ready[self.seat];
        if selecting && !ready {
            let chosen = self.picking.or(mine);
            let current = chosen.unwrap_or(0);
            let character = select::navigation(current, roster.len()).or_else(|| {
                (chosen.is_none() && is_key_pressed(KeyCode::Enter)).then(|| {
                    sound::play(Sfx::Blip);
                    current
                })
            });
            if let Some(character) = character {
                self.pick(character);
            }
        }
        // Once ready, the two panels say who is still being waited for.
        if !selecting {
            let countdown = format!("Starting in {}...", self.countdown);
            select::title(ui, &countdown, ACCENT);
        } else if !ready {
            select::title(ui, "Choose your fighter", TEAM[self.seat]);
        }
        let open = selecting && !ready;
        if let Some(character) = select::grid(ui, roster, room.selected, "P2", open, age) {
            self.pick(character);
        }
        for p in 0..2 {
            let own = p == self.seat;
            let side = Side {
                owner: room.players[p].as_deref().unwrap_or("Player"),
                fighter: room.selected[p],
                ready: room.ready[p],
                enabled: own && selecting && mine.is_some(),
                key: (own && selecting).then_some(KeyCode::Enter),
            };
            if select::panel(ui, roster, p, side, &mut self.move_index[p], age) {
                self.send(Request::Ready { ready: !ready });
            }
        }
        select::versus(ui);
    }

    /// Making a room, joining one by code, and the public rooms to choose from.
    fn draw_room_list(&mut self, ui: &Ui) {
        let half = (W - 2. * MARGIN - GAP) / 2.;
        let create = Rect::new(MARGIN, 90., half, 188.);
        kit::section(ui, create, "Create a Room", &kit::PLAY, BOOST);
        let join = Rect::new(create.right() + GAP, 90., half, 188.);
        kit::section(ui, join, "Join by Code", &kit::DOOR, HEAL);
        // Two rows of controls in each, the same inset from every side.
        let (first_row, second_row) = (create.y + PANEL_TOP, create.y + PANEL_TOP + CONTROL + GAP);
        let inner = half - 2. * INSET;
        Self::input(
            ui,
            Rect::new(create.x + INSET, first_row, inner, CONTROL),
            &mut self.room_name,
            &mut self.focus,
            3,
            15,
        );
        if ui.button(
            Rect::new(create.x + INSET, second_row, 180., CONTROL),
            if self.private { "Private" } else { "Public" },
            self.private,
            true,
            None,
        ) {
            self.private = !self.private;
        }
        if kit::color_button(
            ui,
            Rect::new(
                create.x + INSET + 180. + GAP,
                second_row,
                inner - 180. - GAP,
                CONTROL,
            ),
            "Create Room",
            BOOST,
            (self.focus != 4).then_some(KeyCode::Enter),
        ) {
            self.send(Request::Create {
                name: self.room_name.trim().to_owned(),
                private: self.private,
            });
        }
        Self::input(
            ui,
            Rect::new(join.x + INSET, first_row, inner, CONTROL),
            &mut self.code,
            &mut self.focus,
            4,
            6,
        );
        if kit::action(
            ui,
            Rect::new(join.x + INSET, second_row, inner, CONTROL),
            "Join Room",
            HEAL,
            self.code.len() == 6,
            (self.focus == 4).then_some(KeyCode::Enter),
        ) {
            self.send(Request::Join {
                code: self.code.clone(),
            });
        }
        self.code = self.code.trim().to_ascii_uppercase();
        let row_width = W - 2. * MARGIN;
        if self.rooms.is_empty() {
            let empty = Rect::new(MARGIN, create.bottom() + GROUP_GAP, row_width, 90.);
            kit::card(empty, WEAKEN, false);
            ui.body_centered("No open rooms yet", empty, TEXT_LARGE, CREAM);
        } else {
            kit::banner(ui, "Open Rooms", 550., 326., TEXT_LARGE, ACCENT);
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
            let y = 346. + row as f32 * (CONTROL + GAP_TIGHT);
            if ui.button(
                Rect::new(MARGIN, y, row_width, CONTROL),
                &format!(
                    "{} / {}",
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
        if self.list_page > 0
            && ui.button(
                Rect::new(MARGIN, 612., 200., CONTROL),
                "Previous",
                false,
                true,
                None,
            )
        {
            self.list_page -= 1;
        }
        if (self.list_page + 1) * 5 < self.rooms.len()
            && ui.button(
                Rect::new(W - MARGIN - 200., 612., 200., CONTROL),
                "Next",
                false,
                true,
                None,
            )
        {
            self.list_page += 1;
        }
    }

    /// Applies what the server has said, and gives up on one that never answers.
    pub fn poll(
        &mut self,
        roster: &[Character],
        page: &mut Page,
        battle: &mut Option<BattleScreen>,
        disconnected_until: &mut f64,
    ) {
        while let Some(event) = self.connection.as_ref().and_then(net::Connection::poll) {
            let event = match event {
                Ok(event) => event,
                Err(error) => {
                    eprintln!("Lobby connection lost: {error}");
                    if *page == Page::Battle || self.room.is_some() {
                        *page = Page::Online;
                        *battle = None;
                    }
                    self.server_down();
                    break;
                }
            };
            match event {
                Event::Welcome => {
                    self.connected = true;
                    self.focus = 0;
                    self.status.clear();
                    self.send(Request::List);
                }
                Event::Rooms { rooms }
                    if rooms.len() <= 64 && rooms.iter().all(|r| valid_room(r, roster.len())) =>
                {
                    self.rooms = rooms;
                }
                Event::Room { room, seat } if seat < 2 && valid_room(&room, roster.len()) => {
                    if room.phase == Phase::Lobby {
                        *page = Page::Online;
                        *battle = None;
                    }
                    if room.phase != Phase::Selection || room.selected[seat] == self.picking {
                        self.picking = None;
                    }
                    if room.phase != Phase::Countdown {
                        self.countdown = 3;
                    }
                    self.seat = seat;
                    self.room = Some(room);
                    self.status.clear();
                }
                Event::Countdown { seconds } if seconds <= 3 => {
                    self.countdown = seconds;
                }
                Event::Started { selected }
                    if selected.iter().all(|i| *i < roster.len()) && self.room.is_some() =>
                {
                    let state = Battle::new(selected, roster);
                    *battle = Some(BattleScreen::new(state, Kind::Online));
                    self.closed = false;
                    *page = Page::Battle;
                }
                Event::Battle {
                    round,
                    battle: state,
                } if self.room.as_ref().is_some_and(|r| {
                    state.valid_snapshot(roster, r.selected) && round == r.round + 1
                }) =>
                {
                    if let Some(screen) = battle {
                        screen.receive(state);
                    }
                    if let Some(room) = &mut self.room {
                        room.round = round;
                    }
                }
                // The result is in: let it be watched to the end.
                Event::Left { reason }
                    if !reason.is_empty()
                        && *page == Page::Battle
                        && battle.as_ref().is_some_and(BattleScreen::decided) =>
                {
                    self.closed = true;
                }
                Event::Left { reason } => {
                    // No reason: the player asked to leave, so nothing needs saying.
                    *page = if !reason.is_empty() && (self.room.is_some() || *page == Page::Battle)
                    {
                        *disconnected_until = get_time() + 2.;
                        Page::Disconnected
                    } else {
                        Page::Online
                    };
                    self.room = None;
                    self.status = reason;
                    *battle = None;
                }
                Event::Error { message: error } => {
                    // Refused before the welcome: let the player try again.
                    if !self.connected {
                        self.connection = None;
                    }
                    self.status = error;
                }
                _ => {
                    self.status = "Invalid message from server".into();
                    self.connection = None;
                    self.connected = false;
                    self.room = None;
                    *page = Page::Online;
                    *battle = None;
                    break;
                }
            }
        }
        if !self.connected
            && self.connection.is_some()
            && get_time() - self.connecting_since > CONNECT_TIMEOUT
        {
            self.server_down();
        }
        // The server drops a connection that asks for nothing, as a host waiting for a
        // friend otherwise would.
        if self.connected && get_time() - self.last_list > KEEP_ALIVE {
            self.send(Request::List);
            self.last_list = get_time();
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
