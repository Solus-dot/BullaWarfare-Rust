use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    pub name: String,
    pub max_hp: i32,
    pub attack: i32,
    pub defense: i32,
    pub base_accuracy: u8,
    pub sprite: String,
    pub cooldown_message: String,
    pub moves: [Move; 4],
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Move {
    pub name: String,
    pub description: String,
    pub message: String,
    pub miss_message: Option<String>,
    pub accuracy: u8,
    pub damaging: bool,
    pub damage: i32,
    pub true_damage: i32,
    pub healing: bool,
    pub heal: u8,
    pub opp_heal: u8,
    pub stat_change: bool,
    pub self_attack: i8,
    pub self_defense: i8,
    pub opp_attack: i8,
    pub opp_defense: i8,
    pub flinch: u8,
    pub recoil: f32,
    pub recharge: bool,
    pub outcomes: Vec<Outcome>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub weight: u32,
    pub message: String,
    pub damage: i32,
    pub heal: u8,
    pub opp_heal: u8,
    pub opp_attack: i8,
    pub opp_defense: i8,
    pub flinch: u8,
}

fn valid_effect(damage: i32, heal: u8, opp_heal: u8, stages: &[i8], flinch: u8) -> bool {
    (0..=10_000).contains(&damage)
        && heal <= 100
        && opp_heal <= 100
        && flinch <= 100
        && stages.iter().all(|s| (-6..=6).contains(s))
}

pub fn load_characters(json: &str) -> Result<Vec<Character>, String> {
    let characters: Vec<Character> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if characters.is_empty() || characters.len() > 64 {
        return Err("Invalid roster size".into());
    }
    for c in &characters {
        if c.name.is_empty()
            || !(1..=10_000).contains(&c.max_hp)
            || !(1..=10_000).contains(&c.attack)
            || !(3..=10_000).contains(&c.defense)
            || c.base_accuracy > 100
        {
            return Err(format!("Invalid stats for {}", c.name));
        }
        for m in &c.moves {
            if m.name.is_empty()
                || m.accuracy > 100
                || !m.recoil.is_finite()
                || !(0.0..1.0).contains(&m.recoil)
                || !(0..=10_000).contains(&m.true_damage)
                || !valid_effect(
                    m.damage,
                    m.heal,
                    m.opp_heal,
                    &[m.self_attack, m.self_defense, m.opp_attack, m.opp_defense],
                    m.flinch,
                )
                || (m.recharge && c.cooldown_message.is_empty())
                || m.outcomes.len() > 8
                || m.outcomes.iter().any(|o| {
                    o.weight == 0
                        || o.weight > 100
                        || !valid_effect(
                            o.damage,
                            o.heal,
                            o.opp_heal,
                            &[o.opp_attack, o.opp_defense],
                            o.flinch,
                        )
                })
            {
                return Err(format!("Invalid move: {} / {}", c.name, m.name));
            }
        }
    }
    Ok(characters)
}

impl Move {
    fn hit_flashes(&self, actor: usize) -> [i8; 2] {
        let mut flashes = [0; 2];
        if self.damaging {
            flashes[1 - actor] = -1;
        }
        if self.healing {
            if self.heal > 0 {
                flashes[actor] = 1;
            }
            if self.opp_heal > 0 {
                flashes[1 - actor] = 1;
            }
        }
        flashes
    }

