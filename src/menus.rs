//! The screens around a match: the main menu, offline or online, options, credits and
//! the disconnected notice, plus the volume control the pause menu shares.

use crate::select::{Mode, Selection};
use crate::sound::{self, Sfx};
use crate::theme::*;
use crate::{H, Page, Ui, W, key_name, kit, storage};
use macroquad::prelude::*;

/// Returns whether Exit was chosen.
pub fn main_menu(ui: &Ui, age: f64, page: &mut Page, selection: &mut Selection) -> bool {
    // Cards slide up one after another, like the moves in battle.
    let rise = |slot: Rect, order| {
        let y = slot.y + (1. - kit::arrival(age, order)) * 520.;
        Rect::new(slot.x, y, slot.w, slot.h)
    };
    if kit::menu_card(
        ui,
        rise(Rect::new(330., 290., 440., 88.), 0),
        "Play",
        &kit::PLAY,
        ATTACK,
        KeyCode::Enter,
    ) {
        *page = Page::Play;
    }
    kit::pixel_arrow(550., 248. + kit::idle(0, 8.), 6., 3., INK);
    kit::pixel_arrow(550., 248. + kit::idle(0, 8.), 6., 0., ACCENT);
    if kit::menu_card(
        ui,
        rise(Rect::new(330., 390., 440., 68.), 1),
        "Guide",
        &kit::BOOK,
        BOOST,
        KeyCode::G,
    ) {
        *page = Page::Guide;
    }
    if kit::menu_card(
        ui,
        rise(Rect::new(330., 470., 440., 68.), 2),
        "Options",
        &kit::GEAR,
        WEAKEN,
        KeyCode::V,
    ) {
        *page = Page::Options;
    }
    if kit::menu_card(
        ui,
        rise(Rect::new(330., 550., 440., 68.), 3),
        "Credits",
        &kit::STAR,
        HEAL,
        KeyCode::C,
    ) {
        *page = Page::Credits;
    }
    // A browser tab cannot be closed by the game, so it has no Exit button.
    if !cfg!(target_arch = "wasm32")
        && kit::menu_card(
            ui,
            rise(Rect::new(330., 630., 440., 68.), 4),
            "Exit",
            &kit::DOOR,
            ATTACK,
            KeyCode::Escape,
        )
    {
        return true;
    }
    // The Play screen's two keys work from here too.
    if is_key_pressed(KeyCode::O) {
        sound::play(Sfx::Click);
        *selection = Selection::new(Mode::TwoPlayers);
        *page = Page::Selection;
    }
    if is_key_pressed(KeyCode::N) {
        sound::play(Sfx::Click);
        *page = Page::Online;
    }

    false
}

/// Two players, at one screen or two; or one against the computer.
pub fn play(ui: &Ui, age: f64, page: &mut Page, selection: &mut Selection) {
    for (side, (image, label, key, destination)) in [
        (
            "OfflineButton.png",
            "2 Players",
            KeyCode::O,
            Page::Selection,
        ),
        ("OnlineButton.png", "Online Play", KeyCode::N, Page::Online),
    ]
    .into_iter()
    .enumerate()
    {
        let slide = (1. - kit::arrival(age, side)) * [-640., 640.][side];
        let slot = Rect::new([140., 570.][side] + slide, 290., 390., 340.);
        let hovered = Ui::hovered(slot);
        let color = TEAM[side];
        let card = kit::card(slot, color, hovered);
        let art = kit::inside(card);
        draw_rectangle(art.x, art.y, art.w, 204., color);
        kit::shine(card);
        let centre = card.x + card.w / 2.;
        let hop = if hovered { kit::idle(0, 8.) } else { 0. };
        ui.image(
            &format!("assets/ui/MainMenuScene/{image}"),
            Rect::new(centre - 80., card.y + 26. - hop, 160., 160.),
            false,
            WHITE,
        );
        kit::banner(ui, label, centre, card.y + 258., TEXT_LARGE, CREAM);
        let cap = ui.keycap_width(key_name(key), 28.);
        ui.keycap(key_name(key), centre - cap / 2., card.y + 288., 28., true);
        if hovered {
            let y = slot.y - 44. + kit::idle(0, 8.);
            kit::pixel_arrow(centre, y, 6., 3., INK);
            kit::pixel_arrow(centre, y, 6., 0., ACCENT);
        }
        if (hovered && is_mouse_button_pressed(MouseButton::Left)) || is_key_pressed(key) {
            sound::play(Sfx::Click);
            *page = destination;
            if *page == Page::Selection {
                *selection = Selection::new(Mode::TwoPlayers);
            }
        }
    }
    for (side, (label, symbol, color, key, mode)) in [
        ("Vs Computer", &kit::DICE, BOOST, KeyCode::C, Mode::Computer),
        ("Gauntlet", &kit::SWORD, WEAKEN, KeyCode::G, Mode::Gauntlet),
    ]
    .into_iter()
    .enumerate()
    {
        let slide = (1. - kit::arrival(age, side + 2)) * [-640., 640.][side];
        let slot = Rect::new([140., 570.][side] + slide, 648., 390., 64.);
        if kit::menu_card(ui, slot, label, symbol, color, key) {
            *selection = Selection::new(mode);
            *page = Page::Selection;
        }
    }
}

