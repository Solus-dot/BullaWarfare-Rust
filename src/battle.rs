use serde::{Deserialize, Serialize};

/// The fifth choice, after the four moves.
pub const GUARD: usize = 4;
/// A full bar turns the fourth move into the signature.
pub const FULL_HYPE: u8 = 100;
/// What poison takes after each of its victim's turns.
const POISON_DAMAGE: i32 = 30;
/// Percent by which blindness spoils an attack's aim.
const BLIND_MISS: u32 = 40;

/// The rules a signature needs beyond a move's numbers.
#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Special {
    /// The foe's next two moves are picked at random.
    Confuse,
    /// Takes every stage the foe has raised.
    Vest,
    /// Plays the foe's signature.
    Copy,
    /// The next attack is doubled.
    Bhains,
    /// Lands a turn after it is chosen.
    Charge,
    /// As `Charge`, and out of reach until then.
    Summit,
    /// Three shots, each rolled for accuracy.
    Volley,
    /// The next two moves cannot miss and always crit.
    TenPointer,
    /// A loaded coin toss for half of someone's health.
    AllIn,
    /// Stronger the less health is left.
    Comeback,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    pub name: String,
    pub max_hp: i32,
    pub attack: i32,
    pub defense: i32,
    pub base_accuracy: u8,
    /// The texture's name, from the character's folder rather than its file.
    #[serde(skip)]
    pub sprite: String,
    pub cooldown_message: String,
    pub moves: [Move; 4],
    pub signature: Move,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Move {
    pub name: String,
    pub description: String,
    pub message: String,
    pub miss_message: Option<String>,
    pub accuracy: u8,
    pub damage: i32,
    pub true_damage: i32,
    pub heal: u8,
    pub opp_heal: u8,
    pub self_attack: i8,
    pub self_defense: i8,
    pub opp_attack: i8,
    pub opp_defense: i8,
    pub flinch: u8,
    /// Turns of poison it leaves the foe with.
    pub poison: u8,
    /// How many of the foe's next attacks are likely to miss.
    pub blind: u8,
    /// Percent of the damage dealt that heals the user.
    pub drain: u8,
    /// Rids the user of poison, blindness, confusion and lowered stats.
    pub cleanse: bool,
    /// Takes away the foe's raised stats and whatever is boosting their next moves.
    pub strip: bool,
    /// Points added to the user's hype bar, and taken from the foe's.
    pub hype: u8,
    pub opp_hype: u8,
    /// The next hit the user takes sends half of it back.
    pub counter: bool,
    pub recoil: f32,
    pub recharge: bool,
    pub outcomes: Vec<Outcome>,
    pub special: Option<Special>,
    /// Set for a fighter's signature, whatever rules it has.
    #[serde(skip)]
    pub signature: bool,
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

/// Reads and checks every fighter in the roster, in its order.
pub fn load_characters() -> Result<Vec<Character>, String> {
    let characters = crate::roster::CHARACTERS
        .iter()
        .map(|&(folder, sprite, json)| {
            let mut c: Character =
                serde_json::from_str(json).map_err(|e| format!("{folder}/character.json: {e}"))?;
            c.sprite = sprite.to_owned();
            c.signature.signature = true;
            Ok(c)
        })
        .collect::<Result<Vec<_>, String>>()?;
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
        for m in c.moves.iter().chain([&c.signature]) {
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
                || m.poison > 3
                || m.blind > 2
                || m.drain > 100
                || m.hype > FULL_HYPE
                || m.opp_hype > FULL_HYPE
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
    /// Whether it hurts, by its own numbers or by any of its random outcomes.
    pub fn damaging(&self) -> bool {
        self.damage > 0 || self.true_damage > 0 || self.outcomes.iter().any(|o| o.damage > 0)
    }

    /// Whether it does anything to the other side.
    fn targets_foe(&self) -> bool {
        self.damaging()
            || self.opp_attack < 0
            || self.opp_defense < 0
            || self.flinch > 0
            || self.poison > 0
            || self.blind > 0
            || self.strip
            || self.opp_hype > 0
            || matches!(
                self.special,
                Some(Special::Confuse | Special::Vest | Special::AllIn)
            )
    }

    fn recoil_damage(&self, max_hp: i32) -> i32 {
        (max_hp as f32 * self.recoil).ceil() as i32
    }

    fn hit_flashes(&self, actor: usize) -> [i8; 2] {
        let mut flashes = [0; 2];
        if self.damaging() {
            flashes[1 - actor] = -1;
        }
        if self.heal > 0 {
            flashes[actor] = 1;
        }
        if self.opp_heal > 0 {
            flashes[1 - actor] = 1;
        }
        flashes
    }

    fn resolved(&self, roll: &mut impl FnMut(u32) -> u32) -> Self {
        let mut m = self.clone();
        let total: u32 = m.outcomes.iter().map(|o| o.weight).sum();
        if total > 0 {
            let mut value = roll(total);
            for o in &self.outcomes {
                if value < o.weight {
                    // Decided: only the chosen outcome's numbers count from here.
                    m.outcomes.clear();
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
    /// Fills the bar that unlocks the signature.
    pub hype: u8,
    /// A guard is up: the next hit is halved.
    pub guarding: bool,
    /// Guarded on the last turn, so not this one.
    pub guarded: bool,
    /// Moves still to be picked at random.
    pub confused: u8,
    /// Turns of poison still to come.
    pub poison: u8,
    /// Attacks still to be made blind.
    pub blind: u8,
    /// The next hit taken sends half of it back.
    pub counter: bool,
    /// Moves that cannot miss and always crit.
    pub sure: u8,
    /// The next attack is doubled.
    pub doubled: bool,
    /// The signature is on its way.
    pub charging: bool,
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
            hype: 0,
            guarding: false,
            guarded: false,
            confused: 0,
            poison: 0,
            blind: 0,
            counter: false,
            sure: 0,
            doubled: false,
            charging: false,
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
        let mut fighters = selected.map(|c| Fighter::new(c, roster));
        // Going second is made up for with a head start on the bar.
        fighters[1].hype = 25;
        Self {
            fighters: fighters.clone(),
            turn: 0,
            winner: None,
            message_states: vec![fighters],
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
                                    && f.hype <= FULL_HYPE
                                    && f.confused <= 2
                                    && f.poison <= 3
                                    && f.blind <= 2
                                    && f.sure <= 2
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
        let f = &mut self.fighters[actor];
        f.attack_stage = (f.attack_stage + m.self_attack).clamp(-6, 6);
        f.defense_stage = (f.defense_stage + m.self_defense).clamp(-6, 6);
        let f = &mut self.fighters[1 - actor];
        f.attack_stage = (f.attack_stage + m.opp_attack).clamp(-6, 6);
        f.defense_stage = (f.defense_stage + m.opp_defense).clamp(-6, 6);
    }

    fn apply_healing(&mut self, actor: usize, m: &Move, roster: &[Character]) {
        for (seat, percent) in [(actor, m.heal), (1 - actor, m.opp_heal)] {
            let f = &mut self.fighters[seat];
            let max_hp = roster[f.character].max_hp;
            f.hp = (f.hp + i32::from(percent) * max_hp / 100).min(max_hp);
        }
    }

    /// The move a seat's full bar unleashes: its own signature, or the foe's if it copies.
    pub fn signature<'a>(&self, seat: usize, roster: &'a [Character]) -> &'a Move {
        let own = &roster[self.fighters[seat].character].signature;
        let other = &roster[self.fighters[1 - seat].character].signature;
        if own.special == Some(Special::Copy) && other.special != Some(Special::Copy) {
            other
        } else {
            own
        }
    }

    /// Whether the fighter whose turn it is may choose this.
    pub fn allowed(&self, index: usize, roster: &[Character]) -> bool {
        let f = &self.fighters[self.turn];
        if self.winner.is_some() || index > GUARD {
            return false;
        }
        if index == GUARD {
            return !f.guarded;
        }
        // A confused fighter's press only sets off a random move.
        if f.confused > 0 || (index == 3 && f.hype >= FULL_HYPE) {
            return true;
        }
        // Recoil may not knock its own user out.
        let c = &roster[f.character];
        c.moves[index].recoil_damage(c.max_hp) < f.hp
    }

    /// Plays the choice of whoever's turn it is, offline and online alike. The caller
    /// supplies random rolls; presentation cannot change combat results.
    pub fn act(
        &mut self,
        mut index: usize,
        roster: &[Character],
        mut roll: impl FnMut(u32) -> u32,
    ) {
        if !self.allowed(index, roster) {
            return;
        }
        let actor = self.turn;
        self.messages.clear();
        self.message_states.clear();
        self.message_flashes.clear();
        let c = &roster[self.fighters[actor].character];
        if self.fighters[actor].confused > 0 {
            self.fighters[actor].confused -= 1;
            index = roll(4) as usize;
            let picked = if index == 3 && self.fighters[actor].hype >= FULL_HYPE {
                &self.signature(actor, roster).name
            } else {
                &c.moves[index].name
            };
            // Its own line, so the random move's story reads by itself.
            self.tell(
                format!(
                    "{} is lost in the brainrot! A move is picked at random: {picked}.",
                    c.name
                ),
                [0; 2],
            );
        }
        let f = &mut self.fighters[actor];
        f.guarding = index == GUARD;
        f.guarded = f.guarding;
        if f.guarding {
            f.hype = (f.hype + 10).min(FULL_HYPE);
            self.tell(format!("{} puts up a guard.", c.name), [0; 2]);
        } else if index == 3 && f.hype >= FULL_HYPE {
            f.hype = 0;
            let m = self.signature(actor, roster);
            self.perform(m, true, roster, &mut roll);
        } else {
            self.perform(&c.moves[index], false, roster, &mut roll);
        }
        self.end_turn(roster, &mut roll);
    }

    /// Adds a line of narration, with how things stand once it has been told.
    fn tell(&mut self, message: String, flashes: [i8; 2]) {
        self.messages.push(message);
        self.message_states.push(self.fighters.clone());
        self.message_flashes.push(flashes);
    }

    /// Carries out a move for the fighter whose turn it is.
    fn perform(
        &mut self,
        chosen: &Move,
        signature: bool,
        roster: &[Character],
        roll: &mut impl FnMut(u32) -> u32,
    ) {
        let actor = self.turn;
        let target = 1 - actor;
        let c = &roster[self.fighters[actor].character];
        let foe = &roster[self.fighters[target].character];
        let mut message = String::new();
        if signature {
            // A copied signature is announced under both names.
            if c.signature.name != chosen.name {
                message += &format!("{}! ", c.signature.name.to_uppercase());
            }
            message += &format!("{}! ", chosen.name.to_uppercase());
        }
        if matches!(chosen.special, Some(Special::Charge | Special::Summit)) {
            let f = &mut self.fighters[actor];
            f.charging = !f.charging;
            if f.charging {
                message += &c.name;
                message += if chosen.special == Some(Special::Summit) {
                    " climbs out of reach, ready to drop!"
                } else {
                    " starts charging. It lands next turn!"
                };
                self.tell(message, [0; 2]);
                return;
            }
        }
        let m = chosen.resolved(roll);
        let recoil = m.recoil_damage(c.max_hp);
        // Confusion can still pick a move whose recoil would knock its user out.
        if recoil > 0 && recoil >= self.fighters[actor].hp {
            message += &format!("{} is not healthy enough to use this move!", c.name);
            self.tell(message, [0; 2]);
            return;
        }
        let out_of_reach = self.fighters[target].charging
            && self.signature(target, roster).special == Some(Special::Summit)
            && m.targets_foe();
        let sure = self.fighters[actor].sure > 0;
        if sure {
            self.fighters[actor].sure -= 1;
        }
        let shots = if m.special == Some(Special::Volley) {
            3
        } else {
            1
        };
        let mut chance = u32::from(c.base_accuracy) * u32::from(m.accuracy) / 100;
        // Blindness is spent on attacks only; a sure hit lands all the same.
        let blinded = self.fighters[actor].blind > 0 && m.damaging();
        if blinded {
            self.fighters[actor].blind -= 1;
            chance = chance * (100 - BLIND_MISS) / 100;
        }
        let hits = if out_of_reach {
            0
        } else if sure {
            shots
        } else {
            (0..shots).filter(|_| roll(100) < chance).count() as i32
        };
        let fill = |text: &str| {
            text.replace("(name)", &c.name)
                .replace("(opp_name)", &foe.name)
        };
        let mut flashes = [0; 2];
        let mut dealt = 0;
        // What happened, in the same words for every move, after the move's own line.
        let mut results = Vec::new();
        if hits > 0 {
            message += &fill(&m.message);
            flashes = m.hit_flashes(actor);
            let guard = self.fighters[target].guarding;
            if m.damaging() {
                let attacker = &self.fighters[actor];
                let mut power = m.damage;
                if m.special == Some(Special::Comeback) {
                    power += 170 * (c.max_hp - attacker.hp) / c.max_hp;
                }
                let mut damage =
                    power * attacker.attack(roster) / self.fighters[target].defense(roster);
                if attacker.doubled {
                    damage *= 2;
                    self.fighters[actor].doubled = false;
                }
                // A guard halves what the stats decide; true damage goes through.
                if guard {
                    damage /= 2;
                    self.fighters[target].guarding = false;
                }
                damage = (damage + m.true_damage) * hits;
                let crit = sure || roll(99) == 0;
                if crit {
                    damage *= 2;
                }
                dealt = damage.min(self.fighters[target].hp);
                self.fighters[target].hp -= dealt;
                if crit {
                    results.push("CRITICAL HIT!!".to_owned());
                } else if dealt * 10 >= foe.max_hp * 3 {
                    results.push("MASSIVE HIT!".to_owned());
                }
                results.push(format!("{} takes {dealt} damage!", foe.name));
                if guard {
                    results.push("Guard soaks up half!".to_owned());
                }
            }
            // Only a fighter still standing hits back.
            let counter = &mut self.fighters[target];
            if counter.counter && dealt > 0 && counter.hp > 0 {
                counter.counter = false;
                let f = &mut self.fighters[actor];
                let back = (dealt / 2).min(f.hp);
                f.hp -= back;
                flashes[actor] = -1;
                results.push(format!("{} takes {back} back!", c.name));
            }
            if m.drain > 0 {
                let f = &mut self.fighters[actor];
                let healed = (dealt * i32::from(m.drain) / 100).min(c.max_hp - f.hp);
                if healed > 0 {
                    f.hp += healed;
                    flashes[actor] = 1;
                    results.push(format!("{} drains {healed} HP!", c.name));
                }
            }
            if shots > 1 {
                results.push(format!("{hits} of {shots} shots CONNECT!"));
            }
            // Before the stage changes are noted, so these are told once, in their own words.
            if m.cleanse {
                let f = &mut self.fighters[actor];
                if f.poison > 0
                    || f.blind > 0
                    || f.confused > 0
                    || f.attack_stage < 0
                    || f.defense_stage < 0
                {
                    (f.poison, f.blind, f.confused) = (0, 0, 0);
                    f.attack_stage = f.attack_stage.max(0);
                    f.defense_stage = f.defense_stage.max(0);
                    results.push(format!("{} is CLEANSED!", c.name));
                }
            }
            if m.strip {
                let f = &mut self.fighters[target];
                let boosted = f.doubled || f.counter || f.sure > 0;
                if boosted || f.attack_stage > 0 || f.defense_stage > 0 {
                    (f.doubled, f.counter, f.sure) = (false, false, 0);
                    f.attack_stage = f.attack_stage.min(0);
                    f.defense_stage = f.defense_stage.min(0);
                    results.push(format!("{}'s boosts are STRIPPED!", foe.name));
                }
            }
            let before = self.fighters.clone();
            self.apply_healing(actor, &m, roster);
            self.apply_stats(actor, &m);
            for (seat, percent, name) in [(actor, m.heal, &c.name), (target, m.opp_heal, &foe.name)]
            {
                if percent > 0 {
                    let healed = self.fighters[seat].hp - before[seat].hp;
                    results.push(if healed > 0 {
                        format!("{name} heals {healed} HP!")
                    } else {
                        format!("{name} is already at full HP.")
                    });
                }
            }
            if m.flinch > 0 && !guard && roll(100) < u32::from(m.flinch) {
                self.fighters[target].flinching = true;
                results.push(format!("{} FLINCHES!", foe.name));
            } else if m.flinch == 100 && !m.damaging() {
                results.push("Guard stops the flinch!".to_owned());
            }
            // A second dose tops it up; it never stacks.
            if m.poison > 0 {
                let f = &mut self.fighters[target];
                f.poison = f.poison.max(m.poison);
                results.push(format!("{} is POISONED!", foe.name));
            }
            if m.blind > 0 {
                let f = &mut self.fighters[target];
                f.blind = f.blind.max(m.blind);
                results.push(format!("{} is BLINDED!", foe.name));
            }
            let f = &mut self.fighters[actor];
            if m.hype > 0 && f.hype < FULL_HYPE {
                f.hype = f.hype.saturating_add(m.hype).min(FULL_HYPE);
                results.push(format!("{} gets HYPED!", c.name));
            }
            if m.counter {
                f.counter = true;
                results.push(format!("{} is ready to HIT BACK!", c.name));
            }
            let f = &mut self.fighters[target];
            if m.opp_hype > 0 && f.hype > 0 {
                f.hype = f.hype.saturating_sub(m.opp_hype);
                results.push(format!("{} loses HYPE!", foe.name));
            }
            match m.special {
                Some(Special::Confuse) => {
                    self.fighters[target].confused = 2;
                    results.push(format!("{}'s next 2 moves are random!", foe.name));
                }
                Some(Special::Bhains) => {
                    self.fighters[actor].doubled = true;
                    results.push(format!("{}'s next attack hits DOUBLE!", c.name));
                }
                Some(Special::TenPointer) => {
                    self.fighters[actor].sure = 2;
                    results.push(format!("{}'s next 2 moves are sure crits!", c.name));
                }
                Some(Special::Vest) => {
                    let attack = self.fighters[target].attack_stage.max(0);
                    let defense = self.fighters[target].defense_stage.max(0);
                    self.fighters[target].attack_stage -= attack;
                    self.fighters[target].defense_stage -= defense;
                    let f = &mut self.fighters[actor];
                    f.attack_stage = (f.attack_stage + attack).min(6);
                    f.defense_stage = (f.defense_stage + defense).min(6);
                }
                Some(Special::AllIn) => {
                    let (loser, name) = if roll(4) == 0 {
                        (actor, &c.name)
                    } else {
                        (target, &foe.name)
                    };
                    let lost = self.fighters[loser].hp / 2;
                    self.fighters[loser].hp -= lost;
                    flashes[loser] = -1;
                    results.push(format!("{name} LOSES the toss and {lost} HP!"));
                }
                _ => {}
            }
            for (seat, name) in [(actor, &c.name), (target, &foe.name)] {
                let (old, new) = (&before[seat], &self.fighters[seat]);
                let attack = new.attack_stage - old.attack_stage;
                let defense = new.defense_stage - old.defense_stage;
                if attack != 0 && attack == defense {
                    let (moved, by) = (if attack > 0 { "soar" } else { "drop" }, attack.abs());
                    results.push(format!("{name}'s ATK and DEF {moved} by {by}!"));
                    continue;
                }
                for (stat, stage) in [("ATK", attack), ("DEF", defense)] {
                    if stage != 0 {
                        let (moved, by) = (if stage > 0 { "soars" } else { "drops" }, stage.abs());
                        results.push(format!("{name}'s {stat} {moved} by {by}!"));
                    }
                }
            }
        } else if out_of_reach {
            message += &format!("{} is out of reach!", foe.name);
        } else if let Some(miss) = &m.miss_message {
            message += &fill(miss);
        } else if blinded {
            message += &format!("{} is blinded and misses!", c.name);
        } else {
            message += "The move missed!";
        }
        // Recoil and recharge apply even after a miss.
        self.fighters[actor].hp = (self.fighters[actor].hp - recoil).max(0);
        self.fighters[actor].recharge = m.recharge;
        if recoil > 0 {
            flashes[actor] = -1;
            results.push(format!("{} takes {recoil} recoil!", c.name));
        }
        for result in results {
            message.push(' ');
            message += &result;
        }
        // Hype comes from acting and, more, from the health that changes hands.
        let share = (dealt * 100 / foe.max_hp) as u8;
        let gain = |f: &mut Fighter, hype: u8| f.hype = f.hype.saturating_add(hype).min(FULL_HYPE);
        if !signature {
            gain(&mut self.fighters[actor], 10 + share / 2);
        }
        gain(&mut self.fighters[target], share);
        self.tell(message, flashes);
    }

    /// Records a knock-out, if there is one.
    fn settle(&mut self) -> bool {
        if let Some(down) = self.fighters.iter().position(|f| f.hp == 0) {
            self.winner = Some(1 - down);
        }
        self.winner.is_some()
    }

    /// Passes the turn, playing out whatever needs no choice.
    fn end_turn(&mut self, roster: &[Character], roll: &mut impl FnMut(u32) -> u32) {
        while !self.settle() {
            let done = self.turn;
            let f = &mut self.fighters[done];
            if f.poison > 0 {
                f.poison -= 1;
                f.hp = (f.hp - POISON_DAMAGE).max(0);
                let mut flashes = [0; 2];
                flashes[done] = -1;
                let name = &roster[f.character].name;
                self.tell(
                    format!("{name} takes {POISON_DAMAGE} poison damage!"),
                    flashes,
                );
                if self.settle() {
                    return;
                }
            }
            self.turn = 1 - done;
            let f = &mut self.fighters[self.turn];
            let c = &roster[f.character];
            // A guard lasts until its owner's turn comes round.
            f.guarding = false;
            if f.flinching || f.recharge {
                // EndTurn clears flinch and recharge together in the Unity source.
                let message = if f.flinching {
                    format!("{} flinched and misses this turn!", c.name)
                } else {
                    c.cooldown_message.clone()
                };
                f.flinching = false;
                f.recharge = false;
                f.guarded = false;
                self.tell(message, [0; 2]);
            } else if f.charging {
                f.guarded = false;
                let m = self.signature(self.turn, roster);
                self.perform(m, true, roster, roll);
            } else {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gauntlet::Gauntlet;

    /// A typo in a fighter's file still compiles; this keeps it off the website.
    #[test]
    fn every_fighter_loads() {
        if let Err(error) = load_characters() {
            panic!("{error}");
        }
    }

    /// Every attack of full accuracy lands, nothing crits and no lesser chance comes up.
    fn steady(max: u32) -> u32 {
        max - 1
    }

    /// A plain attack that always lands; a test changes only what it is about.
    fn attack() -> Move {
        Move {
            name: "Jab".into(),
            accuracy: 100,
            damage: 100,
            ..Move::default()
        }
    }

    fn fighter(name: &str) -> Character {
        Character {
            name: name.into(),
            max_hp: 500,
            attack: 300,
            defense: 300,
            base_accuracy: 100,
            sprite: String::new(),
            cooldown_message: String::new(),
            moves: std::array::from_fn(|_| attack()),
            signature: attack(),
        }
    }

    /// Two identical made-up fighters, so balancing the roster cannot break a rule's test.
    fn duel() -> (Battle, Vec<Character>) {
        let roster: Vec<_> = ["Ann", "Bob"].map(fighter).into();
        (Battle::new([0, 1], &roster), roster)
    }

    #[test]
    fn the_computer_takes_a_winning_move() {
        let (mut b, mut roster) = duel();
        for i in [0, 2, 3] {
            roster[0].moves[i].damage = 0;
        }
        b.fighters[1].hp = 1;
        assert_eq!(crate::bot::choose(&b, &roster, crate::bot::FULL, steady), 1);
    }

    #[test]
    fn the_computer_guards_to_survive_a_hit_that_would_finish_it() {
        let (mut b, mut roster) = duel();
        // Only the charged signature can hurt, and it is on its way.
        for m in &mut roster[1].moves {
            m.damage = 0;
        }
        roster[1].signature.special = Some(Special::Charge);
        b.fighters[1].charging = true;
        b.fighters[1].hype = 0;
        b.fighters[0].hp = 60;
        b.fighters[1].hp = 200;
        assert_eq!(
            crate::bot::choose(&b, &roster, crate::bot::FULL, steady),
            GUARD
        );
    }

    #[test]
    fn the_gauntlet_carries_health_and_hype_to_the_next_fight() {
        let roster: Vec<_> = ["Ann", "Bob", "Cat"].map(fighter).into();
        let mut run = Gauntlet::new(0, &roster, |_| 0);
        let mut first = run.battle(&roster);
        assert_eq!(first.fighters[1].hp, 250, "an early opponent is weakened");
        (first.fighters[0].hp, first.fighters[0].hype) = (100, 40);
        run.win(&first, &roster);
        let second = run.battle(&roster);
        assert_eq!((second.fighters[0].hp, second.fighters[0].hype), (350, 40));
        assert_eq!(second.message_states[0][0].hp, 350);
        assert_ne!(second.fighters[1].character, first.fighters[1].character);
    }

    #[test]
    fn a_guard_halves_one_hit_and_cannot_be_repeated() {
        let (mut b, roster) = duel();
        b.act(GUARD, &roster, steady);
        b.act(0, &roster, steady);
        assert_eq!(b.fighters[0].hp, 450);
        assert!(!b.fighters[0].guarding && !b.allowed(GUARD, &roster));
        b.act(GUARD, &roster, steady);
        assert_eq!(b.turn, 0, "a refused guard keeps the turn");
    }

    #[test]
    fn a_full_bar_turns_the_fourth_move_into_the_signature() {
        let (mut b, mut roster) = duel();
        roster[0].signature.name = "Domain".into();
        roster[0].signature.special = Some(Special::Confuse);
        roster[0].moves[3].recharge = true;
        b.fighters[0].hype = FULL_HYPE;
        b.act(3, &roster, steady);
        assert!(b.messages[0].starts_with("DOMAIN! "));
        assert_eq!(b.fighters[1].confused, 2);
        assert_eq!(b.fighters[0].hype, 0);
        assert!(!b.fighters[0].recharge, "not the fourth move");
    }

    /// The battle screen finds the move's own line by the notice before it.
    #[test]
    fn a_confused_move_is_announced_on_its_own_line() {
        let (mut b, mut roster) = duel();
        roster[0].moves[3].name = "Smash".into();
        roster[0].moves[3].message = "(name) smashes!".into();
        b.fighters[0].confused = 2;
        b.act(0, &roster, steady);
        assert_eq!(
            b.messages[..2],
            [
                "Ann is lost in the brainrot! A move is picked at random: Smash.",
                "Ann smashes! Bob takes 100 damage!"
            ]
        );
        assert_eq!(b.fighters[0].confused, 1);
    }

    #[test]
    fn the_damage_told_is_the_damage_dealt_on_a_critical_hit() {
        let (mut b, roster) = duel();
        b.fighters[0].sure = 1;
        b.act(0, &roster, steady);
        assert_eq!(b.fighters[1].hp, 300);
        assert!(
            b.messages[0].ends_with("CRITICAL HIT!! Bob takes 200 damage!"),
            "{}",
            b.messages[0]
        );
    }

    #[test]
    fn recoil_that_would_knock_its_user_out_cannot_be_chosen() {
        let (mut b, mut roster) = duel();
        roster[0].moves[0].recoil = 0.2;
        b.fighters[0].hp = 100;
        assert!(!b.allowed(0, &roster) && b.allowed(1, &roster));
        b.act(0, &roster, steady);
        assert_eq!((b.turn, b.fighters[1].hp), (0, 500), "the turn is kept");
        b.fighters[0].hp = 101;
        assert!(b.allowed(0, &roster));
    }

    #[test]
    fn a_charged_signature_lands_by_itself_next_turn() {
        for (special, untouchable) in [(Special::Charge, false), (Special::Summit, true)] {
            let (mut b, mut roster) = duel();
            roster[0].signature.special = Some(special);
            b.fighters[0].hype = FULL_HYPE;
            b.act(3, &roster, steady);
            assert!(b.fighters[0].charging);
            assert_eq!(b.fighters[1].hp, 500);
            b.act(0, &roster, steady);
            assert_eq!(b.fighters[0].hp == 500, untouchable);
            assert!(!b.fighters[0].charging);
            assert_eq!(b.fighters[1].hp, 400);
            assert_eq!(b.turn, 1, "the landing used up the turn");
        }
    }

    #[test]
    fn a_copied_charge_lands_too() {
        let (mut b, mut roster) = duel();
        roster[0].signature.special = Some(Special::Copy);
        roster[1].signature.special = Some(Special::Charge);
        b.fighters[0].hype = FULL_HYPE;
        b.act(3, &roster, steady);
        assert!(b.fighters[0].charging);
        b.act(GUARD, &roster, steady);
        assert!(!b.fighters[0].charging && b.fighters[1].hp < 500);
    }

    #[test]
    fn a_second_dose_of_poison_does_not_stack() {
        let (mut b, mut roster) = duel();
        roster[0].moves[0].poison = 2;
        b.fighters[1].poison = 3;
        b.act(0, &roster, steady);
        assert_eq!(b.fighters[1].poison, 3);
    }

    #[test]
    fn poison_follows_the_poisoned_and_can_finish_them() {
        let (mut b, roster) = duel();
        b.fighters[0].poison = 1;
        b.fighters[0].hp = POISON_DAMAGE;
        b.act(0, &roster, steady);
        assert_eq!(b.winner, Some(1));
        assert!(b.valid_snapshot(&roster, [Some(0), Some(1)]));
    }

    #[test]
    fn blindness_spoils_the_next_two_attacks_and_nothing_else() {
        let (mut b, mut roster) = duel();
        roster[0].moves[1].damage = 0;
        b.fighters[0].blind = 2;
        // The highest roll misses once the aim is spoiled; a move that hurts no one uses none up.
        b.act(1, &roster, steady);
        assert_eq!(b.fighters[0].blind, 2);
        for left in [1, 0] {
            b.turn = 0;
            b.act(0, &roster, steady);
            assert_eq!((b.fighters[0].blind, b.fighters[1].hp), (left, 500));
        }
        b.turn = 0;
        b.act(0, &roster, steady);
        assert_eq!(b.fighters[1].hp, 400);
    }

    #[test]
    fn draining_heals_from_what_was_dealt_up_to_full_health() {
        for (hp, after) in [(300, 350), (480, 500)] {
            let (mut b, mut roster) = duel();
            roster[0].moves[0].drain = 50;
            b.fighters[0].hp = hp;
            b.act(0, &roster, steady);
            assert_eq!(b.fighters[0].hp, after);
        }
    }

    #[test]
    fn cleansing_and_stripping_take_only_what_they_should() {
        let (mut b, mut roster) = duel();
        roster[0].moves[0].cleanse = true;
        roster[0].moves[0].strip = true;
        roster[0].moves[0].damage = 0;
        let me = &mut b.fighters[0];
        (me.poison, me.blind, me.attack_stage, me.defense_stage) = (2, 1, -2, 1);
        let them = &mut b.fighters[1];
        (them.attack_stage, them.defense_stage, them.doubled) = (3, -1, true);
        b.act(0, &roster, steady);
        let me = &b.fighters[0];
        assert_eq!(
            (me.poison, me.blind, me.attack_stage, me.defense_stage),
            (0, 0, 0, 1)
        );
        let them = &b.fighters[1];
        assert_eq!(
            (them.attack_stage, them.defense_stage, them.doubled),
            (0, -1, false)
        );
    }

    #[test]
    fn a_counter_answers_one_hit_with_half_of_it() {
        let (mut b, roster) = duel();
        b.fighters[1].counter = true;
        b.act(0, &roster, steady);
        assert_eq!((b.fighters[0].hp, b.fighters[1].hp), (450, 400));
        b.turn = 0;
        b.act(0, &roster, steady);
        assert_eq!((b.fighters[0].hp, b.fighters[1].hp), (450, 300));
        // It can finish the attacker off, but a knocked-out fighter never counters.
        for (attacker, defender, winner) in [(30, 500, 1), (30, 80, 0)] {
            let (mut b, roster) = duel();
            (b.fighters[0].hp, b.fighters[1].hp) = (attacker, defender);
            b.fighters[1].counter = true;
            b.act(0, &roster, steady);
            assert_eq!(b.winner, Some(winner));
            assert!(b.valid_snapshot(&roster, [Some(0), Some(1)]));
        }
    }

    #[test]
    fn hype_is_filled_and_drained_within_the_bar() {
        let (mut b, mut roster) = duel();
        let m = &mut roster[0].moves[0];
        (m.damage, m.hype, m.opp_hype) = (0, 100, 30);
        (b.fighters[0].hype, b.fighters[1].hype) = (50, 10);
        b.act(0, &roster, steady);
        assert_eq!((b.fighters[0].hype, b.fighters[1].hype), (FULL_HYPE, 0));
    }

    #[test]
    fn a_guard_stops_a_flinch() {
        for guarded in [false, true] {
            let (mut b, mut roster) = duel();
            roster[1].moves[0].flinch = 100;
            if guarded {
                b.act(GUARD, &roster, steady);
            } else {
                b.turn = 1;
            }
            b.act(0, &roster, steady);
            // Flinched, the turn comes straight back to the attacker.
            assert_eq!(b.turn, usize::from(!guarded), "guarded: {guarded}");
        }
    }
}
