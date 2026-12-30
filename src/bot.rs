//! The computer's player: a Monte Carlo tree search. From the position in front of it, it
//! plays thousands of fights to the end, spending more of them on the choices that keep
//! winning. It needs no scoring of its own, so every rule counts as it really plays.

use crate::battle::{Battle, Character, FULL_HYPE, GUARD};

/// Fights played out per decision when it is trying its hardest.
pub const FULL: u32 = 6000;
/// How much a little-tried choice is favoured over a winning one.
const EXPLORE: f32 = 0.7;
/// Turns after which a fight that will not end is called even.
const LIMIT: i32 = 80;

/// What has come of one choice from one position.
#[derive(Clone, Copy, Default)]
struct Arm {
    visits: u32,
    wins: f32,
    /// The position it led to; none while 0, which is the first position.
    next: usize,
}

/// A line of choices, by whose turn it is. Luck is drawn afresh on every visit, so it
/// stands for all the ways those choices can turn out, a flinch included.
type Node = [[Arm; GUARD + 1]; 2];

/// What to play for the fighter whose turn it is, after playing out `effort` fights.
pub fn choose(
    battle: &Battle,
    roster: &[Character],
    effort: u32,
    mut roll: impl FnMut(u32) -> u32,
) -> usize {
    let mut nodes = vec![Node::default()];
    let mut path = Vec::new();
    for _ in 0..effort {
        let mut fight = battle.clone();
        let mut node = 0;
        let mut turns = 0;
        path.clear();
        // Follow what is known, then add one position to it.
        while fight.winner.is_none() && turns < LIMIT {
            let seat = fight.turn;
            let index = select(&nodes[node][seat], &fight, roster, &mut roll);
            path.push((node, seat, index));
            fight.act(index, roster, &mut roll);
            turns += 1;
            let next = nodes[node][seat][index].next;
            if next == 0 {
                nodes[node][seat][index].next = nodes.len();
                nodes.push(Node::default());
                break;
            }
            node = next;
        }
        while fight.winner.is_none() && turns < LIMIT {
            let index = guess(&fight, roster, &mut roll);
            fight.act(index, roster, &mut roll);
            turns += 1;
        }
        // To the first seat. A sooner win is worth a little more, so it does not dawdle.
        let edge = 0.5 * 0.99_f32.powi(turns);
        let first = 0.5
            + match fight.winner {
                Some(0) => edge,
                Some(_) => -edge,
                None => 0.,
            };
        for &(node, seat, index) in &path {
            let arm = &mut nodes[node][seat][index];
            arm.visits += 1;
            arm.wins += if seat == 0 { first } else { 1. - first };
        }
    }
    let arms = &nodes[0][battle.turn];
    (0..=GUARD).max_by_key(|&i| arms[i].visits).unwrap_or(0)
}

/// The choice to look into next: each once, then the one with the best claim.
fn select(
    arms: &[Arm; GUARD + 1],
    fight: &Battle,
    roster: &[Character],
    roll: &mut impl FnMut(u32) -> u32,
) -> usize {
    let total: u32 = arms.iter().map(|a| a.visits).sum();
    let spread = (total as f32).ln();
    let mut best = (f32::MIN, 0);
    for (index, arm) in arms.iter().enumerate() {
        if !fight.allowed(index, roster) {
            continue;
        }
        let claim = if arm.visits == 0 {
            1e6 + roll(1000) as f32
        } else {
            let visits = arm.visits as f32;
            arm.wins / visits + EXPLORE * (spread / visits).sqrt()
        };
        if claim > best.0 {
            best = (claim, index);
        }
    }
    best.1
}

/// A quick, plausible move for playing a fight out: mostly the signature when it is
/// ready, otherwise the hardest hitter half the time.
fn guess(fight: &Battle, roster: &[Character], roll: &mut impl FnMut(u32) -> u32) -> usize {
    let fighter = &fight.fighters[fight.turn];
    if fighter.hype >= FULL_HYPE && roll(4) > 0 {
        return 3;
    }
    if roll(2) == 0 {
        let moves = &roster[fighter.character].moves;
        let power = |i: usize| moves[i].damage + moves[i].true_damage;
        return (0..GUARD)
            .filter(|&i| fight.allowed(i, roster))
            .max_by_key(|&i| power(i))
            .unwrap_or(0);
    }
    let index = roll(GUARD as u32) as usize;
    if fight.allowed(index, roster) {
        index
    } else {
        (index + 1) % GUARD
    }
}
