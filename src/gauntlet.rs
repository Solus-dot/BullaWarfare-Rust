//! The gauntlet: one fighter against all the others in turn, health carrying over.

use crate::battle::{Battle, Character};
use crate::bot;

pub struct Gauntlet {
    /// The player's fighter.
    pub fighter: usize,
    pub wins: usize,
    /// Everyone to face, in order.
    opponents: Vec<usize>,
    health: i32,
    hype: u8,
}

impl Gauntlet {
    pub fn new(fighter: usize, roster: &[Character], mut roll: impl FnMut(u32) -> u32) -> Self {
        let mut opponents: Vec<_> = (0..roster.len()).filter(|&i| i != fighter).collect();
        for i in (1..opponents.len()).rev() {
            opponents.swap(i, roll(i as u32 + 1) as usize);
        }
        Self {
            fighter,
            wins: 0,
            opponents,
            health: roster[fighter].max_hp,
            hype: 0,
        }
    }

    /// How many there are to beat.
    pub fn fights(&self) -> usize {
        self.opponents.len()
    }

    /// How hard the opponent thinks in a fight, counted from 0: hardly at all at first,
    /// twice as hard each time, and from the eleventh as hard as it can.
    pub fn effort(fight: usize) -> u32 {
        (8 << fight.min(10)).min(bot::FULL)
    }

    /// Health to start the next fight with, having ended one on `health`: half of the
    /// whole comes back.
    pub fn recovered(health: i32, max_hp: i32) -> i32 {
        (health + max_hp / 2).min(max_hp)
    }

    /// The next fight. There is none once everyone is beaten.
    pub fn battle(&self, roster: &[Character]) -> Battle {
        let mut battle = Battle::new([self.fighter, self.opponents[self.wins]], roster);
        battle.fighters[0].hp = self.health;
        battle.fighters[0].hype = self.hype;
        // The first opponents arrive short of health, so that a run can get going.
        let share = (50 + 5 * self.wins as i32).min(100);
        battle.fighters[1].hp = battle.fighters[1].hp * share / 100;
        battle.message_states[0] = battle.fighters.clone();
        battle
    }

    /// Takes over what the player's fighter had left at the end of a won fight.
    pub fn win(&mut self, end: &Battle, roster: &[Character]) {
        let player = &end.fighters[0];
        self.health = Self::recovered(player.hp, roster[self.fighter].max_hp);
        self.hype = player.hype;
        self.wins += 1;
    }
}
