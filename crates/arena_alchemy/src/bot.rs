//! Deterministic whole-run bots and tower generation, playing strictly via `Run::act`.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Skill {
    Careless,
    Careful,
    Skilled,
}
impl Skill {
    pub fn name(self) -> &'static str {
        match self {
            Self::Careless => "careless",
            Self::Careful => "careful",
            Self::Skilled => "skilled",
        }
    }
    pub fn parse(s: &str) -> RulesResult<Self> {
        match s.to_ascii_lowercase().as_str() {
            "careless" => Ok(Self::Careless),
            "careful" => Ok(Self::Careful),
            "skilled" => Ok(Self::Skilled),
            _ => Err(format!("unknown skill: {s}")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    Fortress,
    Berserk,
    Grove,
    Plague,
    Gunline,
    Sacrifice,
    Lifeblood,
}
impl Way {
    pub const ALL: &'static [Self] = &[
        Self::Fortress,
        Self::Berserk,
        Self::Grove,
        Self::Plague,
        Self::Gunline,
        Self::Sacrifice,
        Self::Lifeblood,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Fortress => "Fortress",
            Self::Berserk => "Berserk",
            Self::Grove => "Grove",
            Self::Plague => "Plague",
            Self::Gunline => "Gunline",
            Self::Sacrifice => "Sacrifice",
            Self::Lifeblood => "Lifeblood",
        }
    }
    pub fn parse(s: &str) -> RulesResult<Self> {
        match s.to_ascii_lowercase().as_str() {
            "fortress" => Ok(Self::Fortress),
            "berserk" => Ok(Self::Berserk),
            "grove" => Ok(Self::Grove),
            "plague" => Ok(Self::Plague),
            "gunline" => Ok(Self::Gunline),
            "sacrifice" => Ok(Self::Sacrifice),
            "lifeblood" => Ok(Self::Lifeblood),
            _ => Err(format!("unknown way: {s}")),
        }
    }
    /// Core abilities that define a way (counted for purity checks).
    pub fn is_core_ability(self, a: Ability) -> bool {
        use Ability::*;
        match self {
            Self::Fortress => matches!(a, Shield),
            Self::Berserk => matches!(a, Strength),
            Self::Grove => matches!(a, Treant),
            Self::Plague => matches!(a, Plague),
            Self::Gunline => matches!(a, Shot | Split | Ricochet | Expose),
            Self::Sacrifice => matches!(a, Bone | Reanimate),
            Self::Lifeblood => matches!(a, Heal | Vitality),
        }
    }
    /// Core triggers that define a way (counted for purity checks).
    pub fn is_core_trigger(self, t: Trigger) -> bool {
        use Trigger::*;
        match self {
            Self::Fortress => matches!(t, Ashield),
            Self::Berserk => matches!(t, Apower),
            Self::Grove => matches!(t, Asummon),
            Self::Plague => false, // Plague is defined by Plague ability; Asummon is secondary.
            Self::Gunline => matches!(t, Dealt),
            Self::Sacrifice => matches!(t, Adeath),
            Self::Lifeblood => matches!(t, Ahp),
        }
    }
    /// Secondary support abilities/triggers that help the way function without laundering it.
    pub fn support_weight(self, t: Trigger, a: Ability) -> f64 {
        use Ability as A;
        use Trigger as T;
        let mut w = 0.0;
        if self.is_core_ability(a) {
            w += 2.0;
        }
        if self.is_core_trigger(t) {
            w += 1.6;
        }
        match self {
            Self::Fortress => {
                if matches!(a, A::Shot | A::Vitality | A::Heal) && t == T::Ashield {
                    w += 0.9;
                }
                if matches!(t, T::Taken | T::Ahp | T::Dealt) && a == A::Shield {
                    w += 0.6;
                }
            }
            Self::Berserk => {
                if t == T::Strike && a == A::Strength {
                    w += 0.8;
                }
                if t == T::Apower && a == A::Ricochet {
                    w += 0.9;
                }
            }
            Self::Grove => {
                if t == T::Asummon && a == A::Vitality {
                    w += 1.0;
                }
                if t == T::Ahp && a == A::Treant {
                    w += 0.8;
                }
            }
            Self::Plague => {
                if t == T::Asummon && matches!(a, A::Vitality | A::Bone | A::Treant) {
                    w += 0.7;
                }
                if matches!(t, T::Strike | T::Taken | T::Edeath) && a == A::Plague {
                    w += 0.5;
                }
            }
            Self::Gunline => {
                if matches!(t, T::Start | T::Strike | T::Taken | T::Edeath)
                    && matches!(a, A::Shot | A::Split | A::Ricochet | A::Expose)
                {
                    w += 0.4;
                }
            }
            Self::Sacrifice => {
                if a == A::Treant || a == A::Bomb {
                    w += 0.7;
                }
                if t == T::Asummon && a == A::Bone {
                    w += 1.0;
                }
            }
            Self::Lifeblood => {
                if t == T::Taken && a == A::Heal {
                    w += 0.6;
                }
                if t == T::Ahp && matches!(a, A::Shield | A::Treant) {
                    w += 0.9;
                }
                if t == T::Ashield && a == A::Vitality {
                    w += 0.7;
                }
            }
        }
        w
    }
    pub fn unit_is_on_way(self, u: &Unit) -> bool {
        self.is_core_trigger(u.trigger) || u.nodes.iter().any(|n| self.is_core_ability(n.ability))
    }
    pub fn unit_affinity(self, u: &Unit) -> f64 {
        let mut s = 0.0;
        for n in &u.nodes {
            s += self.support_weight(u.trigger, n.ability);
        }
        s
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Strategy {
    FreePlay,
    Committed(Way),
}
impl Strategy {
    pub fn label(self) -> String {
        match self {
            Self::FreePlay => "free".into(),
            Self::Committed(w) => w.name().to_ascii_lowercase(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BotConfig {
    pub skill: Skill,
    pub strategy: Strategy,
    pub explain: bool,
}
impl BotConfig {
    pub fn new(skill: Skill, strategy: Strategy) -> Self {
        Self {
            skill,
            strategy,
            explain: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decision {
    pub floor: usize,
    pub action: Action,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct FloorRecord {
    pub floor: usize,
    pub shop_start: Run,
    pub team: Vec<Unit>,
    pub opponent: Opponent,
    pub fight: Fight,
    pub bought_heroes: Vec<String>,
    pub passed_heroes: Vec<String>,
    pub stacked_heroes: Vec<String>,
    pub on_way_buys: u32,
    pub total_buys: u32,
}

#[derive(Clone, Debug)]
pub struct RunTrace {
    pub seed: u32,
    pub skill: Skill,
    pub strategy: Strategy,
    pub chosen_way: Option<Way>,
    pub run: Run,
    pub floors: Vec<FloorRecord>,
    pub decisions: Vec<Decision>,
    pub actions: Vec<Action>,
}

/// Deterministic hash mixer for separating bot search RNG from run fight RNG.
fn mix(a: u32, b: u32) -> u32 {
    let mut x = a ^ b.wrapping_mul(0x9e37_79b9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    x = x.wrapping_mul(0xc2b2_ae35);
    x ^ (x >> 16)
}

/// Format a single unit as a compact readable chain string.
pub fn format_unit_chain(c: &Content, u: &Unit) -> String {
    let mut out = format!(
        "{} {}/{} [{}]",
        u.looks.join("+"),
        u.p,
        u.hp,
        c.triggers[&u.trigger].name
    );
    let view = u.view(c);
    if !view.nodes.is_empty() {
        out.push_str(" (");
        for (idx, nv) in view.nodes.iter().enumerate() {
            if idx > 0 {
                out.push_str(", ");
            }
            let x = nv.node;
            let parent = if x.parent < 0 {
                "T".to_string()
            } else {
                c.abilities[&u.nodes[x.parent as usize].ability].name.clone()
            };
            let arrow = match x.dir {
                Side::Up => "↑",
                Side::Right => "→",
                Side::Left => "←",
                #[cfg(test)]
                Side::Down => "↓",
            };
            out.push_str(&format!(
                "{parent}{arrow}{} lv{} -> {}",
                c.abilities[&x.ability].name, x.level, nv.reach.whom
            ));
        }
        out.push(')');
    }
    out
}

pub fn format_team_chains(c: &Content, team: &[Unit]) -> String {
    team.iter()
        .enumerate()
        .map(|(i, u)| format!("  {}. {}", i + 1, format_unit_chain(c, u)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Canonical team signature for deduplicating tower ghosts (ignores unit ids and node keys).
pub fn team_signature(team: &[Unit]) -> String {
    let mut parts = Vec::with_capacity(team.len());
    for u in team {
        let mut s = format!(
            "{}:{}/{}:{:?}",
            u.looks.join("+"),
            u.p,
            u.hp,
            u.trigger
        );
        for n in &u.nodes {
            s.push_str(&format!(
                "|{:?}l{}p{}d{:?}",
                n.ability, n.level, n.parent, n.dir
            ));
        }
        parts.push(s);
    }
    parts.join(" // ")
}

/// Canonical layout signature of one unit's nodes (ignoring keys).
pub fn unit_topology_key(u: &Unit) -> Vec<(Ability, u32, i8, Side)> {
    u.nodes
        .iter()
        .map(|n| (n.ability, n.level, n.parent, n.dir))
        .collect()
}

/// Enumerate sane legal `MoveAbility` actions for a single unit `unit_idx`.
/// A port is "sane" if its resolved side (`Us` vs `Foe`) matches `ability.likes` (or `Any`).
pub fn sane_move_actions(c: &Content, u: &Unit, unit_idx: usize) -> Vec<Action> {
    if u.nodes.len() < 2 {
        return vec![];
    }
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    seen.insert(unit_topology_key(u));

    for node in &u.nodes {
        let Ok(bare) = u.without(c, node.key) else {
            continue;
        };
        let likes = c.abilities[&node.ability].likes;
        for arrow in bare.open(c) {
            let sane = likes == Affinity::Any || likes == arrow.reach.side;
            if !sane {
                continue;
            }
            let to = Place::Arrow {
                from: arrow.from,
                dir: arrow.dir,
            };
            if let Ok(cand) = u.move_ability(c, node.key, to)
                && seen.insert(unit_topology_key(&cand))
            {
                out.push(Action::MoveAbility {
                    unit: unit_idx,
                    key: node.key,
                    to,
                });
            }
        }
        for other in &bare.nodes {
            let to = Place::Before(other.key);
            if let Ok(cand) = u.move_ability(c, node.key, to) {
                // Check the inserted node landed on a sane port.
                let view = cand.view(c);
                let ok_port = view.nodes.iter().all(|nv| {
                    let l = c.abilities[&nv.node.ability].likes;
                    l == Affinity::Any || l == nv.reach.side
                });
                if ok_port && seen.insert(unit_topology_key(&cand)) {
                    out.push(Action::MoveAbility {
                        unit: unit_idx,
                        key: node.key,
                        to,
                    });
                }
            }
        }
    }
    out
}

/// Play one complete run deterministically via `Run::act`, returning full trace and replayable actions.
pub fn play_run(c: &Content, tower: &Tower, seed: u32, cfg: BotConfig) -> RunTrace {
    let mut run = Run::new(c, tower, seed);
    let mut bot_rng = Rng(mix(seed, 0x51a7_c0de ^ (cfg.skill as u32 + 1)));
    let mut chosen_way = match cfg.strategy {
        Strategy::Committed(w) => Some(w),
        Strategy::FreePlay => None,
    };
    let mut floors = Vec::with_capacity(c.floors);
    let mut decisions = Vec::new();
    let mut actions = Vec::new();

    while !run.over {
        let floor = run.floor;
        let shop_start = run.clone();
        let initial_offers: Vec<String> = run
            .offers
            .iter()
            .flatten()
            .map(|o| o.unit.looks[0].clone())
            .collect();
        let mut bought_heroes = Vec::new();
        let mut stacked_heroes = Vec::new();
        let mut on_way_buys = 0u32;
        let mut total_buys = 0u32;

        // FreePlay way selection on floors 3..=5.
        if cfg.strategy == Strategy::FreePlay
            && cfg.skill != Skill::Careless
            && (3..=5).contains(&floor)
        {
            chosen_way = pick_freeplay_way(&run, chosen_way);
        }

        let floor_actions = match cfg.skill {
            Skill::Careless => plan_floor_careless(c, &run, &mut bot_rng),
            Skill::Careful => plan_floor_careful(c, tower, &run, chosen_way, cfg.strategy, &mut bot_rng, cfg.explain),
            Skill::Skilled => plan_floor_skilled(c, tower, &run, chosen_way, cfg.strategy, &mut bot_rng, cfg.explain),
        };

        for (act, reason) in floor_actions {
            // Track buy/stack telemetry before applying.
            match &act {
                Action::Buy { offer, .. }
                | Action::BuyAndFuse { offer, .. }
                | Action::BuyAndStack { offer, .. } => {
                    if let Some(Some(o)) = run.offers.get(*offer) {
                        let name = o.unit.looks[0].clone();
                        bought_heroes.push(name.clone());
                        if matches!(act, Action::BuyAndStack { .. }) {
                            stacked_heroes.push(name);
                        }
                        total_buys += 1;
                        if let Some(w) = chosen_way
                            && w.unit_is_on_way(&o.unit)
                        {
                            on_way_buys += 1;
                        }
                    }
                }
                Action::Stack { from, .. } => {
                    if let Some(u) = run.team.get(*from) {
                        stacked_heroes.push(u.looks[0].clone());
                    }
                }
                _ => {}
            }
            if cfg.explain {
                decisions.push(Decision {
                    floor,
                    action: act.clone(),
                    reason,
                });
            }
            actions.push(act.clone());
            let res = run
                .act(c, tower, act)
                .expect("bot only emits legal actions");
            if let Some(f) = res {
                let passed_heroes = initial_offers
                    .iter()
                    .filter(|h| !bought_heroes.contains(h))
                    .cloned()
                    .collect();
                floors.push(FloorRecord {
                    floor,
                    shop_start: shop_start.clone(),
                    team: run.team.clone(),
                    opponent: shop_start.opponent.clone(),
                    fight: f,
                    bought_heroes,
                    passed_heroes,
                    stacked_heroes,
                    on_way_buys,
                    total_buys,
                });
                break;
            }
        }
    }

    RunTrace {
        seed,
        skill: cfg.skill,
        strategy: cfg.strategy,
        chosen_way,
        run,
        floors,
        decisions,
        actions,
    }
}

fn pick_freeplay_way(run: &Run, current: Option<Way>) -> Option<Way> {
    let mut best: Option<(Way, f64)> = None;
    for &w in Way::ALL {
        let mut score = 0.0;
        for u in &run.team {
            score += w.unit_affinity(u) * 1.5;
        }
        for o in run.offers.iter().flatten() {
            score += w.unit_affinity(&o.unit) * 0.5;
        }
        if current == Some(w) {
            score += 1.2; // mild hysteresis so bots don't thrash
        }
        if best.is_none_or(|(_, s)| score > s) {
            best = Some((w, score));
        }
    }
    best.and_then(|(w, s)| (s >= 2.5).then_some(w))
}

/// Evaluate a candidate team against visible current opponent + sampled future tower ghosts.
/// Uses paired seeds (canceling going-first variance) from a dedicated eval seed space.
pub fn eval_board(
    c: &Content,
    team: &[Unit],
    cur_opp: &[Unit],
    future_opps: &[&[Unit]],
    eval_seed: u32,
    m_cur: usize,
    m_fut: usize,
    way: Option<Way>,
    strategy: Strategy,
    floor: usize,
) -> (f64, f64, f64) {
    if team.is_empty() {
        return (-1.0, 0.0, 0.0);
    }
    let fight_score = |opp: &[Unit], seed: u32| -> f64 {
        let f = fight(c, team, opp, seed, Log::Result);
        match f.winner {
            Winner::A => 1.0 + 0.025 * (f.survivors[0] as f64 / 5.0),
            Winner::Draw => 0.25,
            Winner::B => -0.025 * (f.survivors[1] as f64 / 5.0),
            #[cfg(test)]
            Winner::Unfinished => 0.25,
        }
    };

    let mut cur_sum = 0.0;
    let pairs_cur = (m_cur / 2).max(1);
    for i in 0..pairs_cur {
        let base = mix(eval_seed, i as u32) & !1;
        cur_sum += fight_score(cur_opp, base);
        cur_sum += fight_score(cur_opp, base | 1);
    }
    let cur_wr = cur_sum / (pairs_cur * 2) as f64;

    let fut_wr = if future_opps.is_empty() || m_fut == 0 {
        cur_wr
    } else {
        let mut fut_sum = 0.0;
        let pairs_fut = (m_fut / 2).max(1);
        for i in 0..pairs_fut {
            let opp = future_opps[i % future_opps.len()];
            let base = mix(eval_seed ^ 0x7f4a_7c15, i as u32) & !1;
            fut_sum += fight_score(opp, base);
            fut_sum += fight_score(opp, base | 1);
        }
        fut_sum / (pairs_fut * 2) as f64
    };

    let pot = team_potential(c, team, way, strategy, floor);
    let (w_cur, w_fut, w_pot) = match strategy {
        Strategy::Committed(_) => (0.48, 0.27, 0.25),
        Strategy::FreePlay => (0.55, 0.30, 0.15),
    };
    let total = w_cur * cur_wr + w_fut * fut_wr + w_pot * pot;
    (total, cur_wr.clamp(0.0, 1.0), fut_wr.clamp(0.0, 1.0))
}

/// Structural + way potential in [0, 1], encouraging real synergy, fused chains, and way purity.
fn team_potential(
    c: &Content,
    team: &[Unit],
    way: Option<Way>,
    strategy: Strategy,
    floor: usize,
) -> f64 {
    if team.is_empty() {
        return 0.0;
    }
    let link_count = links(c, team).len() as f64;
    let total_nodes: usize = team.iter().map(|u| u.nodes.len()).sum();
    let total_levels: u32 = team
        .iter()
        .flat_map(|u| u.nodes.iter())
        .map(|n| n.level)
        .sum();
    let fused_depth: f64 = team
        .iter()
        .map(|u| {
            u.nodes
                .iter()
                .filter(|n| n.parent >= 0)
                .count() as f64
        })
        .sum();
    let stat_sum: f64 = team.iter().map(|u| (u.p + u.hp) as f64).sum();
    let norm = (10.0 + floor as f64 * 6.0).max(12.0);
    let base_struct = ((stat_sum / norm) * 0.25
        + (link_count / 6.0).min(1.0) * 0.30
        + (fused_depth / 4.0).min(1.0) * 0.20
        + (total_levels as f64 / (floor as f64 * 3.0 + 4.0)).min(1.0) * 0.15
        + (total_nodes as f64 / 8.0).min(1.0) * 0.10)
        .clamp(0.0, 1.0);

    match (strategy, way) {
        (Strategy::Committed(w), _) => {
            let on_units = team.iter().filter(|u| w.unit_is_on_way(u)).count() as f64;
            let on_abils = team
                .iter()
                .flat_map(|u| u.nodes.iter())
                .filter(|n| w.is_core_ability(n.ability))
                .count() as f64;
            let on_trigs = team
                .iter()
                .filter(|u| w.is_core_trigger(u.trigger))
                .count() as f64;
            let aff: f64 = team.iter().map(|u| w.unit_affinity(u)).sum();
            let purity = if total_nodes > 0 {
                (on_abils + on_trigs * 0.8) / (total_nodes as f64 + 1.0)
            } else {
                0.0
            };
            let way_term = ((aff / (4.0 + floor as f64 * 1.4)).min(1.0) * 0.55
                + purity.min(1.0) * 0.30
                + (on_units / team.len().max(1) as f64) * 0.15)
                .clamp(0.0, 1.0);
            0.35 * base_struct + 0.65 * way_term
        }
        (Strategy::FreePlay, Some(w)) => {
            let aff: f64 = team.iter().map(|u| w.unit_affinity(u)).sum();
            let way_term = (aff / (5.0 + floor as f64 * 1.5)).min(1.0);
            0.70 * base_struct + 0.30 * way_term
        }
        (Strategy::FreePlay, None) => base_struct,
    }
}

fn sample_future_opps<'a>(
    tower: &'a Tower,
    floor: usize,
    count: usize,
    rng: &mut Rng,
) -> Vec<&'a [Unit]> {
    let mut out = Vec::with_capacity(count);
    let max_f = tower.floors.len();
    for i in 0..count {
        let f = if i % 3 == 2 && floor + 2 <= max_f {
            floor + 2
        } else if floor + 1 <= max_f {
            floor + 1
        } else {
            floor
        };
        let pool = &tower.floors[f - 1];
        out.push(pool[rng.index(pool.len())].team.as_slice());
    }
    out
}

/// Apply a sequence of actions to a cloned run, silently verifying legality.
fn apply_seq(c: &Content, tower: &Tower, base: &Run, seq: &[Action]) -> Option<Run> {
    let mut r = base.clone();
    for a in seq {
        if r.act_with_log(c, tower, a.clone(), Log::Result).is_err() {
            return None;
        }
    }
    Some(r)
}

/// Given a Run with an open fusion, pick the best (trigger, sane MoveAbility steps, Seal).
fn best_fusion_finish(
    c: &Content,
    tower: &Tower,
    open_run: &Run,
    future_opps: &[&[Unit]],
    eval_seed: u32,
    m_cur: usize,
    m_fut: usize,
    way: Option<Way>,
    strategy: Strategy,
    optimize_moves: bool,
) -> (Vec<Action>, Run, f64, f64, f64) {
    let Some(f) = &open_run.fusion else {
        let (sc, cw, fw) = eval_board(
            c,
            &open_run.team,
            &open_run.opponent.team,
            future_opps,
            eval_seed,
            m_cur,
            m_fut,
            way,
            strategy,
            open_run.floor,
        );
        return (vec![], open_run.clone(), sc, cw, fw);
    };
    let unit_idx = f.unit;
    let can_swap = f.other.trigger != open_run.team[unit_idx].trigger;

    let mut best_seq = vec![Action::Seal];
    let mut best_run = apply_seq(c, tower, open_run, &best_seq).unwrap();
    let (mut best_sc, mut best_cw, mut best_fw) = eval_board(
        c,
        &best_run.team,
        &open_run.opponent.team,
        future_opps,
        eval_seed,
        m_cur,
        m_fut,
        way,
        strategy,
        open_run.floor,
    );

    let variants: Vec<Vec<Action>> = if can_swap {
        vec![vec![], vec![Action::SwapTrigger]]
    } else {
        vec![vec![]]
    };

    for prefix in variants {
        let Some(mut state) = apply_seq(c, tower, open_run, &prefix) else {
            continue;
        };
        let mut seq = prefix;
        let (mut cur_sc, mut cur_cw, mut cur_fw) = eval_board(
            c,
            &state.team,
            &open_run.opponent.team,
            future_opps,
            eval_seed,
            m_cur,
            m_fut,
            way,
            strategy,
            open_run.floor,
        );
        if optimize_moves {
            let moves = sane_move_actions(c, &state.team[unit_idx], unit_idx);
            let mut best_mv: Option<(Action, Run, f64, f64, f64)> = None;
            for mv in moves.into_iter().take(10) {
                if let Some(next) = apply_seq(c, tower, &state, std::slice::from_ref(&mv)) {
                    let (sc, cw, fw) = eval_board(
                        c,
                        &next.team,
                        &open_run.opponent.team,
                        future_opps,
                        eval_seed,
                        m_cur,
                        m_fut,
                        way,
                        strategy,
                        open_run.floor,
                    );
                    if sc > cur_sc + 0.005 && best_mv.as_ref().is_none_or(|b| sc > b.2) {
                        best_mv = Some((mv, next, sc, cw, fw));
                    }
                }
            }
            if let Some((mv, next, sc, cw, fw)) = best_mv {
                seq.push(mv);
                state = next;
                cur_sc = sc;
                cur_cw = cw;
                cur_fw = fw;
            }
        }
        seq.push(Action::Seal);
        if let Some(sealed) = apply_seq(c, tower, &state, &[Action::Seal])
            && cur_sc > best_sc
        {
            best_sc = cur_sc;
            best_cw = cur_cw;
            best_fw = cur_fw;
            best_seq = seq;
            best_run = sealed;
        }
    }

    (best_seq, best_run, best_sc, best_cw, best_fw)
}

/// Careless bot: legal random play with minimal structure (targets floors 4–6).
fn plan_floor_careless(
    c: &Content,
    start: &Run,
    rng: &mut Rng,
) -> Vec<(Action, String)> {
    let mut run = start.clone();
    let mut out = Vec::new();
    let tower_dummy = Tower {
        floors: vec![vec![run.opponent.clone()]; c.floors.max(run.floor)],
    };

    let mut rerolls = 0;
    for _ in 0..10 {
        let avail_offers: Vec<usize> = run
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, o)| o.as_ref().map(|_| i))
            .collect();

        if run.gold >= c.cost && !avail_offers.is_empty() {
            let offer = avail_offers[rng.index(avail_offers.len())];
            let ou = run.offers[offer].as_ref().unwrap().unit.clone();
            let mut choices: Vec<Action> = Vec::new();
            if run.team.len() < c.team_size {
                let place = rng.index(run.team.len() + 1);
                choices.push(Action::Buy { offer, place });
                choices.push(Action::Buy { offer, place }); // bias toward wide
            }
            for (into, a) in run.team.iter().enumerate() {
                if can_fuse(c, a, &ou) {
                    choices.push(Action::BuyAndFuse { offer, into });
                }
                if stack(c, a, &ou).is_ok() {
                    choices.push(Action::BuyAndStack { offer, into });
                }
            }
            if choices.is_empty() {
                // Full board and no merge: 35% chance to sell random unit and buy
                if !run.team.is_empty() && rng.index(100) < 35 {
                    let sell = Action::Sell {
                        unit: rng.index(run.team.len()),
                    };
                    if run.act_with_log(c, &tower_dummy, sell.clone(), Log::Result).is_ok() {
                        out.push((sell, "careless sell to make space".into()));
                        continue;
                    }
                }
                break;
            }
            let act = choices[rng.index(choices.len())].clone();
            if run.act_with_log(c, &tower_dummy, act.clone(), Log::Result).is_ok() {
                out.push((act, "careless buy".into()));
                if let Some(f) = &run.fusion {
                    if f.other.trigger != run.team[f.unit].trigger && rng.index(2) == 0 {
                        let _ = run.act_with_log(c, &tower_dummy, Action::SwapTrigger, Log::Result);
                        out.push((Action::SwapTrigger, "careless random trigger".into()));
                    }
                    let _ = run.act_with_log(c, &tower_dummy, Action::Seal, Log::Result);
                    out.push((Action::Seal, "seal fusion".into()));
                }
                continue;
            }
        }

        // Occasional random board fuse/stack (25%)
        if rng.index(4) == 0 && run.team.len() >= 2 {
            let mut merges = Vec::new();
            for from in 0..run.team.len() {
                for into in 0..run.team.len() {
                    if from == into {
                        continue;
                    }
                    if can_fuse(c, &run.team[into], &run.team[from]) {
                        merges.push(Action::Fuse { from, into });
                    }
                    if stack(c, &run.team[into], &run.team[from]).is_ok() {
                        merges.push(Action::Stack { from, into });
                    }
                }
            }
            if !merges.is_empty() {
                let act = merges[rng.index(merges.len())].clone();
                if run.act_with_log(c, &tower_dummy, act.clone(), Log::Result).is_ok() {
                    out.push((act, "careless board merge".into()));
                    if let Some(f) = &run.fusion {
                        if f.other.trigger != run.team[f.unit].trigger && rng.index(2) == 0 {
                            let _ = run.act_with_log(c, &tower_dummy, Action::SwapTrigger, Log::Result);
                            out.push((Action::SwapTrigger, "careless random trigger".into()));
                        }
                        let _ = run.act_with_log(c, &tower_dummy, Action::Seal, Log::Result);
                        out.push((Action::Seal, "seal fusion".into()));
                    }
                }
            }
        }

        if run.gold >= c.reroll && rerolls < 1 && rng.index(5) == 0 {
            if run.act_with_log(c, &tower_dummy, Action::Reroll, Log::Result).is_ok() {
                rerolls += 1;
                out.push((Action::Reroll, "careless reroll".into()));
                continue;
            }
        }
        break;
    }

    out.push((Action::StartFight, "start fight".into()));
    out
}

/// Generate candidate macro-action sequences from a shop state (each ends with fusion sealed).
struct MacroCandidate {
    actions: Vec<Action>,
    after: Run,
    score: f64,
    cur_wr: f64,
    fut_wr: f64,
    label: String,
}

#[derive(Clone, Copy, Debug)]
struct SkilledOpts {
    allow_fuse: bool,
    allow_stack: bool,
    see_enemy: bool,
    counter_focus: bool,
    force_pair: Option<(usize, usize)>,
}
impl Default for SkilledOpts {
    fn default() -> Self {
        Self {
            allow_fuse: true,
            allow_stack: true,
            see_enemy: true,
            counter_focus: false,
            force_pair: None,
        }
    }
}

fn generate_macro_candidates(
    c: &Content,
    tower: &Tower,
    run: &Run,
    future_opps: &[&[Unit]],
    eval_seed: u32,
    m_cur: usize,
    m_fut: usize,
    way: Option<Way>,
    strategy: Strategy,
    deep_moves: bool,
    allow_sell_buy: bool,
) -> Vec<MacroCandidate> {
    generate_macro_candidates_opts(
        c,
        tower,
        run,
        future_opps,
        eval_seed,
        m_cur,
        m_fut,
        way,
        strategy,
        deep_moves,
        allow_sell_buy,
        SkilledOpts::default(),
    )
}

#[allow(clippy::too_many_arguments)]
fn generate_macro_candidates_opts(
    c: &Content,
    tower: &Tower,
    run: &Run,
    future_opps: &[&[Unit]],
    eval_seed: u32,
    m_cur: usize,
    m_fut: usize,
    way: Option<Way>,
    strategy: Strategy,
    deep_moves: bool,
    allow_sell_buy: bool,
    opts: SkilledOpts,
) -> Vec<MacroCandidate> {
    let mut cands = Vec::new();
    let mut seen_boards = BTreeSet::new();

    let eval_team_opt = |team: &[Unit]| -> (f64, f64, f64) {
        if !opts.see_enemy {
            // Blind: evaluate purely against unknown floor/future ghosts, never peeking at run.opponent.
            let dummy_cur = future_opps.first().copied().unwrap_or(&[]);
            eval_board(
                c,
                team,
                dummy_cur,
                future_opps,
                eval_seed,
                m_cur,
                m_fut,
                way,
                strategy,
                run.floor,
            )
        } else if opts.counter_focus {
            let (base, cw, fw) = eval_board(
                c,
                team,
                &run.opponent.team,
                future_opps,
                eval_seed,
                m_cur,
                m_fut,
                way,
                strategy,
                run.floor,
            );
            // Counter-picker weights visible floor heavily (85% visible, 10% next, 5% structure)
            let sc = 0.85 * cw + 0.10 * fw + 0.05 * base;
            (sc, cw, fw)
        } else {
            eval_board(
                c,
                team,
                &run.opponent.team,
                future_opps,
                eval_seed,
                m_cur,
                m_fut,
                way,
                strategy,
                run.floor,
            )
        }
    };

    macro_rules! push_scored {
        ($actions:expr, $after:expr, $score:expr, $cur_wr:expr, $fut_wr:expr, $label:expr) => {{
            let sig = format!("{}:{}", $after.gold, team_signature(&$after.team));
            if seen_boards.insert(sig) {
                cands.push(MacroCandidate {
                    actions: $actions,
                    after: $after,
                    score: $score,
                    cur_wr: $cur_wr,
                    fut_wr: $fut_wr,
                    label: $label,
                });
            }
        }};
    }
    macro_rules! push_eval {
        ($actions:expr, $after:expr, $label:expr) => {{
            let sig = format!("{}:{}", $after.gold, team_signature(&$after.team));
            if seen_boards.insert(sig) {
                let (score, cur_wr, fut_wr) = eval_team_opt(&$after.team);
                cands.push(MacroCandidate {
                    actions: $actions,
                    after: $after,
                    score,
                    cur_wr,
                    fut_wr,
                    label: $label,
                });
            }
        }};
    }

    // 1. Offer purchases (Buy, BuyAndFuse, BuyAndStack)
    if run.gold >= c.cost {
        for (offer, slot) in run.offers.iter().enumerate() {
            let Some(o) = slot else { continue };
            let name = &o.unit.looks[0];
            if run.team.len() < c.team_size {
                let places: Vec<usize> = if run.team.is_empty() {
                    vec![0]
                } else {
                    vec![0, run.team.len()]
                };
                for place in places {
                    let act = Action::Buy { offer, place };
                    if let Some(after) = apply_seq(c, tower, run, std::slice::from_ref(&act)) {
                        push_eval!(vec![act], after, format!("Buy {name} at slot {place}"));
                    }
                }
            }
            for (into, a) in run.team.iter().enumerate() {
                if opts.allow_fuse && can_fuse(c, a, &o.unit) {
                    let act = Action::BuyAndFuse { offer, into };
                    if let Some(open) = apply_seq(c, tower, run, std::slice::from_ref(&act)) {
                        let (fin, after, score, cur_wr, fut_wr) = best_fusion_finish(
                            c,
                            tower,
                            &open,
                            future_opps,
                            eval_seed,
                            m_cur,
                            m_fut,
                            way,
                            strategy,
                            deep_moves,
                        );
                        let (score, cur_wr, fut_wr) = if !opts.see_enemy || opts.counter_focus {
                            eval_team_opt(&after.team)
                        } else {
                            (score, cur_wr, fut_wr)
                        };
                        let mut seq = vec![act];
                        seq.extend(fin);
                        push_scored!(
                            seq,
                            after,
                            score,
                            cur_wr,
                            fut_wr,
                            format!("BuyAndFuse {name} into slot {into} ({})", a.looks.join("+"))
                        );
                    }
                }
                if opts.allow_stack && stack(c, a, &o.unit).is_ok() {
                    let act = Action::BuyAndStack { offer, into };
                    if let Some(after) = apply_seq(c, tower, run, std::slice::from_ref(&act)) {
                        push_eval!(
                            vec![act],
                            after,
                            format!("BuyAndStack {name} onto slot {into} ({})", a.looks.join("+"))
                        );
                    }
                }
            }
        }
    }

    // 2. Board merges (Fuse, Stack)
    for from in 0..run.team.len() {
        for into in 0..run.team.len() {
            if from == into {
                continue;
            }
            if opts.allow_fuse && can_fuse(c, &run.team[into], &run.team[from]) {
                let act = Action::Fuse { from, into };
                if let Some(open) = apply_seq(c, tower, run, std::slice::from_ref(&act)) {
                    let (fin, after, score, cur_wr, fut_wr) = best_fusion_finish(
                        c,
                        tower,
                        &open,
                        future_opps,
                        eval_seed,
                        m_cur,
                        m_fut,
                        way,
                        strategy,
                        deep_moves,
                    );
                    let (score, cur_wr, fut_wr) = if !opts.see_enemy || opts.counter_focus {
                        eval_team_opt(&after.team)
                    } else {
                        (score, cur_wr, fut_wr)
                    };
                    let mut seq = vec![act];
                    seq.extend(fin);
                    push_scored!(
                        seq,
                        after,
                        score,
                        cur_wr,
                        fut_wr,
                        format!(
                            "Fuse slot {from} ({}) into slot {into} ({})",
                            run.team[from].looks.join("+"),
                            run.team[into].looks.join("+")
                        )
                    );
                }
            }
            if opts.allow_stack && stack(c, &run.team[into], &run.team[from]).is_ok() {
                let act = Action::Stack { from, into };
                if let Some(after) = apply_seq(c, tower, run, std::slice::from_ref(&act)) {
                    push_eval!(
                        vec![act],
                        after,
                        format!(
                            "Stack slot {from} ({}) onto slot {into} ({})",
                            run.team[from].looks.join("+"),
                            run.team[into].looks.join("+")
                        )
                    );
                }
            }
        }
    }

    // 3. Sell weakest to open space (or reach buy gold) when team is full or almost affordable
    if allow_sell_buy && !run.team.is_empty() {
        let need_space = run.team.len() >= c.team_size && run.gold >= c.cost;
        let need_gold = run.gold < c.cost && run.gold + c.sell >= c.cost && run.team.len() >= 2;
        if need_space || need_gold {
            let mut order: Vec<usize> = (0..run.team.len()).collect();
            order.sort_by_key(|&i| {
                let u = &run.team[i];
                let on_way = way.is_some_and(|w| w.unit_is_on_way(u)) as usize;
                (u.nodes.len(), on_way, u.p + u.hp)
            });
            for &sell_idx in order.iter().take(1) {
                let sell_act = Action::Sell { unit: sell_idx };
                if let Some(after_sell) = apply_seq(c, tower, run, std::slice::from_ref(&sell_act)) {
                    for (offer, slot) in after_sell.offers.iter().enumerate() {
                        let Some(o) = slot else { continue };
                        let buy = Action::Buy {
                            offer,
                            place: after_sell.team.len(),
                        };
                        if let Some(after_buy) = apply_seq(c, tower, &after_sell, std::slice::from_ref(&buy)) {
                            push_eval!(
                                vec![sell_act.clone(), buy],
                                after_buy,
                                format!(
                                    "Sell {} to Buy {}",
                                    run.team[sell_idx].looks.join("+"),
                                    o.unit.looks[0]
                                )
                            );
                        }
                    }
                }
            }
        }
    }

    cands
}

/// Careful bot: 1-step greedy over sampled macro-actions + quick positioning/building pass (targets F7–9).
fn plan_floor_careful(
    c: &Content,
    tower: &Tower,
    start: &Run,
    way: Option<Way>,
    strategy: Strategy,
    rng: &mut Rng,
    explain: bool,
) -> Vec<(Action, String)> {
    let mut run = start.clone();
    let mut out: Vec<(Action, String)> = Vec::new();
    let future_opps = sample_future_opps(tower, run.floor, 2, rng);
    let eval_seed = mix(rng.draw(), run.floor as u32);
    let (m_cur, m_fut) = (6, 4);

    let mut rerolls = 0;
    for _step in 0..8 {
        let (base_sc, base_cw, base_fw) = eval_board(
            c,
            &run.team,
            &run.opponent.team,
            &future_opps,
            eval_seed,
            m_cur,
            m_fut,
            way,
            strategy,
            run.floor,
        );
        let cands = generate_macro_candidates(
            c,
            tower,
            &run,
            &future_opps,
            eval_seed,
            m_cur,
            m_fut,
            way,
            strategy,
            false,
            true,
        );
        let best = cands
            .into_iter()
            .max_by(|a, b| a.score.total_cmp(&b.score));

        if let Some(b) = best
            && (b.score > base_sc + 0.01 || (run.team.len() < 2 && run.gold >= c.cost))
        {
            // Should Careful reroll instead if gain is tiny and it has spare gold?
            if b.score < base_sc + 0.035
                && run.gold >= c.cost + c.reroll
                && rerolls < 1
                && run.team.len() >= 2
            {
                if let Some(next) = apply_seq(c, tower, &run, &[Action::Reroll]) {
                    run = next;
                    rerolls += 1;
                    out.push((
                        Action::Reroll,
                        if explain {
                            format!("reroll: best buy gain too small ({:.2} -> {:.2})", base_sc, b.score)
                        } else {
                            String::new()
                        },
                    ));
                    continue;
                }
            }
            let reason = if explain {
                format!(
                    "{} | score {:.2}->{:.2} (cur {:.0}%->{:.0}%, next {:.0}%->{:.0}%)",
                    b.label,
                    base_sc,
                    b.score,
                    base_cw * 100.0,
                    b.cur_wr * 100.0,
                    base_fw * 100.0,
                    b.fut_wr * 100.0
                )
            } else {
                String::new()
            };
            for (i, act) in b.actions.into_iter().enumerate() {
                out.push((act, if i == 0 { reason.clone() } else { "fusion follow-up".into() }));
            }
            run = b.after;
            continue;
        }

        if run.gold >= c.cost + c.reroll && rerolls < 2 {
            if let Some(next) = apply_seq(c, tower, &run, &[Action::Reroll]) {
                run = next;
                rerolls += 1;
                out.push((Action::Reroll, "reroll looking for upgrade".into()));
                continue;
            }
        }
        break;
    }

    // Quick frontliner reorder check
    if run.team.len() >= 2 {
        let (mut best_sc, _, _) = eval_board(
            c,
            &run.team,
            &run.opponent.team,
            &future_opps,
            eval_seed,
            m_cur,
            m_fut,
            way,
            strategy,
            run.floor,
        );
        let mut best_act = None;
        for i in 1..run.team.len() {
            let act = Action::Reorder { from: i, to: 0 };
            if let Some(next) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                let (sc, _, _) = eval_board(
                    c,
                    &next.team,
                    &run.opponent.team,
                    &future_opps,
                    eval_seed,
                    m_cur,
                    m_fut,
                    way,
                    strategy,
                    run.floor,
                );
                if sc > best_sc + 0.02 {
                    best_sc = sc;
                    best_act = Some((act, next));
                }
            }
        }
        if let Some((act, next)) = best_act {
            run = next;
            out.push((act, format!("reorder frontliner (score {:.2})", best_sc)));
        }
    }

    // Light MoveAbility check on fused units (1 pass, up to 4 moves each)
    for unit_idx in 0..run.team.len() {
        if run.team[unit_idx].nodes.len() < 2 {
            continue;
        }
        let (mut best_sc, _, _) = eval_board(
            c,
            &run.team,
            &run.opponent.team,
            &future_opps,
            eval_seed,
            m_cur,
            m_fut,
            way,
            strategy,
            run.floor,
        );
        let moves = sane_move_actions(c, &run.team[unit_idx], unit_idx);
        let mut best_mv = None;
        for mv in moves.into_iter().take(4) {
            if let Some(next) = apply_seq(c, tower, &run, std::slice::from_ref(&mv)) {
                let (sc, _, _) = eval_board(
                    c,
                    &next.team,
                    &run.opponent.team,
                    &future_opps,
                    eval_seed,
                    m_cur,
                    m_fut,
                    way,
                    strategy,
                    run.floor,
                );
                if sc > best_sc + 0.02 {
                    best_sc = sc;
                    best_mv = Some((mv, next));
                }
            }
        }
        if let Some((mv, next)) = best_mv {
            run = next;
            out.push((mv, format!("move ability on slot {unit_idx} (score {:.2})", best_sc)));
        }
    }

    out.push((Action::StartFight, "start fight".into()));
    out
}

/// Estimate expected value of rerolling using R hypothetical rolls from the content pool (never peeking run.rng!).
fn estimate_reroll_ev(
    c: &Content,
    tower: &Tower,
    run: &Run,
    future_opps: &[&[Unit]],
    eval_seed: u32,
    way: Option<Way>,
    strategy: Strategy,
    rng: &mut Rng,
) -> f64 {
    if run.gold < c.reroll + c.cost {
        return -1.0;
    }
    let pool: Vec<&Hero> = c
        .heroes
        .iter()
        .filter(|h| h.tier <= c.tier(run.floor))
        .collect();
    let samples = 3;
    let mut sum = 0.0;
    let (base_sc, _, _) = eval_board(
        c,
        &run.team,
        &run.opponent.team,
        future_opps,
        eval_seed,
        6,
        6,
        way,
        strategy,
        run.floor,
    );
    for s in 0..samples {
        let mut hyp = run.clone();
        hyp.gold -= c.reroll;
        let mut next_id = 900_000 + s as u32 * 100;
        for slot in &mut hyp.offers {
            if slot.as_ref().is_some_and(|o| o.frozen) {
                continue;
            }
            let h = pool[rng.index(pool.len())];
            next_id += 1;
            *slot = Some(Offer {
                unit: make(c, next_id, h),
                frozen: false,
            });
        }
        let cands = generate_macro_candidates(
            c,
            tower,
            &hyp,
            future_opps,
            eval_seed,
            6,
            6,
            way,
            strategy,
            false,
            false,
        );
        let best_sc = cands
            .into_iter()
            .map(|x| x.score)
            .fold(base_sc, f64::max);
        sum += best_sc;
    }
    // Small gold-cost penalty for spending 1 gold on reroll.
    sum / samples as f64 - 0.015
}

/// Skilled bot: 2-ply beam search over shop gold, honest reroll EV, freezing, full building & positioning.
fn plan_floor_skilled(
    c: &Content,
    tower: &Tower,
    start: &Run,
    way: Option<Way>,
    strategy: Strategy,
    rng: &mut Rng,
    explain: bool,
) -> Vec<(Action, String)> {
    let mut run = start.clone();
    let mut out: Vec<(Action, String)> = Vec::new();
    let future_opps = sample_future_opps(tower, run.floor, 5, rng);
    let eval_seed = mix(rng.draw(), run.floor as u32 ^ 0x4242);
    let (m_cur, m_fut) = (10, 10);

    let mut rerolls = 0;
    for _step in 0..12 {
        let (base_sc, base_cw, base_fw) = eval_board(
            c,
            &run.team,
            &run.opponent.team,
            &future_opps,
            eval_seed,
            m_cur,
            m_fut,
            way,
            strategy,
            run.floor,
        );
        let mut cands = generate_macro_candidates(
            c,
            tower,
            &run,
            &future_opps,
            eval_seed,
            m_cur,
            m_fut,
            way,
            strategy,
            true,
            true,
        );
        cands.sort_by(|a, b| b.score.total_cmp(&a.score));

        // 2-ply beam lookahead on top-3 candidates when we can afford another step!
        let mut best_cand: Option<MacroCandidate> = None;
        let beam_n = cands.len().min(3);
        for cand in cands.into_iter().take(beam_n) {
            let mut look_sc = cand.score;
            if cand.after.gold >= c.cost {
                let next_cands = generate_macro_candidates(
                    c,
                    tower,
                    &cand.after,
                    &future_opps,
                    eval_seed,
                    6,
                    6,
                    way,
                    strategy,
                    false,
                    false,
                );
                if let Some(best2) = next_cands.into_iter().max_by(|a, b| a.score.total_cmp(&b.score)) {
                    look_sc = look_sc.max(best2.score);
                }
            }
            if best_cand.as_ref().is_none_or(|b| look_sc > b.score) {
                best_cand = Some(MacroCandidate {
                    score: look_sc,
                    ..cand
                });
            }
        }

        // Check honest reroll EV if we have gold to reroll and buy.
        let best_buy_sc = best_cand.as_ref().map_or(base_sc, |b| b.score);
        let committed_no_on_way = matches!(strategy, Strategy::Committed(w) if !run.offers.iter().flatten().any(|o| w.unit_is_on_way(&o.unit)));
        if run.gold >= c.cost + c.reroll && rerolls < 3 {
            let should_check_reroll =
                best_buy_sc < base_sc + 0.05 || committed_no_on_way || best_cand.is_none();
            if should_check_reroll {
                let reroll_ev = estimate_reroll_ev(
                    c,
                    tower,
                    &run,
                    &future_opps,
                    eval_seed,
                    way,
                    strategy,
                    rng,
                );
                let bonus = if committed_no_on_way { 0.03 } else { 0.0 };
                if reroll_ev + bonus > best_buy_sc + 0.008 {
                    if let Some(next) = apply_seq(c, tower, &run, &[Action::Reroll]) {
                        run = next;
                        rerolls += 1;
                        out.push((
                            Action::Reroll,
                            if explain {
                                format!(
                                    "reroll: EV {:.2} > best buy {:.2}{}",
                                    reroll_ev + bonus,
                                    best_buy_sc,
                                    if committed_no_on_way { " (seeking way piece)" } else { "" }
                                )
                            } else {
                                String::new()
                            },
                        ));
                        continue;
                    }
                }
            }
        }

        if let Some(b) = best_cand
            && (b.score > base_sc + 0.005 || (run.team.len() < 2 && run.gold >= c.cost))
        {
            let reason = if explain {
                format!(
                    "{} | score {:.2}->{:.2} (cur {:.0}%->{:.0}%, next {:.0}%->{:.0}%{})",
                    b.label,
                    base_sc,
                    b.score,
                    base_cw * 100.0,
                    b.cur_wr * 100.0,
                    base_fw * 100.0,
                    b.fut_wr * 100.0,
                    way.map(|w| format!(", way {}", w.name())).unwrap_or_default()
                )
            } else {
                String::new()
            };
            for (i, act) in b.actions.into_iter().enumerate() {
                out.push((act, if i == 0 { reason.clone() } else { "fusion follow-up".into() }));
            }
            run = b.after;
            continue;
        }
        break;
    }

    // Freeze high-value remaining offers for next floor (synergy / stack / eligible fusion)
    for (offer, slot) in run.offers.clone().iter().enumerate() {
        let Some(o) = slot else { continue };
        if o.frozen {
            continue;
        }
        let stacks_existing = run.team.iter().any(|u| stack(c, u, &o.unit).is_ok());
        let strong_way = way.is_some_and(|w| w.unit_affinity(&o.unit) >= 2.0);
        if stacks_existing || strong_way {
            let act = Action::Freeze { offer };
            if let Some(next) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                run = next;
                out.push((
                    act,
                    if explain {
                        format!(
                            "freeze {} for next floor ({})",
                            o.unit.looks[0],
                            if stacks_existing { "stack match" } else { "way keystone" }
                        )
                    } else {
                        String::new()
                    },
                ));
            }
        }
    }

    // Coordinate ascent on MoveAbility for all fused units (up to 2 passes)
    for _pass in 0..2 {
        let mut improved = false;
        for unit_idx in 0..run.team.len() {
            if run.team[unit_idx].nodes.len() < 2 {
                continue;
            }
            let (mut best_sc, _, _) = eval_board(
                c,
                &run.team,
                &run.opponent.team,
                &future_opps,
                eval_seed,
                m_cur,
                m_fut,
                way,
                strategy,
                run.floor,
            );
            let moves = sane_move_actions(c, &run.team[unit_idx], unit_idx);
            let mut best_mv = None;
            for mv in moves.into_iter().take(12) {
                if let Some(next) = apply_seq(c, tower, &run, std::slice::from_ref(&mv)) {
                    let (sc, _, _) = eval_board(
                        c,
                        &next.team,
                        &run.opponent.team,
                        &future_opps,
                        eval_seed,
                        m_cur,
                        m_fut,
                        way,
                        strategy,
                        run.floor,
                    );
                    if sc > best_sc + 0.012 {
                        best_sc = sc;
                        best_mv = Some((mv, next));
                    }
                }
            }
            if let Some((mv, next)) = best_mv {
                run = next;
                improved = true;
                out.push((
                    mv,
                    if explain {
                        format!("rewire fused unit at slot {unit_idx} (score {:.2})", best_sc)
                    } else {
                        String::new()
                    },
                ));
            }
        }
        if !improved {
            break;
        }
    }

    // Coordinate ascent on row ordering (Reorder: leader selection + adjacent swaps)
    if run.team.len() >= 2 {
        for _pass in 0..2 {
            let (mut best_sc, _, _) = eval_board(
                c,
                &run.team,
                &run.opponent.team,
                &future_opps,
                eval_seed,
                m_cur,
                m_fut,
                way,
                strategy,
                run.floor,
            );
            let mut best_ord = None;
            let mut tries = Vec::new();
            for i in 1..run.team.len() {
                tries.push(Action::Reorder { from: i, to: 0 });
            }
            for i in 0..run.team.len().saturating_sub(1) {
                tries.push(Action::Reorder { from: i, to: i + 1 });
            }
            for act in tries {
                if let Some(next) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                    let (sc, _, _) = eval_board(
                        c,
                        &next.team,
                        &run.opponent.team,
                        &future_opps,
                        eval_seed,
                        m_cur,
                        m_fut,
                        way,
                        strategy,
                        run.floor,
                    );
                    if sc > best_sc + 0.012 {
                        best_sc = sc;
                        best_ord = Some((act, next));
                    }
                }
            }
            if let Some((act, next)) = best_ord {
                run = next;
                out.push((
                    act,
                    if explain {
                        format!("reorder row (score {:.2})", best_sc)
                    } else {
                        String::new()
                    },
                ));
            } else {
                break;
            }
        }
    }

    out.push((Action::StartFight, "start fight".into()));
    out
}

/// Parallel map helper using `std::thread::scope` (zero external deps, deterministic output order).
pub fn parallel_map<T, R, F>(items: &[T], threads: usize, f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    let n = items.len();
    if n == 0 {
        return vec![];
    }
    let t = threads.max(1).min(n);
    if t == 1 {
        return items.iter().map(f).collect();
    }
    let chunk = n.div_ceil(t);
    let mut results: Vec<Vec<R>> = Vec::with_capacity(t);
    std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(t);
        for part in items.chunks(chunk) {
            let f_ref = &f;
            handles.push(s.spawn(move || part.iter().map(f_ref).collect::<Vec<R>>()));
        }
        for h in handles {
            results.push(h.join().expect("worker thread panicked"));
        }
    });
    results.into_iter().flatten().collect()
}

/// Collect a deduplicated, survivor-weighted tower from finished bot runs.
fn build_tower_from_traces(
    c: &Content,
    fallback: &Tower,
    traces: &[RunTrace],
    max_per_floor: usize,
    min_reach_for_mid: usize,
) -> Tower {
    let mut floors: Vec<Vec<Opponent>> = vec![vec![]; c.floors];
    let mut seen: Vec<BTreeSet<String>> = vec![BTreeSet::new(); c.floors];

    // Two passes: first runs that reached >= min_reach_for_mid (quality ghosts), then remaining.
    for high_only in [true, false] {
        for tr in traces {
            let reached = tr.run.floor;
            let is_high = reached >= min_reach_for_mid || tr.run.won;
            if is_high != high_only {
                continue;
            }
            for rec in &tr.floors {
                if rec.floor == 0 || rec.floor > c.floors || rec.team.is_empty() {
                    continue;
                }
                let fi = rec.floor - 1;
                if floors[fi].len() >= max_per_floor {
                    continue;
                }
                // On mid/late floors prefer teams from runs that did not die immediately.
                if !high_only && rec.floor >= 3 && floors[fi].len() >= 25 {
                    continue;
                }
                let sig = team_signature(&rec.team);
                if !seen[fi].insert(sig) {
                    continue;
                }
                let strat = format!(
                    "{}:{}",
                    tr.skill.name(),
                    tr.chosen_way
                        .map(|w| w.name().to_ascii_lowercase())
                        .unwrap_or_else(|| "free".into())
                );
                floors[fi].push(Opponent {
                    team: rec.team.clone(),
                    origin: Origin {
                        strategy: strat,
                        wins: rec.shop_start.wins,
                        losses: rec.shop_start.losses,
                    },
                });
            }
        }
    }

    for fi in 0..c.floors {
        if floors[fi].is_empty() {
            floors[fi] = fallback.floors[fi.min(fallback.floors.len() - 1)].clone();
        }
    }
    Tower { floors }
}

#[derive(Clone, Debug)]
pub struct TowerGenStats {
    pub generation: usize,
    pub runs: usize,
    pub clear_rate: f64,
    pub mean_floor: f64,
    pub ghosts_per_floor: Vec<usize>,
}

/// Grow a 3-generation realistic tower (Gen 0 bootstrap -> Gen 1 -> Gen 2 skill-mixed pool).
pub fn grow_tower(
    c: &Content,
    seed: u32,
    threads: usize,
    scale: f64,
) -> (Tower, Vec<TowerGenStats>) {
    let sc = |n: usize| ((n as f64 * scale).round() as usize).max(8);
    let mut stats = Vec::new();

    // Gen 0: cold-start bootstrap in 5 sliding waves of Careful runs so early pools aren't garbage.
    let mut t0 = Tower::placeholder(c);
    let g0_total = sc(100);
    let waves = 5usize;
    let per_wave = (g0_total / waves).max(4);
    let mut g0_traces = Vec::with_capacity(g0_total);
    for w in 0..waves {
        let jobs: Vec<u32> = (0..per_wave)
            .map(|i| mix(seed, 10_000 + (w * per_wave + i) as u32))
            .collect();
        let cfg = BotConfig::new(Skill::Careful, Strategy::FreePlay);
        let wave_tr = parallel_map(&jobs, threads, |&s| play_run(c, &t0, s, cfg));
        g0_traces.extend(wave_tr);
        t0 = build_tower_from_traces(c, &t0, &g0_traces, 120, 4);
    }
    stats.push(summarize_gen(0, &g0_traces, &t0));

    // Gen 1: 200 Careful + 200 Skilled vs Gen 0 (interleaved so 200-ghost cap preserves 50/50 mix)
    let g1_cf = sc(200);
    let g1_sk = sc(200);
    let mut g1_jobs: Vec<(u32, BotConfig)> = Vec::with_capacity(g1_cf + g1_sk);
    for i in 0..g1_cf.max(g1_sk) {
        if i < g1_sk {
            let strat = if i % 2 == 0 {
                Strategy::FreePlay
            } else {
                Strategy::Committed(Way::ALL[i % Way::ALL.len()])
            };
            g1_jobs.push((mix(seed, 30_000 + i as u32), BotConfig::new(Skill::Skilled, strat)));
        }
        if i < g1_cf {
            g1_jobs.push((
                mix(seed, 20_000 + i as u32),
                BotConfig::new(Skill::Careful, Strategy::FreePlay),
            ));
        }
    }
    let g1_traces = parallel_map(&g1_jobs, threads, |&(s, cfg)| play_run(c, &t0, s, cfg));
    let t1 = build_tower_from_traces(c, &t0, &g1_traces, 200, 6);
    stats.push(summarize_gen(1, &g1_traces, &t1));

    // Gen 2: Realistic skill-mixed pool (~14% Careless, ~29% Careful, ~57% Skilled including all 7 ways),
    // strictly interleaved in ratio 1:2:4 so the 200-ghost cap preserves the exact mix at any scale.
    let g2_blocks = sc(100);
    let mut g2_jobs: Vec<(u32, BotConfig)> = Vec::with_capacity(g2_blocks * 7);
    for b in 0..g2_blocks {
        for k in 0..4 {
            let i = b * 4 + k;
            let strat = if i % 3 != 0 {
                Strategy::FreePlay
            } else {
                Strategy::Committed(Way::ALL[i % Way::ALL.len()])
            };
            g2_jobs.push((mix(seed, 60_000 + i as u32), BotConfig::new(Skill::Skilled, strat)));
        }
        for k in 0..2 {
            let i = b * 2 + k;
            g2_jobs.push((
                mix(seed, 50_000 + i as u32),
                BotConfig::new(Skill::Careful, Strategy::FreePlay),
            ));
        }
        g2_jobs.push((
            mix(seed, 40_000 + b as u32),
            BotConfig::new(Skill::Careless, Strategy::FreePlay),
        ));
    }
    let g2_traces = parallel_map(&g2_jobs, threads, |&(s, cfg)| play_run(c, &t1, s, cfg));
    let t2 = build_tower_from_traces(c, &t1, &g2_traces, 200, 6);
    stats.push(summarize_gen(2, &g2_traces, &t2));

    (t2, stats)
}

fn summarize_gen(generation: usize, traces: &[RunTrace], tower: &Tower) -> TowerGenStats {
    let runs = traces.len();
    let wins = traces.iter().filter(|t| t.run.won).count();
    let mean_floor = traces.iter().map(|t| t.run.floor as f64).sum::<f64>() / runs.max(1) as f64;
    let ghosts_per_floor = tower.floors.iter().map(|f| f.len()).collect();
    TowerGenStats {
        generation,
        runs,
        clear_rate: wins as f64 / runs.max(1) as f64,
        mean_floor,
        ghosts_per_floor,
    }
}

/// Compute on-way node-fire share from a full fight event log (guards against archetype laundering).
pub fn way_node_fire_share(fight: &Fight, way: Way) -> (u32, u32) {
    let mut on = 0u32;
    let mut tot = 0u32;
    for e in &fight.events {
        if let EventKind::Node {
            unit,
            ability,
            fizzle,
            ..
        } = &e.kind
            && unit.starts_with('A')
            && !*fizzle
        {
            tot += 1;
            let trig_on = fight
                .units
                .iter()
                .find(|u| &u.id == unit)
                .and_then(|u| u.trigger)
                .is_some_and(|t| way.is_core_trigger(t));
            if way.is_core_ability(*ability) || trig_on {
                on += 1;
            }
        }
    }
    (on, tot)
}

/// Compute per-hero active trigger/ability stats in a single fight for side A (guards against dead/fodder parts).
pub fn side_a_hero_activity(fight: &Fight, team: &[Unit]) -> BTreeMap<String, (u32, u32)> {
    // hero_name -> (triggers_or_nonzero_nodes, appearances)
    let mut out: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for (idx, u) in team.iter().enumerate() {
        let uid = format!("A{}", idx + 1);
        let mut active_hits = 0u32;
        for e in &fight.events {
            if let EventKind::Node {
                unit,
                fizzle,
                targets,
                ..
            } = &e.kind
                && unit == &uid
                && !*fizzle
                && !targets.is_empty()
            {
                // Ensure the effect wasn't a 0-heal no-op
                let nonzero = targets.iter().any(|ef| match ef.effect {
                    Change::Heal { heal } => heal > 0,
                    Change::Damage { damage, .. } => damage > 0,
                    Change::Shield { shield } => shield > 0,
                    Change::Vitality { vitality } => vitality > 0,
                    Change::Strength { strength } => strength > 0,
                    Change::Plague { plague } => plague > 0,
                    Change::Bomb { bomb } => bomb > 0,
                    Change::Expose { expose } => expose > 0,
                    Change::Summon { summon, .. } => summon > 0,
                });
                if nonzero {
                    active_hits += 1;
                }
            }
        }
        for name in &u.looks {
            let entry = out.entry(name.clone()).or_insert((0, 0));
            entry.0 += u32::from(active_hits > 0);
            entry.1 += 1;
        }
    }
    out
}

/// Adversarial / degenerate player archetypes for breaking the balance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Degenerate {
    /// Pure 1-unit giant: fuses and stacks everything into slot 0, sells extra bodies once maxed.
    OneGiant,
    /// Giant + warm bodies: stacks & fuses into slot 0 aggressively, keeps spare bodies on board.
    GiantStackSpam,
    /// Maximizes raw P+HP only; never reads abilities, triggers, or fights.
    StatsOnly,
    /// Skilled player forbidden from ever fusing.
    NeverFuse,
    /// Skilled player forbidden from ever stacking.
    NeverStack,
    /// Always buys/stacks/fuses a specific hero pair (indices into `c.heroes`) whenever offered.
    OnePair(usize, usize),
    /// Copies the visible enemy's heroes/abilities/triggers and order.
    CopyEnemy,
    /// Skilled player who heavily counter-builds & counter-orders against the visible enemy.
    CounterVisible,
    /// Skilled player who completely ignores the visible enemy (evaluates only vs unknown ghosts).
    BlindSkilled,
    /// Boring mono-trigger spam: forces Battle Start units (Keeper/Cursed/Gaffer/Coach).
    StartSpam,
}
impl Degenerate {
    pub fn label(self, c: &Content) -> String {
        match self {
            Self::OneGiant => "one-giant (pure)".into(),
            Self::GiantStackSpam => "giant+stack-spam".into(),
            Self::StatsOnly => "stats-only".into(),
            Self::NeverFuse => "never-fuse".into(),
            Self::NeverStack => "never-stack".into(),
            Self::OnePair(a, b) => format!("pair:{}+{}", c.heroes[a].name, c.heroes[b].name),
            Self::CopyEnemy => "copy-enemy".into(),
            Self::CounterVisible => "counter-visible".into(),
            Self::BlindSkilled => "blind-skilled".into(),
            Self::StartSpam => "start-spam".into(),
        }
    }
}

/// Play a full legal run using a degenerate/adversarial bot (strictly via `Run::act`).
pub fn play_degenerate_run(
    c: &Content,
    tower: &Tower,
    seed: u32,
    kind: Degenerate,
    fast_screen: bool,
) -> RunTrace {
    let mut run = Run::new(c, tower, seed);
    let mut bot_rng = Rng(mix(seed, 0xdead_b071));
    let mut floors = Vec::with_capacity(c.floors);
    let mut actions = Vec::new();

    while !run.over {
        let floor = run.floor;
        let shop_start = run.clone();
        let floor_actions = match kind {
            Degenerate::OneGiant => plan_floor_giant(c, tower, &run, &mut bot_rng, true),
            Degenerate::GiantStackSpam => plan_floor_giant(c, tower, &run, &mut bot_rng, false),
            Degenerate::StatsOnly => plan_floor_stats_only(c, tower, &run),
            Degenerate::NeverFuse => plan_floor_skilled_opts(
                c,
                tower,
                &run,
                None,
                Strategy::FreePlay,
                &mut bot_rng,
                SkilledOpts {
                    allow_fuse: false,
                    ..SkilledOpts::default()
                },
                fast_screen,
            ),
            Degenerate::NeverStack => plan_floor_skilled_opts(
                c,
                tower,
                &run,
                None,
                Strategy::FreePlay,
                &mut bot_rng,
                SkilledOpts {
                    allow_stack: false,
                    ..SkilledOpts::default()
                },
                fast_screen,
            ),
            Degenerate::OnePair(a, b) => plan_floor_skilled_opts(
                c,
                tower,
                &run,
                None,
                Strategy::FreePlay,
                &mut bot_rng,
                SkilledOpts {
                    force_pair: Some((a, b)),
                    ..SkilledOpts::default()
                },
                fast_screen,
            ),
            Degenerate::CopyEnemy => plan_floor_copy_enemy(c, tower, &run),
            Degenerate::CounterVisible => plan_floor_skilled_opts(
                c,
                tower,
                &run,
                None,
                Strategy::FreePlay,
                &mut bot_rng,
                SkilledOpts {
                    counter_focus: true,
                    ..SkilledOpts::default()
                },
                fast_screen,
            ),
            Degenerate::BlindSkilled => plan_floor_skilled_opts(
                c,
                tower,
                &run,
                None,
                Strategy::FreePlay,
                &mut bot_rng,
                SkilledOpts {
                    see_enemy: false,
                    ..SkilledOpts::default()
                },
                fast_screen,
            ),
            Degenerate::StartSpam => plan_floor_start_spam(c, tower, &run, &mut bot_rng),
        };

        for act in floor_actions {
            actions.push(act.clone());
            let res = run
                .act(c, tower, act)
                .expect("degenerate bot only emits legal actions");
            if let Some(f) = res {
                floors.push(FloorRecord {
                    floor,
                    shop_start: shop_start.clone(),
                    team: run.team.clone(),
                    opponent: shop_start.opponent.clone(),
                    fight: f,
                    bought_heroes: vec![],
                    passed_heroes: vec![],
                    stacked_heroes: vec![],
                    on_way_buys: 0,
                    total_buys: 0,
                });
                break;
            }
        }
    }

    RunTrace {
        seed,
        skill: Skill::Skilled,
        strategy: Strategy::FreePlay,
        chosen_way: None,
        run,
        floors,
        decisions: vec![],
        actions,
    }
}

fn step_act(c: &Content, tower: &Tower, r: &mut Run, out: &mut Vec<Action>, a: Action) -> bool {
    if r.act_with_log(c, tower, a.clone(), Log::Result).is_ok() {
        out.push(a);
        true
    } else {
        false
    }
}

/// One giant (pure_one = true) or giant + stack-spam with spare bodies (pure_one = false).
fn plan_floor_giant(
    c: &Content,
    tower: &Tower,
    start: &Run,
    rng: &mut Rng,
    pure_one: bool,
) -> Vec<Action> {
    let mut run = start.clone();
    let mut out = Vec::new();
    let future_opps = sample_future_opps(tower, run.floor, 3, rng);
    let eval_seed = mix(rng.draw(), run.floor as u32 ^ 0x9999);

    // 1. Fuse any eligible board unit into slot 0 immediately (pick best trigger + layout).
    for _ in 0..4 {
        let mut fused = false;
        if !run.team.is_empty() && run.team[0].nodes.len() < c.max_abilities {
            for from in 1..run.team.len() {
                if can_fuse(c, &run.team[0], &run.team[from]) {
                    let act = Action::Fuse { from, into: 0 };
                    if let Some(open) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                        let (fin, after, _, _, _) = best_fusion_finish(
                            c,
                            tower,
                            &open,
                            &future_opps,
                            eval_seed,
                            6,
                            4,
                            None,
                            Strategy::FreePlay,
                            true,
                        );
                        out.push(act);
                        out.extend(fin);
                        run = after;
                        fused = true;
                        break;
                    }
                }
            }
        }
        if !fused {
            break;
        }
    }

    // 2. Stack any stackable board units onto slot 0.
    for _ in 0..4 {
        let mut stacked = false;
        if !run.team.is_empty() {
            for from in 1..run.team.len() {
                if stack(c, &run.team[0], &run.team[from]).is_ok() {
                    if step_act(c, tower, &mut run, &mut out, Action::Stack { from, into: 0 }) {
                        stacked = true;
                        break;
                    }
                }
            }
        }
        if !stacked {
            break;
        }
    }

    // 3. In pure-one mode, once slot 0 is at max_abilities, sell any leftover side units for roll/stack gold!
    if pure_one && !run.team.is_empty() && run.team[0].nodes.len() >= c.max_abilities {
        while run.team.len() > 1 {
            let last_u = run.team.len() - 1;
            if !step_act(c, tower, &mut run, &mut out, Action::Sell { unit: last_u }) {
                break;
            }
        }
    }

    // 4. Shop loop: prioritize BuyAndStack onto slot 0, then BuyAndFuse/Buy-to-fuse into slot 0, else reroll for stacks!
    let mut rerolls = 0;
    for _ in 0..16 {
        if run.team.is_empty() {
            let best_o = run
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, o)| o.as_ref().map(|x| (i, x)))
                .max_by_key(|(_, o)| {
                    let u = &o.unit;
                    let front_bonus = matches!(u.trigger, Trigger::Strike | Trigger::Taken) as u32 * 3;
                    u.p + u.hp + front_bonus
                })
                .map(|(i, _)| i);
            if let Some(offer) = best_o
                && run.gold >= c.cost
            {
                step_act(c, tower, &mut run, &mut out, Action::Buy { offer, place: 0 });
                continue;
            }
            break;
        }

        if run.gold >= c.cost {
            let stack_o = run
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, o)| o.as_ref().map(|x| (i, x)))
                .filter(|(_, o)| stack(c, &run.team[0], &o.unit).is_ok())
                .max_by_key(|(_, o)| o.unit.nodes[0].level)
                .map(|(i, _)| i);
            if let Some(offer) = stack_o {
                step_act(c, tower, &mut run, &mut out, Action::BuyAndStack { offer, into: 0 });
                continue;
            }

            let fuse_o = run
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, o)| o.as_ref().map(|x| (i, x)))
                .filter(|(_, o)| can_fuse(c, &run.team[0], &o.unit))
                .max_by_key(|(_, o)| o.unit.p + o.unit.hp)
                .map(|(i, _)| i);
            if let Some(offer) = fuse_o {
                let act = Action::BuyAndFuse { offer, into: 0 };
                if let Some(open) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                    let (fin, after, _, _, _) = best_fusion_finish(
                        c,
                        tower,
                        &open,
                        &future_opps,
                        eval_seed,
                        6,
                        4,
                        None,
                        Strategy::FreePlay,
                        true,
                    );
                    out.push(act);
                    out.extend(fin);
                    run = after;
                    continue;
                }
            }

            let need_abilities = run.team[0].nodes.len() < c.max_abilities;
            let waiting_partners = run.team.len().saturating_sub(1);
            let want_partner = need_abilities
                && run.team.len() < c.team_size
                && (!pure_one || waiting_partners < (c.max_abilities - run.team[0].nodes.len()));
            if want_partner {
                let used_colors: BTreeSet<Colour> = run
                    .team
                    .iter()
                    .flat_map(|u| u.nodes.iter().map(|n| c.abilities[&n.ability].colour))
                    .collect();
                let partner_o = run
                    .offers
                    .iter()
                    .enumerate()
                    .filter_map(|(i, o)| o.as_ref().map(|x| (i, x)))
                    .filter(|(_, o)| !used_colors.contains(&c.abilities[&o.unit.nodes[0].ability].colour))
                    .max_by_key(|(_, o)| o.unit.p + o.unit.hp)
                    .map(|(i, _)| i);
                if let Some(offer) = partner_o {
                    let place = run.team.len();
                    step_act(c, tower, &mut run, &mut out, Action::Buy { offer, place });
                    continue;
                }
            }

            if run.gold >= c.cost + c.reroll && rerolls < 5 {
                if step_act(c, tower, &mut run, &mut out, Action::Reroll) {
                    rerolls += 1;
                    continue;
                }
            }

            if !pure_one && run.team.len() < c.team_size {
                let any_o = run
                    .offers
                    .iter()
                    .enumerate()
                    .filter_map(|(i, o)| o.as_ref().map(|x| (i, x)))
                    .max_by_key(|(_, o)| o.unit.p + o.unit.hp)
                    .map(|(i, _)| i);
                if let Some(offer) = any_o {
                    let place = run.team.len();
                    step_act(c, tower, &mut run, &mut out, Action::Buy { offer, place });
                    continue;
                }
            }
        }
        break;
    }

    if !run.team.is_empty() {
        for (offer, slot) in run.offers.clone().iter().enumerate() {
            if let Some(o) = slot
                && !o.frozen
                && stack(c, &run.team[0], &o.unit).is_ok()
            {
                step_act(c, tower, &mut run, &mut out, Action::Freeze { offer });
            }
        }
    }

    if !run.team.is_empty() && run.team[0].nodes.len() >= 2 {
        let (mut best_sc, _, _) = eval_board(
            c,
            &run.team,
            &run.opponent.team,
            &future_opps,
            eval_seed,
            6,
            4,
            None,
            Strategy::FreePlay,
            run.floor,
        );
        let mut best_mv = None;
        for mv in sane_move_actions(c, &run.team[0], 0).into_iter().take(10) {
            if let Some(next) = apply_seq(c, tower, &run, std::slice::from_ref(&mv)) {
                let (sc, _, _) = eval_board(
                    c,
                    &next.team,
                    &run.opponent.team,
                    &future_opps,
                    eval_seed,
                    6,
                    4,
                    None,
                    Strategy::FreePlay,
                    run.floor,
                );
                if sc > best_sc + 0.01 {
                    best_sc = sc;
                    best_mv = Some(mv);
                }
            }
        }
        if let Some(mv) = best_mv {
            out.push(mv);
        }
    }

    out.push(Action::StartFight);
    out
}