pub fn options(ui: &Ui, volume: &mut u8) {
    let panel = modal(270., 198.);
    kit::section(ui, panel, "Options", &kit::GEAR, WEAKEN);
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
}

pub fn credits(ui: &Ui) {
    let panel = modal(215., 476.);
    kit::section(ui, panel, "Credits", &kit::STAR, HEAL);
    for (row, (role, name, color)) in [
        ("Moveset Concepts and Messages", "HVA", ATTACK),
        ("Sprites", "Khushal", BOOST),
        ("Characters", "Sabun Users and Co.", WEAKEN),
        ("Everything Else (That Guy)", "Sohom", HEAL),
    ]
    .into_iter()
    .enumerate()
    {
        let slot = Rect::new(
            panel.x + INSET,
            panel.y + PANEL_TOP + row as f32 * (88. + GAP),
            panel.w - 2. * INSET,
            88.,
        );
        kit::card(slot, color, false);
        let line = |y: f32| Rect::new(slot.x + INSET, y, slot.w - 2. * INSET, 28.);
        ui.body_centered(role, line(slot.y + 14.), TEXT, MUTED);
        ui.body_centered(name, line(slot.y + 46.), TEXT_LARGE, CREAM);
    }
}

/// Says why the room closed, then returns to the lobby at `until`.
pub fn disconnected(ui: &Ui, status: &mut String, until: f64, page: &mut Page) {
    draw_rectangle(0., 0., W, H, Color::new(0., 0., 0., 0.55));
    let panel = modal(300., 160.);
    kit::section(ui, panel, "Disconnected", &kit::DOOR, ATTACK);
    // It returns to the lobby by itself, two seconds on.
    let message = Rect::new(panel.x + INSET, 370., panel.w - 2. * INSET, 70.);
    ui.body_centered(status, message, TEXT_LARGE, CREAM);
    if get_time() >= until {
        status.clear();
        *page = Page::Online;
    }
}

pub fn volume_control(ui: &Ui, volume: &mut u8, rect: Rect) {
    ui.body_centered(
        &format!("Volume: {}%", volume),
        Rect::new(rect.x, rect.y, rect.w, 48.),
        TEXT_LARGE,
        CREAM,
    );
    let bar = Rect::new(rect.x + 90., rect.y + 74., rect.w - 180., CONTROL_SMALL);
    kit::well(bar, EDGE);
    let inner = kit::inside(kit::inside(bar));
    // Only a press that starts on the bar drags it, never one carried from another screen.
    let grab = Rect::new(bar.x - 12., bar.y - 16., bar.w + 24., bar.h + 32.);
    if is_mouse_button_pressed(MouseButton::Left) && Ui::hovered(grab) {
        ui.dragging.set(true);
    }
    draw_rectangle(
        inner.x,
        inner.y,
        inner.w * f32::from(*volume) / 100.,
        inner.h,
        ACCENT,
    );
    let knob = inner.x + inner.w * f32::from(*volume) / 100.;
    draw_rectangle(knob - 10., bar.y - BORDER, 20., bar.h + 2. * BORDER, INK);
    draw_rectangle(knob - 6., bar.y, 12., bar.h, ACCENT);
    let previous = *volume;
    if ui.dragging.get() {
        let mouse_x = mouse_position().0 * W / screen_width();
        *volume = (((mouse_x - inner.x) / inner.w * 10.).round().clamp(0., 10.) as u8) * 10;
    }
    if is_key_pressed(KeyCode::Left) {
        *volume = volume.saturating_sub(10);
        sound::play(Sfx::Blip);
    }
    if is_key_pressed(KeyCode::Right) {
        *volume = (*volume + 10).min(100);
        sound::play(Sfx::Blip);
    }
    // The keys that move it, one at each end.
    ui.keycap("Left", bar.x - 46., bar.y + 2., 28., true);
    ui.keycap("Right", bar.right() + 18., bar.y + 2., 28., true);
    if *volume != previous {
        storage::save("volume.txt", &volume.to_string());
    }
}
