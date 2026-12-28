use super::*;

/// A run continues even if the purchase is benched, eaten by a stack, sold,
/// or loses its trigger. Every such shop stays in the denominator.
#[derive(Serialize)]
pub(super) struct Outcome {
    arm: Arm,
    pub turns: Vec<Turn>,
    pub clear: bool,
    pub lives: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stories: Vec<serde_json::Value>,
    #[serde(skip)]
    pub boards: Vec<partners::Board>,
}
impl Outcome {
    pub fn new(arm: Arm) -> Self {
        Self {
            arm,
            turns: vec![],
            clear: false,
            lives: 0,
            stories: vec![],
            boards: vec![],
        }
    }
}
#[derive(Default, Serialize)]
pub(super) struct Turn {
    pub buys: Vec<String>,
    pub fuses: usize,
    pub rolls: usize,
    pub stacks: usize,
    win: bool,
    alive: bool,
    field: bool,
    stacked: bool,
    fused: bool,
    kept: bool,
    active: bool,
    fired: u32,
    work: bool,
    damage: u32,
    ally: u32,
    dropped: u32,
    spent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<Score>,
}

fn index(team: &[Unit], key: u32) -> Option<usize> {
    team.iter()
        .position(|u| u.nodes.iter().any(|n| n.key == key))
}

impl Turn {
    pub fn measure(
        &mut self,
        r: &Run,
        f: &Fight,
        key: u32,
        trigger: Option<Trigger>,
        carrier: u32,
    ) {
        self.stacked = carrier != key && index(&r.team, carrier).is_some();
        self.win = f.winner == Winner::A;
        self.spent = f.spent;
        let slot = index(&r.team, key);
        self.ally = f
            .stats
            .iter()
            .take(r.team.len())
            .enumerate()
            .filter(|(i, _)| Some(*i) != slot)
            .map(|(_, x)| x.triggers)
            .sum();
        self.dropped = f
            .events
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Spent { dropped } => {
                    Some(dropped.iter().filter(|v| v.starts_with('A')).count() as u32)
                }
                _ => None,
            })
            .sum();
        let Some(i) = slot else { return };
        let u = &r.team[i];
        self.field = true;
        self.fused = u.nodes.len() > 1;
        self.kept = Some(u.trigger) == trigger;
        let id = format!("A{}", i + 1);
        self.fired = f.stats[i].triggers;
        self.active = self.kept && self.fired > 0;
        self.damage = f.stats[i].damage;
        self.work = f.events.iter().any(|e| {
            matches!(&e.kind, EventKind::Node{unit,node,targets,fizzle:false,..}
            if unit==&id && u.nodes[*node].key==key && !targets.is_empty())
        });
        self.alive = f
            .events
            .last()
            .and_then(|e| e.after.get(&id))
            .is_some_and(|s| s.alive);
    }
}

pub(super) struct Audit<'a> {
    pub content: &'a Content,
    pub alt: &'a Content,
    pub quiet: Trigger,
    pub field: &'a Tower,
    pub key: u32,
    pub trigger: Option<Trigger>,
    pub carrier: u32,
    pub level: u32,
    pub n: usize,
    pub seed: u32,
}
#[derive(Default, Serialize)]
pub(super) struct Score {
    n: usize,
    wins: usize, // paired wins lost when only this part is silenced
    node: i32,
    listener: i32,
    together: i32,
    levels: i32,
    other: i32,
    helped: i32,
    crowded: usize,
    crowded_loss: usize,
}
fn other(f: &Fight, n: usize, slot: usize) -> i32 {
    f.stats
        .iter()
        .take(n)
        .enumerate()
        .filter(|(i, _)| *i != slot)
        .map(|(_, a)| a.triggers as i32)
        .sum()
}

pub(super) fn panel(len: usize, n: usize, seed: u32) -> Vec<(usize, u32)> {
    let mut rng = Rng(seed);
    let mut pick = (0..len).collect::<Vec<_>>();
    (0..n.min(len))
        .map(|i| {
            let j = i + rng.index(len - i);
            pick.swap(i, j);
            (pick[i], rng.draw() & !1)
        })
        .collect()
}

impl Audit<'_> {
    /// Hold both teams, ordering and seed fixed. Trigger match after a
    /// same-trigger fusion is ambiguous. A node always has a unique key.
    pub fn rate(&self, r: &Run, intervene: bool) -> Score {
        let team = &r.team;
        let mut copy = team.clone();
        let slot = index(team, self.key).filter(|_| intervene);
        let mute = slot.is_some_and(|i| Some(team[i].trigger) == self.trigger);
        if let Some(i) = slot.filter(|_| mute) {
            copy[i].trigger = self.quiet;
        }
        let mut silent = self.content.clone();
        silent.law.probe.omit_node = Some(self.key);
        let mut both = self.alt.clone();
        both.law.probe.omit_node = Some(self.key);
        let reduced = if self.key != self.carrier
            && let Some(i) = index(team, self.carrier)
        {
            let mut us = team.clone();
            let n = us[i]
                .nodes
                .iter_mut()
                .find(|n| n.key == self.carrier)
                .unwrap();
            n.level = n.level.saturating_sub(self.level).max(1);
            Some(us)
        } else {
            None
        };
        let mut result = Score::default();
        let pool = &self.field.floors[r.floor - 1];
        for (i, seed) in panel(pool.len(), self.n, self.seed) {
            let them = &pool[i].team;
            for x in [seed, seed | 1] {
                let score = |c: &Content, us: &[Unit]| fight(c, us, them, x, Log::Result);
                let live = score(self.content, team);
                let w = i32::from(live.winner == Winner::A);
                result.n += 1;
                result.wins += w as usize;
                if let Some(us) = &reduced {
                    result.levels += w - i32::from(score(self.content, us).winner == Winner::A);
                }
                if let Some(k) = slot {
                    let without = score(&silent, team);
                    let delta_node = w - i32::from(without.winner == Winner::A);
                    result.node += delta_node;
                    result.together += if mute {
                        w - i32::from(score(&both, &copy).winner == Winner::A)
                    } else {
                        delta_node
                    };
                    result.helped += other(&live, team.len(), k) - other(&without, team.len(), k);
                    if mute {
                        let no = score(self.alt, &copy);
                        let delta = other(&live, team.len(), k) - other(&no, team.len(), k);
                        result.listener += w - i32::from(no.winner == Winner::A);
                        result.other += delta;
                        if live.spent && delta < 0 {
                            result.crowded += 1;
                            result.crowded_loss += usize::from(w == 0 && no.winner == Winner::A);
                        }
                    }
                }
            }
        }
        result
    }
}
