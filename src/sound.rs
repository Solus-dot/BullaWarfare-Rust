//! Sound effects. Anything can ask for one; the main loop plays the requests once a frame.

use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy)]
pub enum Sfx {
    Click,
    Blip,
    GameOver,
    Victory,
    Defeat,
}

/// One bit per effect asked for since the last frame.
static PENDING: AtomicU8 = AtomicU8::new(0);

pub fn play(effect: Sfx) {
    PENDING.fetch_or(1 << effect as u8, Ordering::Relaxed);
}

/// The effects, in the order of `Sfx`.
pub struct Effects([Option<Sound>; 5]);

impl Effects {
    pub async fn load() -> Self {
        let mut sounds = [const { None }; 5];
        let files: [&[u8]; 5] = [
            include_bytes!("../assets/sfx/click.wav"),
            include_bytes!("../assets/sfx/blip.wav"),
            include_bytes!("../assets/sfx/game_over.wav"),
            include_bytes!("../assets/sfx/victory.wav"),
            include_bytes!("../assets/sfx/defeat.wav"),
        ];
        for (sound, bytes) in sounds.iter_mut().zip(files) {
            match load_sound_from_bytes(bytes).await {
                Ok(loaded) => *sound = Some(loaded),
                Err(error) => eprintln!("Sound unavailable: {error}"),
            }
        }
        Self(sounds)
    }

    /// Plays what was asked for this frame at `volume`, from 0 to 1.
    pub fn flush(&self, volume: f32) {
        let pending = PENDING.swap(0, Ordering::Relaxed);
        for (bit, sound) in self.0.iter().enumerate() {
            if pending & (1 << bit) != 0
                && let Some(sound) = sound
            {
                play_sound(
                    sound,
                    PlaySoundParams {
                        looped: false,
                        volume,
                    },
                );
            }
        }
    }
}
