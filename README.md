# BullaWarfare Rust port

**[Play in your browser](https://solus-dot.github.io/BullaWarfare-Rust/)**

A turn-based fighting game in Rust and Macroquad, for two players or one against the computer, with 19 characters, each with four moves and a signature. It began as a port of a Unity game; [PORTING.md](PORTING.md) records how it differs.

## Rules

- **Guard** halves the next hit and stops it flinching. It cannot be used twice in a row, and true damage goes through it.
- **Hype** fills a little with every move and more with damage dealt and taken. The second player starts a quarter full.
- With a full bar, the fourth move becomes the fighter's **signature**. It uses up the bar.
- **Poison** hurts after each of the victim's turns, **blind** spoils the aim of their next two attacks, **drain** heals from the damage dealt, **cleanse** clears your own debuffs, **strip** removes the other side's boosts and **counter** sends half of the next hit back. Some moves also fill or drain the hype bar.

## Modes

- **2 Players** share one screen; **Online Play** puts them on two.
- **Vs Computer**: choose your fighter, then the computer's.
- **Gauntlet**: choose a fighter and beat all the others in a row. Health and hype carry over, half of your full health comes back after each win. The first opponents arrive weakened and barely think ahead; each one after plays better. The best streak is saved.

## Run

```sh
cargo run --release --bin bulla-warfare
```

Assets are embedded in the executable. Volume is saved in `volume.txt` beside the executable. Use the slider or Left/Right to change it in steps of 10.

## Multiplayer service

The independent lobby and relay service replaces Unity Lobby and Relay. For internet play, run it on the host Mac:

```sh
cargo run --release --bin lobby-server
```

It listens on `127.0.0.1:8787` and publishes that port with Tailscale Funnel; Ctrl+C stops both. Add `-- --local` to serve without the Funnel, or pass another address. If the server is ended some other way, such as `kill`, the Funnel can be left running: `pkill -f 'tailscale funnel'` stops it.

The game connects to `wss://sohoms-macbook-pro.taild9aaa2.ts.net` by default (`DEFAULT_SERVER` in `src/online.rs`). Only the host Mac needs Tailscale. It must stay awake, with the server running, while anyone plays. For local play, run the server with `--local` and start the desktop game with `BULLAWARFARE_SERVER=ws://127.0.0.1:8787`.

**Restart the server after updating the game**: it rejects players whose game has another version or other fighters.

The server limits what one client can do: 128 connections in all, 32 still connecting (the oldest makes way) and 8 from one internet address (taken from the `X-Forwarded-For` header Funnel adds). When all 128 are taken, a newcomer gets the place of the least busy connection from whichever address holds the most, so a crowd from a few addresses cannot shut everyone else out. One address can host 4 rooms at once. It also allows 60 messages a second, and it drops connections that send nothing for 15 minutes. A connected game asks for the room list at least once a minute, so waiting in a room does not count as silence. An address that tries 5 wrong room codes within a minute cannot join any room until the minute is up, so private rooms cannot be found by guessing. The server prints the address of each player who connects.

Open two game instances. On each instance, choose Online Play, enter a player name, and connect. If the server does not answer, the game shows a "Server down" screen with a retry button. Create a room on one instance. Join it from the public list or enter its six-letter code on the other instance. The host starts character selection. Each player selects a character and presses Lock In. The countdown runs from 3 to 0.

Players take turns, host first, under the same rules as offline play. The server resolves each move and sends the new state to both. Neither player's game calculates online results. There is no direct peer-to-peer socket or host migration. A private room is omitted from the public list; anyone with its code can join.

The server defaults to loopback. The client requires `wss://` for public internet endpoints. The server itself uses plain WebSocket; Funnel or another TLS reverse proxy provides `wss://`.

## Browser version

```sh
rustup target add wasm32-unknown-unknown   # once
./tools/build_web.sh
```

This writes a static site to `dist/web` and zips it to `dist/bulla-web.zip`. To try it locally, run `python3 -m http.server -d dist/web` and open the address it prints. To publish it, upload the zip to a static host such as itch.io.

Pushing to `main` builds and publishes this site to GitHub Pages (`.github/workflows/pages.yml`). The main menu's bottom corner shows the commit the game was built from. A browser may keep the old page for up to ten minutes after an update; an ordinary reload gets the new one.

The page only contains the game. Online play still needs `lobby-server` running, reached over `wss://` from an `https://` page. Browser and desktop players can share a room. Preferences are kept in the browser's local storage. The browser version has no Exit button. It opens behind a start screen: browsers play no sound until you click or press a key.

It also plays on phones and tablets, held sideways. Key hints are replaced by touch controls: tap a move to use it or hold it to read what it does, tap the speech box to move the text along, and use the Pause button in a battle. Tapping a name or room code field opens the phone's own text box. Android goes full screen on the first tap; on an iPhone, adding the page to the home screen hides the browser's bars.

## Controls

- Main menu: Enter opens Play, O starts a two-player selection, N opens the lobby, G opens the guide, V opens options, C opens credits, and Esc exits.
- Play: O for two players, N online, C against the computer, G for the gauntlet.
- Offline selection: use the arrow keys to preview and Enter to lock in, or click a character to preview, then click it again. Select Player 1 first, then Player 2. F resets; Space starts once both are ready. A/D and J/L change the move descriptions.
- Online input: in the lobby, Tab moves between fields and clears focus after the last field. Backspace removes a character. Cmd+A or Ctrl+A clears the field. Enter connects, creates a room, or joins when the code field has focus. With no input focus, 1–5 joins a visible public room.
- In a room: Enter starts selection for the host. The arrows change your character. Enter selects Sohom if none is selected, then locks in or takes it back; the battle starts once both are ready. A/D and J/L change the move descriptions. Esc leaves.
- Battle: 1–4 or click a move, 5 to guard, on your turn. Messages advance automatically. Space moves battle text along; long messages turn pages. Esc opens pause.
- Offline victory: R rematch (or a new gauntlet run), X character selection, Z main menu. Between gauntlet fights, Space starts the next.
- Online victory: R asks for a rematch, which starts once both have asked; Space returns to the lobby browser.

## Music and builds

The tracks are mono 22050 Hz MP3 files, the same for the desktop game and the browser. Browsers decode them; the desktop game unpacks them itself at start. To change a track, replace its file, for example with `lame -b 64 new.wav assets/NAME.mp3`. None needs a credit:

- `menu`: [Pixel Song #8](https://pixabay.com/sound-effects/musical-026491-pixel-song-8-72675/), Pixabay Content License.
- `selection` and `battle`: Level 1 and Level 3 from [5 Chiptunes (Action)](https://opengameart.org/content/5-chiptunes-action) by Juhani Junkala, CC0.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --lib
cargo build --release
```

Windows and Linux builds have not been checked. The tests load every fighter and check the battle rules; publishing the website runs them first, so a broken fighter file is never published.

## Code

- `src/battle.rs`: content validation and the combat rules.
- `src/bot.rs`: the computer's player, a Monte Carlo tree search.
- `src/gauntlet.rs`: the gauntlet's opponents and what carries between fights.
- `src/main.rs`: startup, the frame loop, music and the text and button drawing.
- `src/menus.rs`: the main menu, options and credits.
- `src/guide.rs`: the in-game guidebook. Its numbers follow `src/battle.rs`, so change them together.
- `src/online.rs`: the server connection and the lobby and room screens.
- `src/select.rs`: character select, shared by offline and online play.
- `src/theme.rs`: the design system: colours, spacing, borders, control heights and type sizes.
- `src/kit.rs`: the cards, chips, icons and animation shared by the menus and the battle.
- `src/sound.rs`: button, hit, guard, poison, knock-out, victory and defeat effects. `tools/make_sounds.py` synthesizes them into `assets/sfx`; they are original to this project.
- `tools/make_border.py`: draws `web/border.png`, the IIT Kanpur campus that surrounds the game on the website. It needs Pillow.
- `src/battle_screen.rs`: battle presentation: health plates, fighters, move cards, dialogue and effects.
- `src/net.rs`: game connection worker. `src/net_web.rs` with `src/web.rs` and `web/bulla.js` is its browser counterpart.
- `src/storage.rs`: saved preferences.
- `src/assets.rs`: the embedded pictures other than the fighters.
- `src/protocol.rs`: room messages and shared limits.
- `src/wire.rs`: WebSocket transport, size limits, heartbeat and timeout.
- `src/bin/lobby-server.rs`: rooms, connection limits and online moves.
- `assets/characters/`: one folder per fighter, with its stats and moves in `character.json` and its picture in `sprite.png` (256 x 256). `roster.json` sets their order, and `build.rs` builds them all in.

To add a fighter, copy a folder, edit its two files and add its name to `roster.json`. To change one, edit its `character.json`. A `signature` is written like a move; its `special` names a rule from `Special` in `src/battle.rs`. A `message` is just the joke, with `(name)` and `(opp_name)` for the two fighters: the game adds what happened (damage, healing, stat changes) after it. Both the game and the lobby server carry their own copy of this data, so rebuild and restart the server too.

## UI Presentation

Menus, character select and battle share one look: navy cards with coloured edges and icon blocks, gold highlights and mint/coral player colours, with cards that slide in and lift under the pointer. Panels, text boxes, fields and keycaps are dark with coloured borders. Press Start 2P is used for menus, move names and narration; Silkscreen handles numeric stats, tags, key hints and move descriptions. The title is lettered in Jersey 25 small capitals, from a font file cut down to those letters. All three fonts are under the SIL Open Font License (`assets/fonts/*-OFL.txt`).

The online player name saves automatically in `player.txt` beside the executable, alongside `volume.txt`. Keep the app in a writable location. `BULLAWARFARE_SERVER` overrides the built-in server address.
