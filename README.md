# BullaWarfare Rust port

**[Play in your browser](https://solus-dot.github.io/BullaWarfare-Rust/)**

A two-player, turn-based fighting game in Rust and Macroquad, with 13 characters and 52 moves. It began as a port of a Unity game; [PORTING.md](PORTING.md) records how it differs.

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

The game connects to `wss://sohoms-macbook-pro.taild9aaa2.ts.net` by default (`DEFAULT_SERVER` in `src/main.rs`). Only the host Mac needs Tailscale. It must stay awake, with the server running, while anyone plays. For local play, run the server with `--local` and start the desktop game with `BULLAWARFARE_SERVER=ws://127.0.0.1:8787`.

**Restart the server after updating the game**: it rejects players running another version.

The server limits what one client can do: 128 connections in all and 8 from one internet address (taken from the `X-Forwarded-For` header Funnel adds), 60 messages a second, and it drops connections that send nothing for 15 minutes. It prints the address of each player who connects.

Open two game instances. On each instance, choose Online Play, enter a player name, and connect. If the server does not answer, the game shows a "Server down" screen with a retry button. Create a room on one instance. Join it from the public list or enter its six-letter code on the other instance. The host starts character selection. Each player selects a character and presses Lock In. The countdown runs from 3 to 0.

Players take turns, host first, under the same rules as offline play. The server resolves each move and sends the new state to both. Neither player's game calculates online results. There is no direct peer-to-peer socket or host migration. A private room is omitted from the public list; anyone with its code can join.

The server defaults to loopback. The client requires `wss://` for public internet endpoints. The server itself uses plain WebSocket; Funnel or another TLS reverse proxy provides `wss://`.

## Browser version

```sh
rustup target add wasm32-unknown-unknown   # once
./tools/build_web.sh
```

This writes a static site to `dist/web` and zips it to `dist/bulla-web.zip`. To try it locally, run `python3 -m http.server -d dist/web` and open the address it prints. To publish it, upload the zip to a static host such as itch.io.

Pushing to `main` builds and publishes this site to GitHub Pages (`.github/workflows/pages.yml`).

The page only contains the game. Online play still needs `lobby-server` running, reached over `wss://` from an `https://` page. Browser and desktop players can share a room. Preferences are kept in the browser's local storage. The browser version has no Exit button and needs a keyboard. It opens behind a start screen: browsers play no sound until you click or press a key.

## Controls

- Main menu: Enter opens Play, O starts offline selection, N opens the lobby, V opens options, C opens credits, and Esc exits.
- Offline selection: use the arrow keys to preview and Enter to lock in, or click a character to preview, then click it again. Select Player 1 first, then Player 2. F resets; Space starts once both are ready. A/D and J/L change the move descriptions.
- Online input: in the lobby, Tab moves between fields and clears focus after the last field. Backspace removes a character. Cmd+A or Ctrl+A clears the field. Enter connects, creates a room, or joins when the code field has focus. With no input focus, 1–5 joins a visible public room.
- In a room: Enter starts selection for the host. The arrows change your character. Enter selects Sohom if none is selected, then locks in or takes it back; the battle starts once both are ready. A/D and J/L change the move descriptions. Esc leaves.
- Battle: 1–4 or click a move, on your turn. Messages advance automatically. Space moves battle text along; long messages turn pages. Esc opens pause.
- Offline victory: R rematch, X character selection, Z main menu.
- Online victory: Space returns to the lobby browser.

## Music and builds

The tracks are mono 22050 Hz. The desktop game embeds the WAV files; the browser build, which players download, embeds the MP3 copies. After changing a track, re-encode it with `lame -b 64 assets/NAME.wav assets/NAME.mp3`. None needs a credit:

- `menu`: [Pixel Song #8](https://pixabay.com/sound-effects/musical-026491-pixel-song-8-72675/), Pixabay Content License.
- `selection` and `battle`: Level 1 and Level 3 from [5 Chiptunes (Action)](https://opengameart.org/content/5-chiptunes-action) by Juhani Junkala, CC0.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Windows and Linux builds have not been checked. There are no automated tests.

## Code

- `src/battle.rs`: content validation and the combat rules.
- `src/main.rs`: menus, lobby, audio and network event handling.
- `src/select.rs`: character select, shared by offline and online play.
- `src/kit.rs`: the cards, chips, icons and animation shared by the menus and the battle.
- `src/sound.rs`: button, knock-out, victory and defeat effects. `tools/make_sounds.py` synthesizes them into `assets/sfx`; they are original to this project.
- `tools/make_border.py`: draws `web/border.png`, the IIT Kanpur campus that surrounds the game on the website. It needs Pillow.
- `src/battle_screen.rs`: battle presentation: health plates, fighters, move cards, dialogue and effects.
- `src/net.rs`: game connection worker. `src/net_web.rs` with `src/web.rs` and `web/bulla.js` is its browser counterpart.
- `src/storage.rs`: saved preferences.
- `src/assets.rs`: the embedded pictures.
- `src/protocol.rs`: room messages and shared limits.
- `src/wire.rs`: WebSocket transport, size limits, heartbeat and timeout.
- `src/bin/lobby-server.rs`: rooms, connection limits and online moves.
- `assets/characters.json`: all character and move data.

## UI Presentation

Menus, character select and battle share one look: navy cards with coloured edges and icon blocks, gold highlights and mint/coral player colours, with cards that slide in and lift under the pointer. Panels, text boxes, fields and keycaps are dark with coloured borders. Press Start 2P is used for menus, move names, battle tooltips and narration; Silkscreen handles numeric stats, tags, key hints and the move descriptions on character select. The title is lettered in Jersey 25 small capitals, from a font file cut down to those letters. All three fonts are under the SIL Open Font License (`assets/fonts/*-OFL.txt`).

The online player name saves automatically in `player.txt` beside the executable, alongside `volume.txt`. Keep the app in a writable location. `BULLAWARFARE_SERVER` overrides the built-in server address.
