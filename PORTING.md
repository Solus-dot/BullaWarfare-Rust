# Port status

Reference: Unity commit `331d71a7a6b8ea2ad996a7282cefd0298a5059d1`.

The target is a 1:1 functional port. The older two-character milestone and new-art plan are superseded. Do not describe this build as a completed 1:1 port.

## Content and rules

All 13 prefab characters and their 52 moves are imported: Sohom, Ravi, Manas, Harshvardhan (shown as HVA), Aryavart, Khushal, Aditya, Sarvesh, Daksh, Aarav, Himanshu, Vrushabh (shown as Lundri) and Aaryaman. Original portraits are used. Move text and implemented values come from the source, including discrepancies between descriptions and code.

Local combat follows `BattleSystem.cs` and `Unit.cs`: Player 1 first, alternate turns, floating-point stage multipliers from 0.4 to 1.6, integer damage, true damage, healing, recoil, flinch and recharge. Recoil and recharge can apply after a miss. Insufficient HP for recoil consumes the turn. Flinch and recharge clear together on a skipped turn. The critical-hit probability is 1/99. Local critical messages retain the value before doubling damage.

Online combat follows `MPBattleSystem.cs`: both players choose a move, then the host acts first. Damage uses base attack and defence. Stage changes do not affect online damage. Critical hits change the message after HP damage has already been applied. Online combat does not enforce recoil, flinch or recharge. These are source behaviours, not balance fixes.

The random effects in Gambling, Ankara Messi, Churan and Proper All Rounder retain their source weights. Shower Boy changes attack, Dangerous Drink uses 25% recoil, and Sober Fren heals the opponent by 10%, as their source code specifies. Equity Promise remains reusable. Speed does not determine the turn order in the reference battle systems.

## Implemented flows

- Main menu, volume, credits and pause.
- Full offline selection, move descriptions, reset, battle, rematch and return controls.
- Independent public/private rooms, join code, two seats, host start, per-player selection, ready flags and countdown.
- Server combat authority over WebSocket, hidden move submissions until both players choose, round numbers and state validation.
- Host kick, room leave, disconnect handling and return to the lobby browser after victory.
- Music for menu, selection and battle. Local text reveals at 0.05 seconds per character. Online result messages advance automatically. HP bars use five steps over 0.7 seconds.

## Differences still to close

1. Scene geometry, colours, HUD layout and selection layout are not a pixel match. Some layout changes follow the user’s UI requests.
2. Combat results are calculated before presentation, but each message now carries its own fighter state. The HUD shows each online move separately. Local flinch and recharge flags clear after their messages. The server sends one complete round result rather than separate live updates.
3. The local introduction is unskippable. Space during a local message reveals it and leaves the source's final one-second wait. Normal local messages keep two seconds after the reveal. Frame scheduling can cause small timing differences.
4. Transport failure requires reconnecting. Preference files are stored beside the executable and need a writable app location.
5. The independent server preserves the room flow but, unlike Unity's host authority, calculates online combat itself. It does not implement Unity services, direct peer sockets, reconnection or host migration.
6. Internet play relies on the host Mac running the server behind Tailscale Funnel. There is no always-on service.
7. Some character names, move names, descriptions and messages differ from Unity, mostly to be safe to share. `tools/import_unity.py` keeps the port's text.
8. Character select and battle use different music from Unity, whose tracks are not licensed for use in games.
9. Numeric stats use Silkscreen instead of Joystix, whose licence does not allow bundling it in a game.
10. The title uses Jersey 25 instead of Gumball, which has no clear redistribution terms.
11. The battle screen is redesigned and no longer follows the Unity HUD: full-height arena, portrait health plates, colour-coded move cards, hit and knock-out effects. Combat rules and message timing are unchanged, except that a move lands 0.22 seconds after its message starts.

## Verification record

Formatting, Clippy with warnings denied, and release builds passed on this Apple Silicon Mac. No automated tests were added or run, as requested.

Earlier computer-use checks covered the original two-character offline match, all eight moves, recharge, victory, rematch and return to selection. Those checks preceded the full-roster and timing changes; they are not proof that every current move is correct.

The full-roster build was checked through computer use with two separate app instances and a local server. Public room discovery, joining, shared selection, ready state, countdown and two synchronized rounds worked. Both instances displayed Ravi at 431 HP after Chokehold and Bhangra, then 357 HP on the next round. This also confirmed that online damage retained its base-stat calculation despite defence stages.

