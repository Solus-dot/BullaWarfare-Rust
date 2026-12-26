//! Saved preferences: files beside the executable, or localStorage in a browser.

#[cfg(target_arch = "wasm32")]
pub use crate::web::{storage_get as load, storage_set as save};

#[cfg(not(target_arch = "wasm32"))]
fn path(name: &str) -> Option<std::path::PathBuf> {
    std::env::current_exe().ok()?.parent().map(|p| p.join(name))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load(name: &str) -> Option<String> {
    std::fs::read_to_string(path(name)?).ok()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save(name: &str, value: &str) {
    if let Some(path) = path(name)
        && let Err(error) = std::fs::write(path, value)
    {
        eprintln!("Cannot save {name}: {error}");
    }
}
