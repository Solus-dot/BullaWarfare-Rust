#!/usr/bin/env python3
"""Synthesizes the game's 8-bit sound effects into assets/sfx. They are original to this
project, so they need no licence or credit. Run it again after changing a sound."""

import random
import struct
import wave
from pathlib import Path

RATE = 22050
OUT = Path(__file__).resolve().parent.parent / "assets" / "sfx"


def tone(start, seconds, volume=0.3, end=None, duty=0.5, attack=0.004, release=0.03):
    """A square wave, sliding from `start` to `end` hertz."""
    end = end or start
    total = int(RATE * seconds)
    phase = 0.0
    samples = []
    for i in range(total):
        t = i / RATE
        phase += (start + (end - start) * i / total) / RATE
        envelope = min(1.0, t / attack, (seconds - t) / release)
        samples.append((volume if phase % 1 < duty else -volume) * envelope)
    return samples


def noise(seconds, volume=0.25):
    """A crunchy burst that dies away."""
    random.seed(7)
    total = int(RATE * seconds)
    samples, held = [], 0.0
    for i in range(total):
        if i % 6 == 0:
            held = random.uniform(-1, 1)
        samples.append(held * volume * (1 - i / total) ** 2)
    return samples


def mix(*tracks):
    length = max(len(t) for t in tracks)
    return [sum(t[i] for t in tracks if i < len(t)) for i in range(length)]


def rest(seconds):
    return [0.0] * int(RATE * seconds)


def save(name, samples):
    OUT.mkdir(parents=True, exist_ok=True)
    with wave.open(str(OUT / f"{name}.wav"), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes(
            b"".join(struct.pack("<h", int(max(-1, min(1, s)) * 32767)) for s in samples)
        )


C5, E5, G5, C6 = 523.25, 659.25, 783.99, 1046.5

# A button press: two quick rising notes.
save("click", tone(880, 0.035, 0.28, duty=0.25) + tone(1320, 0.055, 0.28, duty=0.25))
# The cursor moving or text skipping: one soft tick.
save("blip", tone(660, 0.04, 0.18, duty=0.25))
# Knock-out: a falling sweep over a crash.
save("game_over", mix(tone(520, 0.7, 0.26, end=70), noise(0.45)))
# A hit landing: a low thud under a short crunch.
save("hit", mix(tone(160, 0.12, 0.34, end=50), noise(0.09, 0.3)))
# A critical hit: a sharp crack, then a heavier thud.
save(
    "crit",
    noise(0.03, 0.6)
    + mix(tone(220, 0.26, 0.32, end=40), noise(0.2, 0.4), tone(1760, 0.08, 0.16, end=440, duty=0.25)),
)
# A blocked hit: two ringing notes that clash.
save(
    "guard",
    mix(tone(990, 0.22, 0.17, duty=0.25, release=0.18), tone(1397, 0.22, 0.15, duty=0.125, release=0.18)),
)
# Poison: three rising bubbles.
save(
    "poison",
    tone(220, 0.06, 0.24, end=440) + rest(0.03) + tone(260, 0.06, 0.2, end=560)
    + rest(0.02) + tone(300, 0.08, 0.2, end=700),
)
# Healing: a quick sparkle up a major chord that lingers at the top.
save(
    "heal",
    tone(C5, 0.05, 0.5) + tone(E5, 0.05, 0.5) + tone(G5, 0.05, 0.5) + tone(C6, 0.05, 0.5)
    + tone(E5 * 2, 0.22, 0.45, duty=0.25, release=0.2),
)
# A stat raised: three power-up sweeps, each higher than the last.
save(
    "buff",
    tone(220, 0.08, 0.5, end=440, duty=0.25) + tone(330, 0.08, 0.5, end=660, duty=0.25)
    + tone(440, 0.18, 0.5, end=990, duty=0.25, release=0.08),
)
# A stat lowered: the same idea sliding down into a drone.
save(
    "debuff",
    tone(440, 0.1, 0.5, end=240, duty=0.125) + tone(330, 0.1, 0.5, end=180, duty=0.125)
    + tone(230, 0.26, 0.5, end=70, release=0.12),
)
# Victory: a rising fanfare onto a held chord.
save(
    "victory",
    tone(C5, 0.11) + tone(E5, 0.11) + tone(G5, 0.11) + tone(C6, 0.22) + rest(0.05)
    + tone(G5, 0.11)
    + mix(tone(C6, 0.75, 0.2, release=0.25), tone(E5, 0.75, 0.12, release=0.25),
          tone(G5, 0.75, 0.12, release=0.25)),
)
# Defeat: four notes stepping down into a low, long one.
save(
    "defeat",
    tone(392, 0.28, duty=0.25) + rest(0.04) + tone(370, 0.28, duty=0.25) + rest(0.04)
    + tone(349, 0.28, duty=0.25) + rest(0.04)
    + mix(tone(330, 0.9, 0.24, end=294, release=0.4), tone(165, 0.9, 0.14, release=0.4)),
)
