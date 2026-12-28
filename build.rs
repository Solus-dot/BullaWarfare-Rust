//! Builds the roster into the program from `assets/characters`: `roster.json` lists the
//! fighters in character select order, and each one has a folder of that name holding
//! `character.json` and `sprite.png`.

use std::{env, fs, path::Path, process::Command};

fn main() {
    // Cargo watches everything under a directory.
    println!("cargo::rerun-if-changed=assets/characters");
    // Shown on the main menu, so anyone can tell which build they are running.
    println!("cargo::rerun-if-changed=.git/logs/HEAD");
    let commit = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|git| git.status.success())
        .and_then(|git| String::from_utf8(git.stdout).ok());
    println!(
        "cargo::rustc-env=COMMIT={}",
        commit.as_deref().map_or("unknown", str::trim)
    );
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/characters");
    let roster = fs::read_to_string(root.join("roster.json")).expect("cannot read roster.json");
    // JSON has no comments of its own, so whole-line `//` ones are dropped first.
    let list: String = roster
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let ids: Vec<String> =
        serde_json::from_str(&list).expect("roster.json must be a list of folder names");

    // Each entry: folder, the sprite's texture name, the data.
    let mut characters = String::new();
    let mut sprites = String::new();
    // A game and a server built from different fighters must not be matched. FNV-1a,
    // because the standard hasher may change between the Rust versions building the two.
    let mut fingerprint = 0xcbf2_9ce4_8422_2325_u64;
    for (i, id) in ids.iter().enumerate() {
        assert!(!ids[..i].contains(id), "roster.json lists {id} twice");
        let data = root.join(id).join("character.json");
        let sprite = root.join(id).join("sprite.png");
        for file in [&data, &sprite] {
            assert!(file.is_file(), "{} is missing", file.display());
        }
        let text = fs::read(&data).expect("cannot read character.json");
        for byte in id.bytes().chain(text) {
            fingerprint = (fingerprint ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
        let texture = format!("assets/characters/{id}/sprite.png");
        characters += &format!("    ({id:?}, {texture:?}, include_str!({data:?})),\n");
        sprites += &format!("    ({texture:?}, include_bytes!({sprite:?})),\n");
    }

    for entry in fs::read_dir(&root).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.path().is_dir() && !ids.contains(&name) {
            println!(
                "cargo::warning=assets/characters/{name} is not in roster.json, so it is left out"
            );
        }
    }

    println!("cargo::rustc-env=ROSTER_FINGERPRINT={fingerprint:016x}");

    let generated = format!(
        "pub static CHARACTERS: &[(&str, &str, &str)] = &[\n{characters}];\n\n\
         pub static SPRITES: &[(&str, &[u8])] = &[\n{sprites}];\n"
    );
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("roster.rs");
    fs::write(out, generated).unwrap();
}
