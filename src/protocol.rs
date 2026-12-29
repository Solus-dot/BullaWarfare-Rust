use crate::battle::Battle;
use serde::{Deserialize, Serialize};
/// Client and server must match in release and in fighters, which are sent by number.
pub const VERSION: &str = concat!(
    "BullaWarfare/",
    env!("CARGO_PKG_VERSION"),
    "+",
    env!("ROSTER_FINGERPRINT")
);
pub const MAX_CLIENTS: usize = 128;
pub const MAX_ROOMS: usize = 64;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub enum Phase {
    Lobby,
    Selection,
    Countdown,
    Battle,
    Finished,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Room {
    pub code: String,
    pub name: String,
    pub private: bool,
    pub players: [Option<String>; 2],
    pub selected: [Option<usize>; 2],
    pub ready: [bool; 2],
    pub phase: Phase,
    /// Moves played so far in the battle.
    pub round: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum Request {
    Hello {
        version: String,
        name: String,
    },
    List,
    Create {
        name: String,
        private: bool,
    },
    Join {
        code: String,
    },
    Leave,
    Kick,
    Start,
    Select {
        character: usize,
    },
    Ready {
        ready: bool,
    },
    Move {
        round: u64,
        index: usize,
    },
    ReturnLobby,
    /// Another round with the same fighters; it starts once both have asked.
    Rematch,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum Event {
    Welcome,
    Rooms {
        rooms: Vec<Room>,
    },
    Room {
        room: Room,
        seat: usize,
    },
    Countdown {
        seconds: u8,
    },
    Started {
        selected: [usize; 2],
    },
    Battle {
        round: u64,
        battle: Battle,
    },
    /// Out of the room. No reason means the player asked for it.
    Left {
        reason: String,
    },
    Error {
        message: String,
    },
}

pub fn valid_name(name: &str) -> bool {
    let len = name.chars().count();
    (1..=15).contains(&len) && !name.chars().any(char::is_control) && !name.trim().is_empty()
}
