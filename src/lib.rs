pub mod battle;
pub mod protocol;
#[cfg(not(target_arch = "wasm32"))]
pub mod wire;
