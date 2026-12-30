//! Sound effects. Anything can ask for one; the main loop plays the requests once a frame.

use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound};
use std::sync::atomic::{AtomicU16, Ordering};

/// Loads a music track. Browsers decode MP3 themselves; the native decoder only reads
/// WAV, so there it is unpacked to one first.
pub async fn music(mp3: &[u8]) -> Result<Sound, macroquad::Error> {
    #[cfg(not(target_arch = "wasm32"))]
    let mp3 = &wav(mp3);
    load_sound_from_bytes(mp3).await
}

/// The track as a 16-bit WAV file.
#[cfg(not(target_arch = "wasm32"))]
fn wav(mp3: &[u8]) -> Vec<u8> {
    let audio = nanomp3::decode_all::<i16>(mp3);
    let channels = u16::from(audio.channels.map_or(1, nanomp3::Channels::num));
    let block = channels * 2;
    let bytes = audio.samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&audio.sample_rate.to_le_bytes());
    out.extend_from_slice(&(audio.sample_rate * u32::from(block)).to_le_bytes());
    out.extend_from_slice(&block.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    out.extend(audio.samples.iter().flat_map(|s| s.to_le_bytes()));
    out
}

#[derive(Clone, Copy)]
pub enum Sfx {
    Click,
    Blip,
    GameOver,
    Victory,
    Defeat,
    Hit,
    Crit,
    Guard,
    Poison,
    Heal,
    Buff,
    Debuff,
}

/// One bit per effect asked for since the last frame.
static PENDING: AtomicU16 = AtomicU16::new(0);

pub fn play(effect: Sfx) {
    PENDING.fetch_or(1 << effect as u16, Ordering::Relaxed);
}

/// The effects, in the order of `Sfx`.
pub struct Effects([Option<Sound>; 12]);

impl Effects {
    pub async fn load() -> Self {
        let mut sounds = [const { None }; 12];
        let files: [&[u8]; 12] = [
            include_bytes!("../assets/sfx/click.wav"),
            include_bytes!("../assets/sfx/blip.wav"),
            include_bytes!("../assets/sfx/game_over.wav"),
            include_bytes!("../assets/sfx/victory.wav"),
            include_bytes!("../assets/sfx/defeat.wav"),
            include_bytes!("../assets/sfx/hit.wav"),
            include_bytes!("../assets/sfx/crit.wav"),
            include_bytes!("../assets/sfx/guard.wav"),
            include_bytes!("../assets/sfx/poison.wav"),
            include_bytes!("../assets/sfx/heal.wav"),
            include_bytes!("../assets/sfx/buff.wav"),
            include_bytes!("../assets/sfx/debuff.wav"),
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