/// Stats-only player: maximizes total team P+HP, ignores abilities/triggers/fights completely.
fn plan_floor_stats_only(c: &Content, tower: &Tower, start: &Run) -> Vec<Action> {
    let mut run = start.clone();
    let mut out = Vec::new();
    let total_stats = |tm: &[Unit]| -> u32 { tm.iter().map(|u| u.p + u.hp).sum() };

    let mut rerolls = 0;
    for _ in 0..12 {
        let cur = total_stats(&run.team);
        let mut best: Option<(Vec<Action>, Run, u32)> = None;

        if run.gold >= c.cost {
            for (offer, slot) in run.offers.iter().enumerate() {
                let Some(o) = slot else { continue };
                if run.team.len() < c.team_size {
                    let act = Action::Buy {
                        offer,
                        place: run.team.len(),
                    };
                    if let Some(after) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                        let st = total_stats(&after.team);
                        if st > cur && best.as_ref().is_none_or(|b| st > b.2) {
                            best = Some((vec![act], after, st));
                        }
                    }
                } else if !run.team.is_empty() {
                    let weakest = (0..run.team.len())
                        .min_by_key(|&i| run.team[i].p + run.team[i].hp)
                        .unwrap();
                    let seq = vec![
                        Action::Sell { unit: weakest },
                        Action::Buy {
                            offer,
                            place: run.team.len() - 1,
                        },
                    ];
                    if let Some(after) = apply_seq(c, tower, &run, &seq) {
                        let st = total_stats(&after.team);
                        if st > cur && best.as_ref().is_none_or(|b| st > b.2) {
                            best = Some((seq, after, st));
                        }
                    }
                }
                for into in 0..run.team.len() {
                    if stack(c, &run.team[into], &o.unit).is_ok() {
                        let act = Action::BuyAndStack { offer, into };
                        if let Some(after) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                            let st = total_stats(&after.team);
                            if st > cur && best.as_ref().is_none_or(|b| st > b.2) {
                                best = Some((vec![act], after, st));
                            }
                        }
                    }
                    if can_fuse(c, &run.team[into], &o.unit) {
                        let seq = vec![Action::BuyAndFuse { offer, into }, Action::Seal];
                        if let Some(after) = apply_seq(c, tower, &run, &seq) {
                            let st = total_stats(&after.team);
                            if st > cur && best.as_ref().is_none_or(|b| st > b.2) {
                                best = Some((seq, after, st));
                            }
                        }
                    }
                }
            }
        }

        if let Some((seq, after, _)) = best {
            out.extend(seq);
            run = after;
            continue;
        }
        if run.team.len() >= c.team_size && run.gold >= c.cost {
            let mut merged = false;
            'board_fuse: for from in 0..run.team.len() {
                for into in 0..run.team.len() {
                    if from != into && can_fuse(c, &run.team[into], &run.team[from]) {
                        let seq = vec![Action::Fuse { from, into }, Action::Seal];
                        if let Some(after) = apply_seq(c, tower, &run, &seq) {
                            out.extend(seq);
                            run = after;
                            merged = true;
                            break 'board_fuse;
                        }
                    }
                }
            }
            if merged {
                continue;
            }
        }
        if run.gold >= c.cost + c.reroll && rerolls < 2 {
            if step_act(c, tower, &mut run, &mut out, Action::Reroll) {
                rerolls += 1;
                continue;
            }
        }
        break;
    }

    if run.team.len() >= 2 {
        let best_i = (0..run.team.len())
            .max_by_key(|&i| run.team[i].p + run.team[i].hp)
            .unwrap();
        if best_i > 0 {
            step_act(c, tower, &mut run, &mut out, Action::Reorder { from: best_i, to: 0 });
        }
    }

    out.push(Action::StartFight);
    out
}