After the timing update, joining by a typed six-letter code, selection and countdown worked again. The game entered battle without the local introduction. The first result was received and displayed. Further results from this check are recorded below.

Not yet checked: every move and random outcome across the full roster, all stage limits, rare critical-hit behaviour, high latency, slow connections, malformed clients, audible music, other operating systems, and a live Unity side-by-side session. macOS computer-use screenshots intermittently fail with ScreenCaptureKit error -3811; keyboard actions and a fresh app connection allowed the network check to proceed.

The updated two-instance match completed through victory. Ravi's HP changed from 505 to 431, 265, 99 and 0. Sohom retained 455 HP. Bhangra continued to raise Ravi's attack stage. Mr. Fresher was usable on consecutive online rounds, matching the source's absence of online recharge. Automatic messages completed and the winner screen appeared. Space on the host returned both instances to the empty lobby browser. No public endpoint was used.

A stale menu keystroke appeared in the room-name field when that field later received focus. The input queue is now drained at the end of each frame. Formatting, Clippy and the release build passed after this fix; the updated executable was copied to both bundles.

## UI and UX update

The user requested UI and UX polish after the initial parity work. The menu now uses separate roster and action panels. Shared buttons show stronger focus and disabled states. Text fits the available height, status messages no longer overlap footer controls, and the footer shows controls for the current screen. Offline character selection supports arrows and Enter. Text fields support clear, cursor and horizontal scrolling. Room lists have an empty state and clamp the page when rooms disappear. Original character sprites and combat rules are unchanged.

Computer-use checks confirmed the new menu, keyboard preview and confirmation of Player 1, Player 2 preview, the connection panel, successful local connection, and the empty room list. The remaining source-layout differences above now include the requested presentation changes.

## Unity menu reference correction

Inspection of `Assets/Scenes/MainMenuScene.unity` mapped title font GUID `bfa69fdf033fbc44f8e52cd67134ed07` to Gumball, menu GUID `c206bbe7775989545badea6cc7413a5c` to Joystix Monospace, and volume GUID `9a93fb97ab2ce5647a46651e69f43408` to Orange Kid. The port previously used Orange Kid for all three roles. The importer also skipped `Gumball.TTF` because its extension was uppercase; extension matching is now case insensitive.

The generic roster marketing menu was replaced with the source's Play / Options / Exit arrangement and Credits / Lobby buttons. Play opens the original offline and online icon choices. The original MenuButton and SoundSlider art is used. Credits have four separate role/name groups with proper capitalization. Options, credits, back controls and pause content share a centre line. Shared labels use measured vertical and horizontal bounds; tall battle buttons reserve separate space for move statistics.

Computer-use checks confirmed the Gumball title, original gold buttons, credits hierarchy, centred options controls, volume changing from 100 to 90 and back to 100, and the original offline/online icon screen. This is source-based restoration; a live Unity screenshot comparison has not been performed. The title includes a small gold offset for contrast, and the modal panels still use the port's dark panel treatment.

## Alignment pass before the initial commit

The connection panel now derives its heading, form fields, button and help text from one parent rectangle. The heading and help text use measured centring; field labels and values keep a shared left edge. Input text and cursors are vertically centred. Room codes, waiting-room guidance, player rows, countdowns, status messages, empty-room guidance, roster captions, preview headings, preview stats, move names and victory text now use their containing rectangles rather than estimated text positions.

Computer-use checks confirmed the updated connection panel, successful local connection, empty room list, waiting room, roster captions and move preview. Formatting, Clippy and the release build passed. No automated tests were added or run. Full multiplayer play-throughs were not repeated for this presentation-only pass.

## Battle sequence check — 18 October 2026

Each move message now includes the fighter state at that point. The HUD applies damage, healing and stat changes with the corresponding message. Online moves appear host first, one second apart, with a final one-second wait before the next choice. Local recharge and flinch remain visible until the skipped-turn message ends. The introduction cannot be skipped; Space reveals ordinary local messages with the source's final one-second wait.

Computer-use checks completed a local Sohom versus Ravi match through victory (368 HP versus 0), including repeated recharge turns, Bhangra buffs and Alt F4 damage. A separate two-instance loopback match completed selection, countdown, four rounds, victory on both clients and return of both clients to the empty room browser. During the first online move, Ravi had 339 HP while Sohom still had 455; after the second move, Sohom had 393. Ravi then reached 173, 7 and 0 HP. Both clients agreed on the final 393 versus 0 result.

