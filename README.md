# BullaWarfare Rust port

**[Play in your browser](https://solus-dot.github.io/BullaWarfare-Rust/)**

Rust and Macroquad port of BullaWarfare. The target is the complete Unity game, including its original characters, moves and multiplayer flow. This build is still in progress. See [PORTING.md](PORTING.md) for the remaining differences.

The build includes all 13 characters and 52 moves. It uses the original portraits, backgrounds and menu music. The redesigned Sohom sprite is not used.

## Run

Open `dist/BullaWarfare.app` on the current Apple Silicon Mac, or use:

```sh
cargo run --release --bin bulla-warfare
```

Assets are embedded in the executable. Unity and bitmAPI are not needed to run the port. Volume is saved in `volume.txt` beside the executable. Use the slider or Left/Right to change it in steps of 10.

## Multiplayer service

The independent lobby and relay service replaces Unity Lobby and Relay. For internet play, run it on the host Mac and publish it with Tailscale Funnel, in two terminals:

```sh
cargo run --release --bin lobby-server -- 127.0.0.1:8787
tailscale funnel 8787
```

The game connects to `wss://sohoms-macbook-pro.taild9aaa2.ts.net` by default (`DEFAULT_SERVER` in `src/main.rs`). Only the host Mac needs Tailscale. It must stay awake, with both commands running, while anyone plays. For local play without Funnel, start the desktop game with `BULLAWARFARE_SERVER=ws://127.0.0.1:8787`.

Open two game instances. On each instance, choose Online Play, enter a player name, and connect. If the server does not answer, the game shows a "Server down" screen with a retry button. Create a room on one instance. Join it from the public list or enter its six-letter code on the other instance. The host starts character selection. Each player selects a character and presses Ready. The countdown runs from 3 to 0.

Each player submits one move per round. The server resolves both moves and sends the new state to both players. Neither player's game calculates online results. There is no direct peer-to-peer socket or host migration. A private room is omitted from the public list; anyone with its code can join.

For a second instance on this Mac, `dist/BullaWarfareGuest.app` is a separate app bundle with the same game executable. It is for local manual checks.

The server defaults to loopback. The client requires `wss://` for public internet endpoints. The server itself uses plain WebSocket; Funnel or another TLS reverse proxy provides `wss://`. Both players need the same game version and content.

## Browser version

```sh
rustup target add wasm32-unknown-unknown   # once
./tools/build_web.sh
```

This writes a static site to `dist/web` and zips it to `dist/bulla-web.zip`. To try it locally, run `python3 -m http.server -d dist/web` and open the address it prints. To publish it, upload the zip to a static host such as itch.io.

Pushing to `main` builds and publishes this site to GitHub Pages (`.github/workflows/pages.yml`).

The page only contains the game. Online play still needs `lobby-server` running, reached over `wss://` from an `https://` page. Browser and desktop players can share a room. Preferences are kept in the browser's local storage. The browser version has no Exit button and needs a keyboard. It opens behind a start screen: browsers play no sound until you click or press a key.

## Controls

- Main menu: Enter opens Play, O starts offline selection, N opens the lobby, V opens options, C opens credits, and Esc exits. The Play screen uses the original offline and online icons.
- Offline selection: use the arrow keys to preview and Enter to ready, or click a character to preview, then click it again. Select Player 1 first, then Player 2. F resets; Space starts once both are ready. A/D and J/L change the move descriptions.
- Online input: in the lobby, Tab moves between fields and clears focus after the last field. Backspace removes a character. Cmd+A or Ctrl+A clears the field. Enter connects, creates a room, or joins when the code field has focus. With no input focus, 1–5 joins a visible public room.
- In a room: Enter starts selection for the host. The arrows change your character. Enter selects Sohom if none is selected, then toggles ready; the battle starts once both are ready. A/D and J/L change the move descriptions. Esc leaves.
- Battle: 1–4 or click a move. Messages advance automatically. Space moves local battle text along; long messages turn pages. Esc opens pause.
- Offline victory: R rematch, X character selection, Z main menu.
- Online victory: Space returns both players to the lobby browser.

## Source and builds

The preserved source is [Solus-dot/BullaWarfare](https://github.com/Solus-dot/BullaWarfare), commit `331d71a7a6b8ea2ad996a7282cefd0298a5059d1`, in the sibling `BullaWarfare-Unity` directory. The port does not change that checkout.

`tools/import_unity.py` imports character prefab stats, move data, PNGs and fonts from that checkout. Run it only when you intend to refresh those generated files. The WAV tracks are mono 22050 Hz PCM. The importer does not touch them. None needs a credit:

- `menu.wav`: the original track, [Pixel Song #8](https://pixabay.com/sound-effects/musical-026491-pixel-song-8-72675/), Pixabay Content License.
- `selection.wav` and `battle.wav`: Level 1 and Level 3 from [5 Chiptunes (Action)](https://opengameart.org/content/5-chiptunes-action) by Juhani Junkala, CC0.

Rebuild after an asset change.

```sh
cargo fmt --check
cargo clippy --offline --bins --lib -- -D warnings
cargo build --release --offline --bins
```

Copy the release game executable into an app bundle after a rebuild. The current bundles are local, unsigned builds. Windows and Linux builds have not been checked. No automated tests were added or run, as requested.

## Code

- `src/battle.rs`: content validation and separate local/online combat rules.
- `src/main.rs`: menus, lobby, audio and network event handling.
- `src/select.rs`: character select, shared by offline and online play.
- `src/kit.rs`: the cards, chips, icons and animation shared by the menus and the battle.
- `src/sound.rs`: button, knock-out, victory and defeat effects. `tools/make_sounds.py` synthesizes them into `assets/sfx`; they are original to this project.
- `src/battle_screen.rs`: battle presentation: health plates, fighters, move cards, dialogue and effects.
- `src/net.rs`: game connection worker.
- `src/protocol.rs`: room messages and shared limits.
- `src/wire.rs`: WebSocket transport, size limits, heartbeat and timeout.
- `src/bin/lobby-server.rs`: rooms and online combat.
- `assets/characters.json`: all character and move data.

## UI Presentation

Menus, character select and battle share one look: navy cards with coloured edges and icon blocks, gold highlights and mint/coral player colours, with cards that slide in and lift under the pointer. Panels, text boxes, fields and keycaps are dark with coloured borders. Press Start 2P is used for menus, move names, move descriptions and narration; Silkscreen handles numeric stats, tags and key hints. The title is lettered in Jersey 25 small capitals; original portraits, backgrounds and offline/online icons remain. All three fonts are under the SIL Open Font License (`assets/fonts/*-OFL.txt`). The Unity source remains unchanged.

The online player name saves automatically in `player.txt` beside the executable, alongside `volume.txt`. Keep the app in a writable location. `BULLAWARFARE_SERVER` overrides the built-in server address. Offline winner text now reveals progressively; room departures show a two-second return overlay.