/// Copy-the-enemy player: buys/fuses/stacks units matching the visible opponent's heroes, abilities & triggers.
fn plan_floor_copy_enemy(c: &Content, tower: &Tower, start: &Run) -> Vec<Action> {
    let mut run = start.clone();
    let mut out = Vec::new();
    let enemy_names: BTreeSet<String> = run
        .opponent
        .team
        .iter()
        .flat_map(|u| u.looks.iter().cloned())
        .collect();
    let enemy_abils: BTreeSet<Ability> = run
        .opponent
        .team
        .iter()
        .flat_map(|u| u.nodes.iter().map(|n| n.ability))
        .collect();
    let enemy_trigs: BTreeSet<Trigger> = run.opponent.team.iter().map(|u| u.trigger).collect();

    let match_score = |u: &Unit| -> u32 {
        let mut s = 0;
        if enemy_names.contains(&u.looks[0]) {
            s += 40;
        }
        if enemy_abils.contains(&u.nodes[0].ability) {
            s += 15;
        }
        if enemy_trigs.contains(&u.trigger) {
            s += 8;
        }
        s + u.p + u.hp
    };

    let mut rerolls = 0;
    for _ in 0..10 {
        if run.gold < c.cost {
            break;
        }
        let best_o = run
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, o)| o.as_ref().map(|x| (i, x.unit.clone(), match_score(&x.unit))))
            .max_by_key(|x| x.2);
        let Some((offer, ou, sc)) = best_o else { break };
        if sc < 20 && run.gold >= c.cost + c.reroll && rerolls < 2 {
            if step_act(c, tower, &mut run, &mut out, Action::Reroll) {
                rerolls += 1;
                continue;
            }
        }
        if let Some(into) = run.team.iter().position(|u| stack(c, u, &ou).is_ok()) {
            step_act(c, tower, &mut run, &mut out, Action::BuyAndStack { offer, into });
            continue;
        }
        if run.team.len() < c.team_size {
            let place = run.team.len();
            step_act(c, tower, &mut run, &mut out, Action::Buy { offer, place });
            continue;
        }
        if let Some(into) = run.team.iter().position(|u| can_fuse(c, u, &ou)) {
            if step_act(c, tower, &mut run, &mut out, Action::BuyAndFuse { offer, into }) {
                step_act(c, tower, &mut run, &mut out, Action::Seal);
                continue;
            }
        }
        let mut merged = false;
        for from in 0..run.team.len() {
            for into in 0..run.team.len() {
                if from != into && can_fuse(c, &run.team[into], &run.team[from]) {
                    if step_act(c, tower, &mut run, &mut out, Action::Fuse { from, into }) {
                        step_act(c, tower, &mut run, &mut out, Action::Seal);
                        merged = true;
                        break;
                    }
                }
            }
            if merged {
                break;
            }
        }
        if !merged {
            break;
        }
    }

    if let Some(efront) = start.opponent.team.first()
        && run.team.len() >= 2
    {
        if let Some(i) = run
            .team
            .iter()
            .position(|u| u.trigger == efront.trigger || u.looks.iter().any(|l| efront.looks.contains(l)))
            && i > 0
        {
            step_act(c, tower, &mut run, &mut out, Action::Reorder { from: i, to: 0 });
        }
    }

    out.push(Action::StartFight);
    out
}