The battle action panel now contains both button rows. Move details and the three local victory buttons share centre lines and equal spacing. Recharge and flinch use readable text labels. Footer instructions now distinguish local play, online play and victory controls.

Formatting, Clippy with warnings denied, release builds and diff whitespace checks passed. No automated tests were added or run. These matches do not cover every move, healing outcome, flinch outcome or critical hit. The final footer wording change was compiled but was not part of the full match checks.

A final-build spot check confirmed the readable Recharge label and local footer text. Full matches were not repeated after the footer wording change.

## Move buttons and pointer tooltip

The Unity battle scene uses MoveButton.png with dark Joystix lettering. Battle moves now reuse that pixel border with ivory fill, gold hover tint, a pressed offset and Joystix move names. Corners and border thickness retain their native size; only the edges and centre stretch. Soft stat labels show nonzero move effects and accuracy. The fixed 1020-pixel description overlay is replaced by a 340-pixel tooltip. Its height follows the wrapped description. Its position follows the pointer with an offset, flips at window edges, and stays within the game area. It is drawn after all move buttons and only while the pointer is over a move. Both battle modes use the same controls.

Formatting, Clippy with warnings denied and the release build passed. Computer use confirmed button rendering and keyboard activation of Chokehold. Pointer checks were blocked: the computer-use service returned noWindowsAvailable for mouse actions, including after raising the game window. Tooltip motion, hover tint and mouse activation have not been confirmed on screen. Both app bundles contain the updated executable. No automated tests were added or run.

The first move-card style stretched the sprite border and used heavy dark stat strips. That version was rejected. The corrected version preserves native border thickness, removes the oversized shadow and dark strips, and replaces zero-value filler with actual effects such as ATK +1 and Foe ATK -2.

Computer use confirmed the corrected Ravi cards: thin pixel borders, ATK +1 for Bhangra, Foe ATK -2 for Equity Promise, and power plus accuracy for the two attacks. Formatting, Clippy and release build passed. Both app bundles were updated.

## Heavier UI lettering

Move-effect labels now use Joystix rather than the thin body face. Shared body and centred text render with a one-pixel horizontal stroke for stronger pixel lettering. Font metrics and card geometry remain the same. Formatting, Clippy and release build passed. Both app bundles were updated. No automated tests were added or run.

## Roster grid growth

Local and online selection use one shared portrait grid. It fits the roster into the available strip by choosing columns and square tile size. Incomplete rows are centred. Small tiles show portraits, with names and moves in the fighter previews. P1 and P2 markers identify selections. Arrow navigation uses the current column count and wraps without unsigned subtraction. The full roster remains visible; there are no pages. The existing roster limit remains 64 characters.

Computer use checked a temporary 64-entry roster: all portraits fit without overlapping the previews, Left selected Fighter 64, and Up selected Fighter 42, which could be confirmed. The normal roster data was restored unchanged and both app bundles were rebuilt. Formatting, Clippy with warnings denied, release build and whitespace checks passed. No automated tests ran. Online selection uses the shared grid, but its network flow was not repeated for this layout change.

## Battle presentation update

The HUD now uses the original attack-up, attack-down, defence-up, defence-down and cooldown icons. Stage icons appear only when their stage is nonzero. The main-menu title fades in through five steps over two seconds, as configured in the Unity scene.

Local fighters and their platforms enter from opposite screen edges in 0.25-world-unit steps every 0.2 seconds. After the introduction, each fighter gets an independent random position offset every 0.8 seconds. Online fighters remain stationary, as in the source. Pause stops these presentation clocks.

Damage and healing use the original double-flash timing: 0.2 seconds tinted, 0.2 seconds white, then 0.2 seconds tinted. Each message carries explicit flash events, so healing at full HP still flashes green. HP interpolation uses a separate clock. The network version is now 0.2.1; the server and both clients must use this version.

Computer-use checks confirmed local entrance, changing idle offsets, attack-up and defence-down icons, the cooldown icon, a red damage flash, a green healing flash at full HP, restart and title fade. Formatting, Clippy and the release build passed. No automated tests were added or run.

The 0.2.1 clients also completed one round through the updated loopback relay. The host displayed Ravi’s red damage flash. The guest accepted the snapshot and showed Sohom at 393 HP, Ravi at 431 HP, and the defence-down icon. A full match and internet conditions were not repeated for this update. Both macOS app bundles contain the 0.2.1 executable.

## Bold body font