    fn resolved(&self, roll: &mut impl FnMut(u32) -> u32) -> Self {
        let mut m = self.clone();
        let total: u32 = m.outcomes.iter().map(|o| o.weight).sum();
        if total > 0 {
            let mut value = roll(total);
            for o in &m.outcomes {
                if value < o.weight {
                    m.message.clone_from(&o.message);
                    m.damage = o.damage;
                    m.heal = o.heal;
                    m.opp_heal = o.opp_heal;
                    m.opp_attack = o.opp_attack;
                    m.opp_defense = o.opp_defense;
                    m.flinch = o.flinch;
                    break;
                }
                value -= o.weight;
            }
        }
        m
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fighter {
    pub character: usize,
    pub hp: i32,
    pub attack_stage: i8,
    pub defense_stage: i8,
    pub recharge: bool,
    pub flinching: bool,
}

impl Fighter {
    fn new(character: usize, roster: &[Character]) -> Self {
        Self {
            character,
            hp: roster[character].max_hp,
            attack_stage: 0,
            defense_stage: 0,
            recharge: false,
            flinching: false,
        }
    }

    fn stat(base: i32, stage: i8) -> i32 {
        let multipliers = [
            0.4_f32, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6,
        ];
        (base as f32 * multipliers[(stage + 6) as usize]).floor() as i32
    }

    pub fn attack(&self, roster: &[Character]) -> i32 {
        Self::stat(roster[self.character].attack, self.attack_stage)
    }

    pub fn defense(&self, roster: &[Character]) -> i32 {
        Self::stat(roster[self.character].defense, self.defense_stage)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Battle {
    pub fighters: [Fighter; 2],
    pub turn: usize,
    pub winner: Option<usize>,
    pub messages: Vec<String>,
    pub message_states: Vec<[Fighter; 2]>,
    pub message_flashes: Vec<[i8; 2]>,
}

impl Battle {
    pub fn new(selected: [usize; 2], roster: &[Character]) -> Self {
        Self {
            fighters: selected.map(|c| Fighter::new(c, roster)),
            turn: 0,
            winner: None,
            message_states: vec![selected.map(|c| Fighter::new(c, roster))],
            message_flashes: vec![[0; 2]],
            messages: vec![format!(
                "An intense battle between {} and {} commences...",
                roster[selected[0]].name, roster[selected[1]].name
            )],
        }
    }

    pub fn valid_snapshot(&self, roster: &[Character], selected: [Option<usize>; 2]) -> bool {
        self.turn < 2
            && self.winner.is_none_or(|p| p < 2)
            && !self.messages.is_empty()
            && self.messages.len() <= 16
            && self.messages.iter().all(|m| m.len() <= 4096)
            && self.message_flashes.len() == self.messages.len()
            && self
                .message_flashes
                .iter()
                .flatten()
                .all(|f| (-1..=1).contains(f))
            && self.message_states.len() == self.messages.len()
            && std::iter::once(&self.fighters)
                .chain(&self.message_states)
                .all(|fighters| {
                    fighters.iter().enumerate().all(|(p, f)| {
                        selected[p] == Some(f.character)
                            && roster.get(f.character).is_some_and(|c| {
                                (0..=c.max_hp).contains(&f.hp)
                                    && (-6..=6).contains(&f.attack_stage)
                                    && (-6..=6).contains(&f.defense_stage)
                            })
                    })
                })
            && self.winner
                == if self.fighters.iter().any(|f| f.hp == 0) {
                    Some(if self.fighters[0].hp > 0 { 0 } else { 1 })
                } else {
                    None
                }
    }

    fn apply_stats(&mut self, actor: usize, m: &Move) {
        if m.stat_change {
            let f = &mut self.fighters[actor];
            f.attack_stage = (f.attack_stage + m.self_attack).clamp(-6, 6);
            f.defense_stage = (f.defense_stage + m.self_defense).clamp(-6, 6);
            let f = &mut self.fighters[1 - actor];
            f.attack_stage = (f.attack_stage + m.opp_attack).clamp(-6, 6);
            f.defense_stage = (f.defense_stage + m.opp_defense).clamp(-6, 6);
        }
    }

    fn apply_healing(&mut self, actor: usize, m: &Move, roster: &[Character]) {
        if m.healing {
            for (seat, percent) in [(actor, m.heal), (1 - actor, m.opp_heal)] {
                let f = &mut self.fighters[seat];
                let max_hp = roster[f.character].max_hp;
                f.hp = (f.hp + i32::from(percent) * max_hp / 100).min(max_hp);
            }
        }
    }

    // MPBattleSystem resolves both submitted moves, host first, using base stats.
    pub fn online_round(
        &mut self,
        moves: [usize; 2],
        roster: &[Character],
        mut roll: impl FnMut(u32) -> u32,
    ) {
        if self.winner.is_some() || moves.iter().any(|i| *i >= 4) {
            return;
        }
        self.messages.clear();
        self.message_states.clear();
        self.message_flashes.clear();
        for actor in 0..2 {
            let target = 1 - actor;
            let c = &roster[self.fighters[actor].character];
            let opponent = &roster[self.fighters[target].character];
            let m = c.moves[moves[actor]].resolved(&mut roll);
            let mut message = m.message.replace("(opp_name)", &opponent.name);
            let mut flashes = [0; 2];
            if roll(100) < u32::from(c.base_accuracy) * u32::from(m.accuracy) / 100 {
                flashes = m.hit_flashes(actor);
                if m.damaging {
                    let damage = m.damage * c.attack / opponent.defense + m.true_damage;
                    self.fighters[target].hp = (self.fighters[target].hp - damage).max(0);
                    // The original online critical hit changes the message after applying HP damage.
                    let shown = if roll(99) == 0 {
                        message.push_str(" It was a crit hit! It dealt double damage!");
                        damage * 2
                    } else {
                        damage
                    };
                    message = message.replace("(value)", &shown.to_string());
                }
                self.apply_stats(actor, &m);
                self.apply_healing(actor, &m, roster);
            } else {
                message = m
                    .miss_message
                    .as_deref()
                    .unwrap_or("The move missed!")
                    .replace("(opp_name)", &opponent.name);
            }
            self.messages.push(message);
            self.message_states.push(self.fighters.clone());
            self.message_flashes.push(flashes);
        }
        self.winner = if self.fighters.iter().any(|f| f.hp == 0) {
            Some(if self.fighters[0].hp > 0 { 0 } else { 1 })
        } else {
            None
        };
    }

    // The caller supplies random rolls. Presentation cannot change combat results.
    pub fn act(&mut self, index: usize, roster: &[Character], mut roll: impl FnMut(u32) -> u32) {
        if self.winner.is_some() || index >= 4 {
            return;
        }
        let actor = self.turn;
        let target = 1 - actor;
        let c = &roster[self.fighters[actor].character];
        let opponent = &roster[self.fighters[target].character];
        let m = c.moves[index].resolved(&mut roll);
        self.messages.clear();
        self.message_states.clear();
        self.message_flashes.clear();
        let mut flashes = [0; 2];
        // Unity rejects this action before recoil, healing, or any other effects.
        if m.recoil > 0.0 && m.recoil * c.max_hp as f32 >= self.fighters[actor].hp as f32 {
            self.messages.push(format!(
                "{} is not healthy enough to use this move!",
                c.name
            ));
        } else {
            let mut message = m.message.replace("(opp_name)", &opponent.name);
            if roll(100) < u32::from(c.base_accuracy) * u32::from(m.accuracy) / 100 {
                flashes = m.hit_flashes(actor);
                if m.damaging {
                    let mut damage = m.damage * self.fighters[actor].attack(roster)
                        / self.fighters[target].defense(roster)
                        + m.true_damage;
                    // Keep the Unity message value before its critical-hit multiplier.
                    message = message.replace("(value)", &damage.to_string());
                    if roll(99) == 0 {
                        damage *= 2;
                        message.push_str(" It was a crit hit! It dealt double damage!");
                    }
                    self.fighters[target].hp = (self.fighters[target].hp - damage).max(0);
                }
                self.apply_healing(actor, &m, roster);
                self.apply_stats(actor, &m);
                if m.flinch > 0 && roll(100) < u32::from(m.flinch) {
                    self.fighters[target].flinching = true;
                }
            } else {
                message = m
                    .miss_message
                    .as_deref()
                    .unwrap_or("The move missed!")
                    .replace("(opp_name)", &opponent.name);
            }
            self.messages.push(message);
            // Unity applies recoil and recharge even after a miss.
            self.fighters[actor].hp =
                (self.fighters[actor].hp - (c.max_hp as f32 * m.recoil).ceil() as i32).max(0);
            self.fighters[actor].recharge = m.recharge;
            if m.recoil > 0. {
                flashes[actor] = -1;
            }
        }
        self.message_states.push(self.fighters.clone());
        self.message_flashes.push(flashes);
        if self.fighters[target].hp == 0 {
            self.winner = Some(actor);
            return;
        }
        self.turn = target;
        // EndTurn clears flinch and recharge together in the Unity source.
        while self.fighters[self.turn].flinching || self.fighters[self.turn].recharge {
            self.message_states.push(self.fighters.clone());
            self.message_flashes.push([0; 2]);
            let f = &mut self.fighters[self.turn];
            let c = &roster[f.character];
            self.messages.push(if f.flinching {
                format!("{} flinched and couldn't move!", c.name)
            } else {
                c.cooldown_message.clone()
            });
            f.flinching = false;
            f.recharge = false;
            self.turn = 1 - self.turn;
        }
    }
}