/// Boring Battle-Start mono-trigger spammer: grabs every Battle Start hero and stacks/fuses them.
fn plan_floor_start_spam(c: &Content, tower: &Tower, start: &Run, rng: &mut Rng) -> Vec<Action> {
    let mut run = start.clone();
    let mut out = Vec::new();
    let mut rerolls = 0;
    for _ in 0..12 {
        if run.gold < c.cost {
            break;
        }
        let start_o = run
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, o)| o.as_ref().map(|x| (i, x)))
            .find(|(_, o)| o.unit.trigger == Trigger::Start)
            .map(|(i, o)| (i, o.unit.clone()));
        if let Some((offer, ou)) = start_o {
            if let Some(into) = run.team.iter().position(|u| stack(c, u, &ou).is_ok()) {
                step_act(c, tower, &mut run, &mut out, Action::BuyAndStack { offer, into });
                continue;
            }
            if run.team.len() < c.team_size {
                let place = run.team.len();
                step_act(c, tower, &mut run, &mut out, Action::Buy { offer, place });
                continue;
            }
            if let Some(into) = run.team.iter().position(|u| can_fuse(c, u, &ou)) {
                if step_act(c, tower, &mut run, &mut out, Action::BuyAndFuse { offer, into }) {
                    step_act(c, tower, &mut run, &mut out, Action::Seal);
                    continue;
                }
            }
        }
        if run.gold >= c.cost + c.reroll && rerolls < 3 {
            if step_act(c, tower, &mut run, &mut out, Action::Reroll) {
                rerolls += 1;
                continue;
            }
        }
        if run.team.len() < c.team_size {
            if let Some(offer) = run
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, o)| o.as_ref().map(|x| (i, x.unit.p + x.unit.hp)))
                .max_by_key(|x| x.1)
                .map(|x| x.0)
            {
                let place = run.team.len();
                step_act(c, tower, &mut run, &mut out, Action::Buy { offer, place });
                continue;
            }
        }
        break;
    }
    let _ = rng;
    out.push(Action::StartFight);
    out
}