At the user’s request, Pixelify Sans Bold replaces Orange Kid across body text, controls, descriptions, character names and HUD values. The original Gumball title and Joystix headings remain. The extra one-pixel text stroke was removed. Shared text fitting can shrink long labels further to keep them inside roster tiles. The font comes from https://github.com/eifetx/Pixelify-Sans and its SIL Open Font License is included in the assets and app bundles.

Computer-use checks covered character details, descriptions and the battle HUD. Formatting, Clippy and the release build passed. Both app bundles were updated. No automated tests were added or run.

HUD colour correction: removed the cream backing rectangles from all stage and cooldown icons. The original transparent sprites now sit directly on the dark HUD panel. Both app bundles were rebuilt.

HUD legibility correction: ATK/DEF values now use white instead of muted text. Stage values are larger and use light green for increases or light red for decreases. Blue-grey badges give the original dark icons a contrasting background. This supersedes the preceding removal of all icon backings. Build and Clippy passed; both app bundles were updated.

Numeric font correction: HUD HP, ATK/DEF and stage values, offline/online character stat rows, and volume now use Joystix Monospace. Pixelify remains for names and descriptions. Computer-use checks confirmed distinct digits in character stats and the battle HUD. Release build and Clippy passed; both app bundles were updated. No automated tests were run.

Main-menu style correction: menu and Back buttons now reuse the shared dark button renderer and Pixelify labels. Play has the gold selected accent. Main actions share one width and centre line; Credits and Lobby form a paired row below them. Computer use confirmed the rebuilt main menu. Formatting, Clippy and the release build passed; both app bundles were updated. No automated tests were run.

Menu character update: replaced flat frames with stepped pixel corners, raised shadows and bevel highlights. Play uses a warm gold face and animated chevrons; other actions use dark faces with brass edges. Hover raises and lights the face, and holding the mouse presses it down. Pixelify labels and the centred layout remain. Computer use confirmed the menu appearance. Build, formatting and Clippy passed. Both app bundles were updated. Mouse hover/press was not manually checked.

## Winner Text And Connection Preferences

Offline winner text reveals at 0.05 seconds per character. Space reveals the complete winner line. Online winner text remains immediate, as in `MPBattleSystem.EndGameClientRpc`. Room departures and connection loss display the reason and a return message for two seconds before opening the lobby screen. The overlay blocks normal screen controls.

The player name and endpoint save when edited and load on launch. The saved JSON uses the same directory as the existing volume preference. Invalid saved data falls back to defaults. `BULLAWARFARE_SERVER` still overrides the saved address. Preference write errors are logged. This build needs a writable executable directory to save preferences.

Computer-use checks confirmed that `Sohom` and `ws://localhost:8787` survived a full quit and relaunch. Two clients joined one loopback room; leaving on the host showed the opponent-left panel on the guest, followed by automatic return to the browser. A local Sohom/Manas match completed through victory with Sohom at 231 HP. The completed winner line was visible; individual reveal frames were not captured. Formatting, Clippy and release builds passed. Both app bundles were updated. No automated tests were added or run.

## Consistent Retro Presentation

The user requested a cheerful, consistent presentation before the next gameplay check. One shared stepped frame now draws menus, controls, move cards, panels, text fields and the volume slider. Plum, lavender, cream and gold replace the separate navy, brass and ivory treatments. Mint and coral identify P1 and P2 and are reused for health and stage feedback. Health bars no longer use neon green. The active platform uses a gold turn marker.

Pixelify Sans Bold handles words, headings and move names. Joystix remains for numeric stats. The original Gumball title now uses a gold face and plum shadow. Original portraits and backgrounds remain. The background overlay is lighter. Full mode cards are clickable, and the shared controls retain hover, selected, disabled and press states. No combat or network rules changed in this presentation pass.

Visual checks covered the menu, options, battle HUD, move cards and description popup. Lobby screenshots failed with the intermittent macOS capture error. Formatting, Clippy and the release build passed. Gameplay and automated tests were deferred. Both app bundles were updated; an already running instance needs a relaunch for the final adjustments.

ATK/DEF icons now use their original PNG transparency directly, with no solid backing badges. Coloured stage numbers remain for legibility.


### Cream panels and navy background

HUD panels, dialogs, character details and tooltips now use cream surfaces with dark text. The screen background and shadows use navy. Gold highlights and mint/coral health bars remain. Stage values use darker green and red for contrast on cream; the original stat icons retain transparency.
