pub mod battle;
pub mod protocol;
/// The fighters, as `build.rs` found them under `assets/characters`.
pub mod roster {
    include!(concat!(env!("OUT_DIR"), "/roster.rs"));
}
#[cfg(not(target_arch = "wasm32"))]
pub mod wire;