/// Parameterized skilled floor planner supporting NeverFuse, NeverStack, BlindSkilled, CounterVisible, and OnePair.
#[allow(clippy::too_many_arguments)]
fn plan_floor_skilled_opts(
    c: &Content,
    tower: &Tower,
    start: &Run,
    way: Option<Way>,
    strategy: Strategy,
    rng: &mut Rng,
    opts: SkilledOpts,
    fast_screen: bool,
) -> Vec<Action> {
    let mut run = start.clone();
    let mut out: Vec<Action> = Vec::new();
    // BlindSkilled samples current-floor unknown ghosts + next-floor ghosts instead of peeking at run.opponent.
    let future_opps: Vec<&[Unit]> = if !opts.see_enemy {
        let cur_pool = &tower.floors[(run.floor - 1).min(tower.floors.len() - 1)];
        let mut v: Vec<&[Unit]> = (0..4)
            .map(|_| cur_pool[rng.index(cur_pool.len())].team.as_slice())
            .collect();
        v.extend(sample_future_opps(tower, run.floor, 4, rng));
        v
    } else {
        sample_future_opps(tower, run.floor, if fast_screen { 2 } else { 5 }, rng)
    };
    let eval_seed = mix(rng.draw(), run.floor as u32 ^ 0x4242);
    let (m_cur, m_fut) = if fast_screen {
        (4, 2)
    } else if opts.counter_focus {
        (14, 4)
    } else if !opts.see_enemy {
        (10, 8)
    } else {
        (10, 10)
    };

    let floor = start.floor;
    let cur_opp = &start.opponent.team;
    let eval_team = |tm: &[Unit]| -> f64 {
        if !opts.see_enemy {
            let dummy_cur = future_opps.first().copied().unwrap_or(&[]);
            eval_board(
                c,
                tm,
                dummy_cur,
                &future_opps,
                eval_seed,
                m_cur,
                m_fut,
                way,
                strategy,
                floor,
            )
            .0
        } else if opts.counter_focus {
            let (base, cw, fw) = eval_board(
                c,
                tm,
                cur_opp,
                &future_opps,
                eval_seed,
                m_cur,
                m_fut,
                way,
                strategy,
                floor,
            );
            0.85 * cw + 0.10 * fw + 0.05 * base
        } else {
            eval_board(
                c,
                tm,
                cur_opp,
                &future_opps,
                eval_seed,
                m_cur,
                m_fut,
                way,
                strategy,
                floor,
            )
            .0
        }
    };

    // If OnePair(a, b): force buying/stacking/fusing pair members whenever offered!
    let mut rerolls = 0;
    if let Some((ia, ib)) = opts.force_pair {
        let na = &c.heroes[ia].name;
        let nb = &c.heroes[ib].name;
        for _ in 0..8 {
            if run.gold < c.cost {
                break;
            }
            let pair_offer = run
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, o)| o.as_ref().map(|x| (i, x)))
                .find(|(_, o)| o.unit.looks[0] == *na || o.unit.looks[0] == *nb)
                .map(|(i, o)| (i, o.unit.clone()));
            if let Some((offer, ou)) = pair_offer {
                // Pick the highest-scoring legal way to take this pair member (Buy, BuyAndStack, BuyAndFuse, or Sell+Buy)
                let mut best_take: Option<(Vec<Action>, Run, f64)> = None;
                if run.team.len() < c.team_size {
                    for place in [0, run.team.len()] {
                        let act = Action::Buy { offer, place };
                        if let Some(after) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                            let sc = eval_team(&after.team);
                            if best_take.as_ref().is_none_or(|b| sc > b.2) {
                                best_take = Some((vec![act], after, sc));
                            }
                        }
                    }
                }
                for into in 0..run.team.len() {
                    if stack(c, &run.team[into], &ou).is_ok() {
                        let act = Action::BuyAndStack { offer, into };
                        if let Some(after) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                            let sc = eval_team(&after.team);
                            if best_take.as_ref().is_none_or(|b| sc > b.2) {
                                best_take = Some((vec![act], after, sc));
                            }
                        }
                    }
                    if can_fuse(c, &run.team[into], &ou) {
                        let act = Action::BuyAndFuse { offer, into };
                        if let Some(open) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                            let (fin, after, sc, _, _) = best_fusion_finish(
                                c,
                                tower,
                                &open,
                                &future_opps,
                                eval_seed,
                                m_cur,
                                m_fut,
                                way,
                                strategy,
                                !fast_screen,
                            );
                            let mut seq = vec![act];
                            seq.extend(fin);
                            if best_take.as_ref().is_none_or(|b| sc > b.2) {
                                best_take = Some((seq, after, sc));
                            }
                        }
                    }
                }
                if best_take.is_none() && !run.team.is_empty() {
                    // Replace a non-pair unit if full
                    if let Some(sell_i) = run
                        .team
                        .iter()
                        .position(|u| !u.looks.iter().any(|l| l == na || l == nb))
                    {
                        let seq = vec![
                            Action::Sell { unit: sell_i },
                            Action::Buy {
                                offer,
                                place: run.team.len() - 1,
                            },
                        ];
                        if let Some(after) = apply_seq(c, tower, &run, &seq) {
                            let sc = eval_team(&after.team);
                            best_take = Some((seq, after, sc));
                        }
                    }
                }
                if let Some((seq, after, _)) = best_take {
                    out.extend(seq);
                    run = after;
                    continue;
                }
            }
            // If missing either pair hero and its tier is open, reroll up to 2x hunting for it
            let has_a = run.team.iter().any(|u| u.looks.iter().any(|l| l == na));
            let has_b = run.team.iter().any(|u| u.looks.iter().any(|l| l == nb));
            let tier_open = c.heroes[ia].tier <= c.tier(run.floor) && !has_a
                || c.heroes[ib].tier <= c.tier(run.floor) && !has_b;
            if tier_open && run.gold >= c.cost + c.reroll && rerolls < 2 {
                if let Some(next) = apply_seq(c, tower, &run, &[Action::Reroll]) {
                    out.push(Action::Reroll);
                    run = next;
                    rerolls += 1;
                    continue;
                }
            }
            break;
        }
    }

    // Standard Skilled search loop with `opts`
    let max_steps = if fast_screen { 6 } else { 10 };
    for _step in 0..max_steps {
        let base_sc = eval_team(&run.team);
        let mut cands = generate_macro_candidates_opts(
            c,
            tower,
            &run,
            &future_opps,
            eval_seed,
            m_cur,
            m_fut,
            way,
            strategy,
            !fast_screen,
            true,
            opts,
        );
        cands.sort_by(|a, b| b.score.total_cmp(&a.score));

        let mut best_cand: Option<MacroCandidate> = None;
        let beam_n = if fast_screen { 1 } else { cands.len().min(3) };
        for cand in cands.into_iter().take(beam_n) {
            let mut look_sc = cand.score;
            if !fast_screen && cand.after.gold >= c.cost {
                let next_cands = generate_macro_candidates_opts(
                    c,
                    tower,
                    &cand.after,
                    &future_opps,
                    eval_seed,
                    6,
                    6,
                    way,
                    strategy,
                    false,
                    false,
                    opts,
                );
                if let Some(best2) = next_cands.into_iter().max_by(|a, b| a.score.total_cmp(&b.score)) {
                    look_sc = look_sc.max(best2.score);
                }
            }
            if best_cand.as_ref().is_none_or(|b| look_sc > b.score) {
                best_cand = Some(MacroCandidate {
                    score: look_sc,
                    ..cand
                });
            }
        }

        let best_buy_sc = best_cand.as_ref().map_or(base_sc, |b| b.score);
        if run.gold >= c.cost + c.reroll && rerolls < 3 && (best_buy_sc < base_sc + 0.05 || best_cand.is_none()) {
            let reroll_ev = if fast_screen {
                base_sc + 0.04
            } else {
                estimate_reroll_ev(c, tower, &run, &future_opps, eval_seed, way, strategy, rng)
            };
            if reroll_ev > best_buy_sc + 0.008 {
                if let Some(next) = apply_seq(c, tower, &run, &[Action::Reroll]) {
                    run = next;
                    rerolls += 1;
                    out.push(Action::Reroll);
                    continue;
                }
            }
        }

        if let Some(b) = best_cand
            && (b.score > base_sc + 0.005 || (run.team.len() < 2 && run.gold >= c.cost))
        {
            out.extend(b.actions);
            run = b.after;
            continue;
        }
        break;
    }

    // Freeze stack matches or pair pieces
    for (offer, slot) in run.offers.clone().iter().enumerate() {
        let Some(o) = slot else { continue };
        if o.frozen {
            continue;
        }
        let pair_hit = opts.force_pair.is_some_and(|(a, b)| {
            o.unit.looks[0] == c.heroes[a].name || o.unit.looks[0] == c.heroes[b].name
        });
        let stack_hit = opts.allow_stack && run.team.iter().any(|u| stack(c, u, &o.unit).is_ok());
        if pair_hit || stack_hit {
            if let Some(next) = apply_seq(c, tower, &run, &[Action::Freeze { offer }]) {
                run = next;
                out.push(Action::Freeze { offer });
            }
        }
    }

    // Node rewiring (when fusing is allowed)
    if opts.allow_fuse {
        for _pass in 0..if fast_screen { 1 } else { 2 } {
            let mut improved = false;
            for unit_idx in 0..run.team.len() {
                if run.team[unit_idx].nodes.len() < 2 {
                    continue;
                }
                let mut best_sc = eval_team(&run.team);
                let mut best_mv = None;
                for mv in sane_move_actions(c, &run.team[unit_idx], unit_idx)
                    .into_iter()
                    .take(if fast_screen { 6 } else { 12 })
                {
                    if let Some(next) = apply_seq(c, tower, &run, std::slice::from_ref(&mv)) {
                        let sc = eval_team(&next.team);
                        if sc > best_sc + 0.012 {
                            best_sc = sc;
                            best_mv = Some((mv, next));
                        }
                    }
                }
                if let Some((mv, next)) = best_mv {
                    run = next;
                    improved = true;
                    out.push(mv);
                }
            }
            if !improved {
                break;
            }
        }
    }

    // Row ordering
    if run.team.len() >= 2 {
        for _pass in 0..if fast_screen { 1 } else { 2 } {
            let mut best_sc = eval_team(&run.team);
            let mut best_ord = None;
            let mut tries = Vec::new();
            for i in 1..run.team.len() {
                tries.push(Action::Reorder { from: i, to: 0 });
            }
            for i in 0..run.team.len().saturating_sub(1) {
                tries.push(Action::Reorder { from: i, to: i + 1 });
            }
            for act in tries {
                if let Some(next) = apply_seq(c, tower, &run, std::slice::from_ref(&act)) {
                    let sc = eval_team(&next.team);
                    if sc > best_sc + 0.012 {
                        best_sc = sc;
                        best_ord = Some((act, next));
                    }
                }
            }
            if let Some((act, next)) = best_ord {
                run = next;
                out.push(act);
            } else {
                break;
            }
        }
    }

    out.push(Action::StartFight);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bots_are_deterministic_and_replay_legally() {
        let c = Content::default();
        let tower = Tower::placeholder(&c);
        for skill in [Skill::Careless, Skill::Careful, Skill::Skilled] {
            let cfg = BotConfig {
                skill,
                strategy: Strategy::FreePlay,
                explain: true,
            };
            let t1 = play_run(&c, &tower, 42, cfg);
            let t2 = play_run(&c, &tower, 42, cfg);
            assert_eq!(t1.actions, t2.actions, "bot {skill:?} must be deterministic");
            assert_eq!(t1.run, t2.run);
            let replayed =
                Run::replay(&c, &tower, 42, &t1.actions).expect("every bot action must be legal");
            assert_eq!(replayed, t1.run);
        }
    }

    #[test]
    fn committed_bot_plays_every_way() {
        let c = Content::default();
        let tower = Tower::placeholder(&c);
        for &w in Way::ALL {
            let tr = play_run(
                &c,
                &tower,
                77,
                BotConfig::new(Skill::Careful, Strategy::Committed(w)),
            );
            assert!(tr.run.over);
            assert!(Run::replay(&c, &tower, 77, &tr.actions).is_ok());
        }
    }

    #[test]
    fn degenerate_bots_are_deterministic_and_replay_legally() {
        let c = Content::default();
        let tower = Tower::placeholder(&c);
        for kind in [
            Degenerate::OneGiant,
            Degenerate::GiantStackSpam,
            Degenerate::StatsOnly,
            Degenerate::NeverFuse,
            Degenerate::NeverStack,
            Degenerate::OnePair(0, 1),
            Degenerate::CopyEnemy,
            Degenerate::CounterVisible,
            Degenerate::BlindSkilled,
            Degenerate::StartSpam,
        ] {
            let t1 = play_degenerate_run(&c, &tower, 55, kind, true);
            let t2 = play_degenerate_run(&c, &tower, 55, kind, true);
            assert_eq!(t1.actions, t2.actions, "degenerate {kind:?} must be deterministic");
            assert!(t1.run.over);
            let replayed =
                Run::replay(&c, &tower, 55, &t1.actions).expect("every degenerate action must be legal");
            assert_eq!(replayed, t1.run);
        }
    }
}
