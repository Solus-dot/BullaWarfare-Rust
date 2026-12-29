mod assets;
mod battle_screen;
mod guide;
mod kit;
mod menus;
#[cfg_attr(target_arch = "wasm32", path = "net_web.rs")]
mod net;
mod online;
mod select;
mod sound;
mod storage;
mod theme;
#[cfg(target_arch = "wasm32")]
mod web;

use battle_screen::{Action, BattleScreen, Kind, NetInfo};
use bulla_warfare::battle::{Battle, load_characters};
use bulla_warfare::gauntlet::Gauntlet;
use bulla_warfare::protocol::{Phase, Request};
use macroquad::audio::{PlaySoundParams, Sound, play_sound, set_sound_volume, stop_sound};
use macroquad::prelude::*;
use online::Online;
use select::{Mode, Selection};
use sound::Sfx;
use std::{
    cell::Cell,
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
};
use theme::*;

const W: f32 = 1100.;
const H: f32 = 800.;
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
        KeyCode::G => "G",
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

/// Whether the game is played by touch: a phone or tablet. Set once, at startup.
static TOUCH: AtomicBool = AtomicBool::new(false);

fn touch() -> bool {
    TOUCH.load(Ordering::Relaxed)
}

fn config() -> Conf {
    Conf {
        window_title: "BullaWarfare".into(),
        window_width: W as i32,
        window_height: H as i32,
        window_resizable: false,
        // Phones pack three screen pixels into each of the page's; without this the
        // lettering is scaled up into mush.
        high_dpi: cfg!(target_arch = "wasm32"),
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
    /// The volume slider is being held.
    dragging: Cell<bool>,
}

impl Ui {
    fn centered(&self, text: &str, rect: Rect, font: &Font, size: u16, color: Color) {
        let mut size = size;
        while size > 8 && kit::measure(text, font, size).width > rect.w - 24. {
            size -= 1;
        }
        let bounds = kit::measure(text, font, size);
        draw_text_ex(
            text,
            (rect.x + (rect.w - bounds.width) / 2.).round(),
            (rect.y + (rect.h - bounds.height) / 2. + bounds.offset_y).round(),
            kit::lettering(font, size, color),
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
            let advance = kit::measure(text, &self.jersey, letter_size).width;
            (letter_size, advance * stretch + bold)
        };
        let mut buffer = [0; 4];
        let width: f32 = NAME.chars().map(|c| letter(c, &mut buffer).1).sum();
        let cap = kit::measure("B", &self.jersey, size).offset_y;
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
                        font_scale_aspect: stretch,
                        ..kit::lettering(&self.jersey, letter_size, color)
                    },
                );
            }
            x += advance;
        }
    }

    /// Keys as tall as a move card's carry larger lettering.
    fn keycap_text(height: f32) -> u16 {
        if height >= 28. { 16 } else { 8 }
    }

    /// How wide a key is drawn: nothing on a touch screen, which has none to press.
    fn keycap_width(&self, name: &str, height: f32) -> f32 {
        if touch() {
            return 0.;
        }
        if matches!(name, "Left" | "Right" | "Up" | "Down") {
            height
        } else {
            (self.body_width(name, Self::keycap_text(height)) + 12.).max(height)
        }
    }

    /// A keyboard key with `name` on its raised face; the four arrows are drawn.
    fn keycap(&self, name: &str, x: f32, y: f32, height: f32, enabled: bool) {
        if touch() {
            return;
        }
        let width = self.keycap_width(name, height);
        let (x, y) = (x.round(), y.round());
        // One flat face with clipped corners, standing on its own shadow.
        let (fill, ink) = if enabled {
            (EDGE, CREAM)
        } else {
            (NIGHT_LIGHT, MUTED)
        };
        let face = Rect::new(x, y, width, height - 4.);
        for (top, color) in [(y + 4., INK), (y, fill)] {
            draw_rectangle(x + 2., top, width - 4., face.h, color);
            draw_rectangle(x, top + 2., width, face.h - 4., color);
        }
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
                kit::measure(part, font, size).width
            }
        };
        let width: f32 = parts().map(advance).sum();
        let cap = kit::measure("H", font, size).offset_y;
        let baseline = (rect.y + (rect.h + cap) / 2.).round();
        let mut x = (rect.x + (rect.w - width) / 2.).round();
        for (i, part) in parts() {
            if i % 2 == 1 {
                let y = rect.y + (rect.h - key_height) / 2.;
                self.keycap(part, x, y, key_height, true);
            } else {
                draw_text_ex(part, x, baseline, kit::lettering(font, size, color));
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
        // A label never touches its button's border.
        let rect = Rect::new(rect.x + 8., rect.y, rect.w - 16., rect.h);
        let Some(key) = key.filter(|_| !touch()) else {
            self.body_centered(label, rect, size, color);
            return;
        };
        let name = key_name(key);
        let cap = self.keycap_width(name, 24.);
        let gap = if label.is_empty() { 0. } else { 10. };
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
            kit::lettering(&self.font, size, color),
        );
    }

    fn body_width(&self, s: &str, size: u16) -> f32 {
        kit::measure(s, &self.font, size).width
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

    fn wrapped_lines(&self, s: &str, font: &Font, width: f32, size: u16) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in s.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let next = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if kit::measure(&next, font, size).width > width && !line.is_empty() {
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

    /// `s` wrapped to `width` and cut into pages of `rows` lines: long text turns pages
    /// instead of shrinking, so it is the same size for every move.
    fn pages(&self, s: &str, width: f32, size: u16, rows: usize) -> Vec<Vec<String>> {
        self.wrapped_lines(s, &self.font, width, size)
            .chunks(rows)
            .map(<[String]>::to_vec)
            .collect()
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
        // A lifted finger is nowhere, though its last position stays behind. Ask the touches,
        // not the mouse they stand in for: a touch the phone takes back (a swipe from the
        // edge) never lifts the mouse button.
        if touch() && touches().is_empty() {
            return false;
        }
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
        // A finger is less exact than a pointer: buttons also take a near miss.
        let near = if touch() { 6. } else { 0. };
        let reach = Rect::new(
            rect.x - near,
            rect.y - near,
            rect.w + 2. * near,
            rect.h + 2. * near,
        );
        let hovered = enabled && Self::hovered(reach);
        // The same card the battle deals its moves on.
        let edge = if selected { ACCENT } else { EDGE };
        let face = if enabled {
            kit::card(rect, edge, hovered)
        } else {
            kit::shadow(rect);
            kit::frame(rect, edge, DISABLED);
            rect
        };
        kit::shine(face);
        self.labelled(
            key,
            label,
            Rect::new(face.x + BORDER, face.y, face.w - 2. * BORDER, face.h),
            TEXT,
            if enabled { CREAM } else { MUTED },
            enabled,
        );
        let pressed = enabled
            && ((hovered && is_mouse_button_pressed(MouseButton::Left))
                || key.is_some_and(is_key_pressed));
        if pressed {
            sound::play(Sfx::Click);
        }
        pressed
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
    Guide,
    Online,
    Disconnected,
}

/// Maps the screens' 1100 x 800 layout onto the window.
fn screen_camera() -> Camera2D {
    Camera2D {
        target: vec2(W / 2., H / 2.),
        zoom: vec2(2. / W, 2. / H),
        ..Default::default()
    }
}

#[macroquad::main(config)]
async fn main() {
    rand::srand(macroquad::miniquad::date::now().to_bits());
    let roster = match load_characters() {
        Ok(roster) => roster,
        Err(error) => {
            eprintln!("Cannot load characters: {error}");
            return;
        }
    };
    let mut textures = HashMap::new();
    for &(path, bytes) in assets::TEXTURES
        .iter()
        .chain(bulla_warfare::roster::SPRITES)
    {
        let texture = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
        texture.set_filter(FilterMode::Nearest);
        textures.insert(path, texture);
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
    // Jersey 25 cut down to the title's letters.
    let jersey =
        match load_ttf_font_from_bytes(include_bytes!("../assets/fonts/Jersey25-title.ttf")) {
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
        dragging: Cell::new(false),
    };
    ui.font.set_filter(FilterMode::Nearest);
    ui.menu_font.set_filter(FilterMode::Nearest);
    ui.jersey.set_filter(FilterMode::Nearest);
    let tracks = [
        include_bytes!("../assets/menu.mp3").as_slice(),
        include_bytes!("../assets/selection.mp3").as_slice(),
        include_bytes!("../assets/battle.mp3").as_slice(),
    ];
    let mut music: Vec<Option<Sound>> = Vec::new();
    for bytes in tracks {
        music.push(match sound::music(bytes).await {
            Ok(sound) => Some(sound),
            Err(error) => {
                eprintln!("Music unavailable: {error}");
                None
            }
        });
    }
    let effects = sound::Effects::load().await;
    let mut track = None;
    let mut volume: u8 = storage::load("volume.txt")
        .and_then(|v| v.parse().ok())
        .filter(|v| *v <= 100)
        .unwrap_or(100);
    let mut page = Page::Menu;
    let mut selection = Selection::new(Mode::TwoPlayers);
    let mut battle: Option<BattleScreen> = None;
    let mut gauntlet: Option<Gauntlet> = None;
    // The longest gauntlet streak and whose it was, saved as "7 Aarav".
    let mut best = storage::load("gauntlet.txt").and_then(|saved| {
        let (wins, name) = saved.trim().split_once(' ')?;
        Some((wins.parse::<usize>().ok()?, name.to_owned()))
    });
    let mut online = Online::new();
    // Everything is loaded, music included: the page can offer to start. Entrances
    // and music then wait for the click that does.
    #[cfg(target_arch = "wasm32")]
    {
        TOUCH.store(web::touch(), Ordering::Relaxed);
        web::ready();
        while !web::started() {
            // Drawn here so it matches the game; the page only catches the first press.
            clear_background(INK);
            set_camera(&screen_camera());
            ui.keyline(
                if touch() {
                    "Tap to start"
                } else {
                    "Click or press [any key] to start"
                },
                Rect::new(0., 0., W, H),
                &ui.font,
                TEXT,
                CREAM,
                28.,
            );
            next_frame().await;
        }
    }
    let mut menu_started = get_time();
    let mut was_menu_scene = true;
    // Entrances play from the moment the screen changes.
    let mut scene = (Page::Menu, false);
    let mut scene_since = get_time();
    let mut disconnected_until = 0.;
    let mut guide_page = 0;
    loop {
        if !is_mouse_button_down(MouseButton::Left) {
            ui.dragging.set(false);
        }
        online.poll(&roster, &mut page, &mut battle, &mut disconnected_until);
        let menu_scene = matches!(
            page,
            Page::Menu | Page::Play | Page::Options | Page::Credits | Page::Guide
        );
        if menu_scene && !was_menu_scene {
            menu_started = get_time();
        }
        was_menu_scene = menu_scene;
        clear_background(INK);
        set_camera(&screen_camera());
        // Character select, offline or online: it has its own music and backdrop.
        let choosing = page == Page::Selection
            || (page == Page::Online
                && online
                    .room
                    .as_ref()
                    .is_some_and(|r| matches!(r.phase, Phase::Selection | Phase::Countdown)));
        // The battle music gives way to the closing jingles.
        let desired_track = if page == Page::Battle {
            (!battle.as_ref().is_some_and(BattleScreen::over)).then_some(2)
        } else if choosing {
            Some(1)
        } else {
            Some(0)
        };
        if scene != (page, choosing) {
            scene = (page, choosing);
            scene_since = get_time();
        }
        let age = get_time() - scene_since;
        if track != desired_track {
            if let Some(old) = track
                && let Some(sound) = &music[old]
            {
                stop_sound(sound);
            }
            if let Some(new) = desired_track
                && let Some(sound) = &music[new]
            {
                play_sound(
                    sound,
                    PlaySoundParams {
                        looped: true,
                        volume: f32::from(volume) / 100.,
                    },
                );
            }
            track = desired_track;
        }
        if let Some(playing) = track
            && let Some(sound) = &music[playing]
        {
            set_sound_volume(sound, f32::from(volume) / 100.);
        }
        if page != Page::Battle {
            ui.image(
                if choosing {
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
        }
        let mut start_local_battle = false;
        let new_run = |fighter| Gauntlet::new(fighter, &roster, |max| rand::gen_range(0, max));
        match page {
            Page::Menu => {
                if menus::main_menu(&ui, age, &mut page, &mut selection) {
                    break;
                }
            }
            Page::Play => menus::play(&ui, age, &mut page, &mut selection),
            Page::Options => menus::options(&ui, &mut volume),
            Page::Credits => menus::credits(&ui),
            Page::Guide => guide::guide(&ui, &mut guide_page),
            Page::Online => online.draw(&ui, &roster, age),
            Page::Disconnected => {
                menus::disconnected(&ui, &mut online.status, disconnected_until, &mut page)
            }
            Page::Selection => {
                if selection.draw(&ui, &roster, age, best.as_ref()) {
                    gauntlet =
                        (selection.mode == Mode::Gauntlet).then(|| new_run(selection.selected[0]));
                    start_local_battle = true;
                }
            }
            Page::Battle => {
                let net = online.room.as_ref().map(|room| NetInfo {
                    seat: online.seat,
                    players: &room.players,
                    rematch: if room.phase == Phase::Finished {
                        room.ready
                    } else {
                        [false; 2]
                    },
                    gone: online.closed,
                });
                let action = battle
                    .as_mut()
                    .and_then(|screen| screen.draw(&ui, &roster, net, &mut volume));
                // A win counts as soon as it shows, whatever is pressed next.
                if let Some(run) = &mut gauntlet
                    && let Some(end) = battle.as_mut().and_then(BattleScreen::result)
                    && end.winner == Some(0)
                {
                    run.win(end, &roster);
                    if best.as_ref().is_none_or(|(wins, _)| run.wins > *wins) {
                        let name = roster[run.fighter].name.clone();
                        storage::save("gauntlet.txt", &format!("{} {name}", run.wins));
                        best = Some((run.wins, name));
                    }
                }
                match action {
                    Some(Action::Rematch) if online.room.is_some() => {
                        online.send(Request::Rematch);
                    }
                    Some(Action::Rematch) => {
                        // Trying a lost gauntlet again starts a new run.
                        gauntlet = gauntlet.map(|run| new_run(run.fighter));
                        start_local_battle = true;
                    }
                    Some(Action::NextFight) => start_local_battle = true,
                    Some(Action::CharacterSelect) => {
                        page = Page::Selection;
                        selection = Selection::new(selection.mode);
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
                        if online.closed {
                            online.closed = false;
                            online.room = None;
                            battle = None;
                            page = Page::Online;
                        } else {
                            online.send(Request::ReturnLobby);
                        }
                    }
                    Some(Action::Submit(index)) => {
                        let round = online.room.as_ref().map_or(0, |r| r.round);
                        online.send(Request::Move { round, index });
                    }
                    None => {}
                }
            }
        }
        if start_local_battle {
            let (state, kind) = match &gauntlet {
                Some(run) => (
                    run.battle(&roster),
                    Kind::Gauntlet {
                        fight: run.wins + 1,
                        fights: run.fights(),
                        best: best.as_ref().map_or(0, |(wins, _)| *wins),
                    },
                ),
                None => (
                    Battle::new(selection.selected, &roster),
                    if selection.mode == Mode::Computer {
                        Kind::Computer
                    } else {
                        Kind::Local
                    },
                ),
            };
            battle = Some(BattleScreen::new(state, kind));
            page = Page::Battle;
        }
        if page != Page::Menu
            && page != Page::Battle
            && page != Page::Disconnected
            && online.room.is_none()
            && if matches!(
                page,
                Page::Play | Page::Options | Page::Credits | Page::Guide
            ) {
                ui.button(
                    Rect::new(430., BOTTOM_ROW, 240., CONTROL),
                    "Back",
                    false,
                    true,
                    Some(KeyCode::Escape),
                )
            } else {
                ui.button(
                    Rect::new(W - MARGIN - 160., MARGIN, 160., CONTROL),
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
        // The bottom bar lists only keys that nothing else on screen shows.
        const ARROWS: &str = "[Left][Up][Down][Right] Choose fighter";
        let choosing_online = online
            .room
            .as_ref()
            .is_some_and(|r| r.phase == Phase::Selection && !r.ready[online.seat]);
        let hint = match page {
            Page::Battle => battle.as_ref().map_or("", BattleScreen::hint),
            Page::Selection if selection.choosing() => ARROWS,
            Page::Online if choosing_online => ARROWS,
            Page::Guide => "[Left][Right] Turn page",
            _ => "",
        };
        if !hint.is_empty() && !touch() {
            draw_rectangle(0., H - HINT_BAR, W, HINT_BAR, INK);
            ui.keyline(
                hint,
                Rect::new(MARGIN, H - HINT_BAR, W - 2. * MARGIN, HINT_BAR),
                &ui.menu_font,
                TEXT,
                WHITE,
                20.,
            );
        }
        if page == Page::Menu {
            const VERSION: &str = concat!("v ", env!("COMMIT"));
            let width = kit::measure(VERSION, &ui.menu_font, TEXT).width;
            let (x, y) = (W - MARGIN - width, H - MARGIN);
            for (offset, color) in [(2., INK), (0., CREAM)] {
                draw_text_ex(
                    VERSION,
                    x + offset,
                    y + offset,
                    kit::lettering(&ui.menu_font, TEXT, color),
                );
            }
        }
        while get_char_pressed().is_some() {}
        effects.flush(f32::from(volume) / 100.);
        next_frame().await;
    }
}
