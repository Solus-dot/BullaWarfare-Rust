# Differences from the Unity game

BullaWarfare started as a port of the Unity project at [Solus-dot/BullaWarfare](https://github.com/Solus-dot/BullaWarfare), commit `331d71a7a6b8ea2ad996a7282cefd0298a5059d1`. It has since gone its own way: this file records where, and which of Unity's behaviours were kept on purpose. Older work notes are in git history.

## Rules

One set of rules covers offline and online play (`Battle::act`). They follow Unity's local `BattleSystem.cs` and `Unit.cs`:

- Player 1 (online: the host) moves first, then turns alternate. Speed does not decide the order.
- Stat stages run from -6 to +6, scaling a stat from 0.4 to 1.6. Damage is integer.
- Recoil and recharge apply even after a miss. Flinch and recharge clear together on the skipped turn.
- A critical hit (1 in 99) doubles damage; the move's own message keeps the number from before doubling.

Kept from Unity although they look odd: the weights of the random moves (Gambling, Ankara Messi, Churan, Proper All Rounder), Shower Boy changing attack, Sober Fren healing the opponent by 10%, and Equity Promise being reusable.

Changed from Unity:

- New: guarding, a hype bar and a signature move for each fighter, which takes the fourth move's place while the bar is full. Player 2 starts with a quarter bar.
- New: poison, on some moves of six fighters. Vape Cloud, Brainrot Spew, Pandora's Laddu, RCBakch*d, Churan Heatwave and Mosquito Monsoon leave it.
- New fighters: Shubh and Nikhil.
- New: play against the computer, a gauntlet run, online rematches and sounds for hits, guards and poison.
- Unity's online mode (`MPBattleSystem.cs`) had both players choose at once and ignored stages, flinch, recoil and recharge. Online play now takes turns under the rules above.
- A move whose recoil would knock out its user is refused. Unity could leave a fighter at 0 HP with no winner.
- Some names, move names, descriptions and messages differ, mostly to be safe to share. Descriptions were corrected where they contradicted the move's numbers.

## Multiplayer

Unity Lobby and Relay are replaced by `lobby-server`, which also resolves every move. There are no peer sockets, reconnection or host migration. Internet play needs the host machine running behind Tailscale Funnel.

## Presentation

The screens are redesigned and no longer follow the Unity layout. Press Start 2P, Silkscreen and Jersey 25 replace Joystix and Gumball, whose licences do not allow bundling them in a game. Character select and battle use different music, and the button and ending sounds are new.
