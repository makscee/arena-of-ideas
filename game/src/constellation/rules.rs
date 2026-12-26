//! Constellation placement rules loaded from `study.json`.
//! Kept behind a small API so slice #180 can swap in the full shared graph engine.
use arena_core::constellation::{Direction, Graph, Node, NodeId, SourceId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

pub const DIRS: [Direction; 4] = [
    Direction::Up,
    Direction::Right,
    Direction::Down,
    Direction::Left,
];

/// Fixed five abilities used in the shield-counter fusion study.
pub const STUDY_ABILITIES: [&str; 5] = ["shield", "thorn", "heal", "expose", "shot"];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Side {
    Same,
    Opposite,
    Ally,
    Foe,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Life {
    Live,
    Dead,
    Contact,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum InputKind {
    Live,
    Dead,
    Either,
    Friendly,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PortSpec {
    pub dir: Direction,
    pub moment: String,
    pub recipient: String,
    pub side: Side,
    pub life: Life,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntrySpec {
    pub key: String,
    pub is_trigger: bool,
    pub input: Option<InputKind>,
    pub outputs: Vec<PortSpec>,
}

#[derive(Debug)]
pub struct StudyRules {
    pub entries: BTreeMap<String, EntrySpec>,
    #[cfg(test)]
    pub examples: Vec<String>,
    #[cfg(test)]
    pub pairs: Vec<String>,
    #[cfg(test)]
    pub invalid: Vec<String>,
    pub scale: Vec<String>,
    pub widths: Vec<u16>,
}

#[derive(Deserialize)]
struct RawStudy {
    ports: Vec<RawEntry>,
    #[cfg(test)]
    examples: Vec<String>,
    #[cfg(test)]
    pairs: Vec<String>,
    #[cfg(test)]
    invalid: Vec<String>,
    scale: Vec<String>,
    widths: Vec<u16>,
}

#[derive(Deserialize)]
struct RawEntry {
    key: String,
    kind: String,
    #[serde(default)]
    input: Option<String>,
    outputs: BTreeMap<String, [String; 4]>,
}

pub fn study() -> &'static StudyRules {
    static RULES: OnceLock<StudyRules> = OnceLock::new();
    RULES.get_or_init(|| {
        let raw: RawStudy =
            serde_json::from_str(include_str!("../../fixtures/constellation/study.json"))
                .expect("valid study.json");
        let mut entries = BTreeMap::new();
        for item in raw.ports {
            let mut outputs = Vec::new();
            for dir in DIRS {
                let code = dir_code(dir);
                if let Some([moment, recipient, side, life]) = item.outputs.get(code) {
                    outputs.push(PortSpec {
                        dir,
                        moment: moment.clone(),
                        recipient: recipient.clone(),
                        side: parse_side(side),
                        life: parse_life(life),
                    });
                }
            }
            entries.insert(
                item.key.clone(),
                EntrySpec {
                    key: item.key,
                    is_trigger: item.kind == "trigger",
                    input: item.input.as_deref().map(parse_input),
                    outputs,
                },
            );
        }
        StudyRules {
            entries,
            #[cfg(test)]
            examples: raw.examples,
            #[cfg(test)]
            pairs: raw.pairs,
            #[cfg(test)]
            invalid: raw.invalid,
            scale: raw.scale,
            widths: raw.widths,
        }
    })
}

fn parse_side(s: &str) -> Side {
    match s {
        "same" => Side::Same,
        "opposite" => Side::Opposite,
        "ally" => Side::Ally,
        "foe" => Side::Foe,
        other => panic!("unknown side {other}"),
    }
}

fn parse_life(s: &str) -> Life {
    match s {
        "live" => Life::Live,
        "dead" => Life::Dead,
        "contact" => Life::Contact,
        other => panic!("unknown life {other}"),
    }
}

fn parse_input(s: &str) -> InputKind {
    match s {
        "live" => InputKind::Live,
        "dead" => InputKind::Dead,
        "either" => InputKind::Either,
        "friendly" => InputKind::Friendly,
        other => panic!("unknown input {other}"),
    }
}

pub fn dir_code(d: Direction) -> &'static str {
    match d {
        Direction::Up => "U",
        Direction::Right => "R",
        Direction::Down => "D",
        Direction::Left => "L",
    }
}

pub fn dir_arrow(d: Direction) -> &'static str {
    match d {
        Direction::Up => "↑",
        Direction::Right => "→",
        Direction::Down => "↓",
        Direction::Left => "←",
    }
}

pub fn dir_delta(d: Direction) -> (i32, i32) {
    match d {
        Direction::Up => (0, -1),
        Direction::Right => (1, 0),
        Direction::Down => (0, 1),
        Direction::Left => (-1, 0),
    }
}

pub fn parse_dir(c: char) -> Option<Direction> {
    match c {
        'U' => Some(Direction::Up),
        'R' => Some(Direction::Right),
        'D' => Some(Direction::Down),
        'L' => Some(Direction::Left),
        _ => None,
    }
}

pub fn display_name(key: &str) -> &'static str {
    match key {
        "wound" => "Ally Hurt",
        "strike" => "After Strike",
        "hurt" => "Hurt",
        "falls" => "Ally Death",
        "death" => "Death",
        "arrive" => "Enemy Summoned",
        "join" => "Ally Summoned",
        "slain" => "Enemy Death",
        "move" => "Displaced",
        "shatter" => "Shatter",
        "blood" => "Bloodletting",
        "recovery" => "Recovery",
        "shield" => "Shield",
        "thorn" => "Thorns",
        "heal" => "Heal",
        "expose" => "Expose",
        "shot" => "Missile",
        "swap" => "Swap",
        "summon" => "Treant",
        "plague" => "Plague",
        "revive" => "Revive",
        "bone" => "Bone Cannon",
        "feast" => "Feast",
        "betray" => "Betray",
        "bomb" => "Bomb",
        "silence" => "Silence",
        "curse" => "Curse",
        _ => "Unknown",
    }
}

/// One shared effect sentence per ability, checked against `arena_core::constellation::combat`,
/// used across Fusion inspect, picked-ability preview, Read, and Battle inspect.
pub fn effect_sentence(key: &str) -> &'static str {
    match key {
        "shield" => "Blocks 1 damage per charge; block branches fire again while charges remain.",
        "thorn" => "Returns its number in damage only when the bearer loses HP.",
        "heal" => "Restores up to its number in missing HP.",
        "expose" => "Doubles the next hit, then leaves.",
        "shot" => "Deals its number in direct damage.",
        _ => "",
    }
}

/// Short two-line caption rendered on filled edges of full-size graphs.
/// Returns `(event_or_target, optional_second_line)` with no dangling separator dot.
pub fn edge_caption_lines(parent_key: &str, dir: Direction) -> (&'static str, &'static str) {
    match (parent_key, dir) {
        ("wound", Direction::Up) => ("self", ""),
        ("wound", Direction::Right) => ("hurt ally", ""),
        ("wound", Direction::Left) => ("attacker", ""),
        ("strike" | "hurt", Direction::Up) => ("self", ""),
        ("hurt", Direction::Right) => ("attacker", ""),
        ("strike", Direction::Right) => ("opponent", ""),
        ("shield", Direction::Up) => ("on grant", ""),
        ("shield", Direction::Right) => ("on block", "attacker"),
        ("shield", Direction::Down) => ("on block", "bearer"),
        ("expose", Direction::Up) => ("on apply", ""),
        ("expose", Direction::Down) => ("after hit", ""),
        ("shot", Direction::Up) => ("on hit", ""),
        ("thorn", Direction::Right) => ("Thorns hits", "attacker"),
        ("thorn", Direction::Down) => ("on HP loss", "bearer"),
        _ => ("", ""),
    }
}

/// Pill label (primary line, optional secondary timing/who line) shown on open outputs in Fusion.
pub fn pill_caption(parent_key: &str, dir: Direction) -> (&'static str, &'static str) {
    match (parent_key, dir) {
        ("wound", Direction::Up) => ("Self", ""),
        ("wound", Direction::Right) => ("Hurt ally", ""),
        ("wound", Direction::Left) => ("Attacker", ""),
        ("strike" | "hurt", Direction::Up) => ("Self", ""),
        ("hurt", Direction::Right) => ("Attacker", ""),
        ("strike", Direction::Right) => ("Opponent", ""),
        ("shield", Direction::Up) => ("On grant", "bearer"),
        ("shield", Direction::Right) => ("On block", "attacker"),
        ("shield", Direction::Down) => ("On block", "bearer"),
        ("expose", Direction::Up) => ("On apply", ""),
        ("expose", Direction::Down) => ("After hit", ""),
        ("shot", Direction::Up) => ("On hit", ""),
        ("thorn", Direction::Right) => ("Thorns hits", "attacker"),
        ("thorn", Direction::Down) => ("On HP loss", "bearer"),
        _ => ("Open", ""),
    }
}

pub fn entry_spec(key: &str) -> Option<&'static EntrySpec> {
    study().entries.get(key)
}

pub fn port_spec(parent_key: &str, dir: Direction) -> Option<&'static PortSpec> {
    entry_spec(parent_key)?
        .outputs
        .iter()
        .find(|p| p.dir == dir)
}

pub fn outputs_of(key: &str) -> &'static [PortSpec] {
    entry_spec(key).map_or(&[], |e| e.outputs.as_slice())
}

pub fn resolve_side(port: &PortSpec, parent_side: Side) -> Side {
    match port.side {
        Side::Same => parent_side,
        Side::Opposite => match parent_side {
            Side::Foe => Side::Ally,
            _ => Side::Foe,
        },
        Side::Ally => Side::Ally,
        Side::Foe => Side::Foe,
    }
}

pub fn accepts_input(input: InputKind, port: &PortSpec, resolved_side: Side) -> bool {
    if port.life == Life::Dead {
        matches!(input, InputKind::Dead | InputKind::Either)
    } else {
        input != InputKind::Dead && (input != InputKind::Friendly || resolved_side == Side::Ally)
    }
}

/// Editable draft representation of a constellation graph.
/// Node 0 is always the trigger at (0, 0) on the Ally side.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub trigger: String,
    pub edges: Vec<(usize, Direction, String)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlacedNode {
    pub index: usize,
    pub key: String,
    pub parent: Option<(usize, Direction)>,
    pub side: Side,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenSlot {
    pub parent: usize,
    pub parent_key: String,
    pub dir: Direction,
    pub x: i32,
    pub y: i32,
    pub side: Side,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockedSlot {
    pub parent: usize,
    pub parent_key: String,
    pub dir: Direction,
    pub blocker_key: String,
    pub x: i32,
    pub y: i32,
}

impl Draft {
    pub fn empty(trigger: &str) -> Self {
        Self {
            trigger: trigger.into(),
            edges: Vec::new(),
        }
    }

    pub fn from_graph(g: &Graph) -> Self {
        let mut idx_by_id = HashMap::new();
        let trigger = g.nodes[0].key.clone();
        idx_by_id.insert(g.nodes[0].id, 0usize);
        let mut edges = Vec::new();
        for n in g.nodes.iter().skip(1) {
            let (pid, dir) = n.parent.expect("child has parent");
            let p_idx = idx_by_id[&pid];
            let my_idx = edges.len() + 1;
            idx_by_id.insert(n.id, my_idx);
            edges.push((p_idx, dir, n.key.clone()));
        }
        Self { trigger, edges }
    }

    pub fn parse_code(code: &str) -> Result<Self, String> {
        let mut tokens = code.split_whitespace();
        let trigger = tokens.next().ok_or("Empty constellation code")?;
        let Some(entry) = entry_spec(trigger) else {
            return Err(format!("Unknown trigger '{trigger}'"));
        };
        if !entry.is_trigger {
            return Err(format!("'{trigger}' is not a starting trigger"));
        }
        let mut draft = Self::empty(trigger);
        for tok in tokens {
            let mut chars = tok.chars();
            let dir_c = chars.next().ok_or("Empty edge token")?;
            let dir = parse_dir(dir_c).ok_or_else(|| format!("Invalid direction in '{tok}'"))?;
            let rest = chars.as_str();
            let split = rest
                .find(|c: char| !c.is_ascii_digit())
                .ok_or_else(|| format!("Missing ability key in '{tok}'"))?;
            let parent: usize = rest[..split]
                .parse()
                .map_err(|_| format!("Invalid parent index in '{tok}'"))?;
            let key = &rest[split..];
            draft = draft.attach_single(parent, dir, key)?;
        }
        Ok(draft)
    }

    /// Resolve placed coordinates and sides for every node in this draft.
    pub fn placed(&self) -> Result<Vec<PlacedNode>, String> {
        let Some(root_entry) = entry_spec(&self.trigger) else {
            return Err(format!("Unknown trigger '{}'", self.trigger));
        };
        if !root_entry.is_trigger {
            return Err(format!("'{}' is not a trigger", self.trigger));
        }
        let mut nodes = vec![PlacedNode {
            index: 0,
            key: self.trigger.clone(),
            parent: None,
            side: Side::Ally,
            x: 0,
            y: 0,
        }];
        for (p_idx, dir, key) in &self.edges {
            let next = validate_attach(&nodes, *p_idx, *dir, key)?;
            nodes.push(next);
        }
        Ok(nodes)
    }

    pub fn placed_unchecked(&self) -> Vec<PlacedNode> {
        self.placed().expect("draft invariants maintained")
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.trigger == key || self.edges.iter().any(|(_, _, k)| k == key)
    }

    pub fn index_of_key(&self, key: &str) -> Option<usize> {
        if self.trigger == key {
            Some(0)
        } else {
            self.edges
                .iter()
                .position(|(_, _, k)| k == key)
                .map(|i| i + 1)
        }
    }

    pub fn remaining<'a>(&self, pool: &[&'a str]) -> Vec<&'a str> {
        pool.iter()
            .copied()
            .filter(|k| !self.contains_key(k))
            .collect()
    }

    pub fn attach_single(&self, parent: usize, dir: Direction, key: &str) -> Result<Self, String> {
        let nodes = self.placed()?;
        let _ = validate_attach(&nodes, parent, dir, key)?;
        let mut next = self.clone();
        next.edges.push((parent, dir, key.into()));
        Ok(next)
    }

    /// Place an ability onto `(parent, dir)` and verify that all remaining abilities in `pool`
    /// can still be legally placed.
    pub fn try_place(
        &self,
        parent: usize,
        dir: Direction,
        key: &str,
        pool: &[&str],
    ) -> Result<Self, String> {
        let next = self.attach_single(parent, dir, key)?;
        if !next.can_finish(pool) {
            let rem = next.remaining(pool);
            let rem_names: Vec<_> = rem.iter().map(|k| display_name(k)).collect();
            let rem_list = rem_names.join(", ");
            if key == "heal" {
                return Err(format!(
                    "Heal has no outputs, leaving no room for {rem_list}."
                ));
            }
            if key == "shot" && dir == Direction::Down {
                let p_name = display_name(&self.placed_unchecked()[parent].key);
                return Err(format!(
                    "Missile below {p_name} blocks its ↑ output and leaves no room for {rem_list}."
                ));
            }
            return Err(format!(
                "Placing {} there leaves no way to place {rem_list}.",
                display_name(key)
            ));
        }
        Ok(next)
    }

    /// Number of placed circles removed when returning `target_idx` (including itself).
    pub fn branch_count(&self, target_idx: usize) -> usize {
        if target_idx == 0 || target_idx > self.edges.len() {
            return 0;
        }
        self.edges
            .len()
            .saturating_sub(self.remove_branch(target_idx).edges.len())
    }

    /// Blocked outputs of `node_idx`: `(direction, blocker_key)`.
    pub fn blocked_outputs_for(&self, node_idx: usize) -> Vec<(Direction, String)> {
        let (_, blocked) = self.open_and_blocked();
        blocked
            .into_iter()
            .filter(|b| b.parent == node_idx)
            .map(|b| (b.dir, b.blocker_key))
            .collect()
    }

    /// Remove `target_idx` and all of its descendants from the draft.
    pub fn remove_branch(&self, target_idx: usize) -> Self {
        if target_idx == 0 || target_idx > self.edges.len() {
            return self.clone();
        }
        let mut map = HashMap::new();
        map.insert(0usize, 0usize);
        let mut edges = Vec::new();
        for (i, (p, dir, k)) in self.edges.iter().enumerate() {
            let old_idx = i + 1;
            if old_idx == target_idx {
                continue;
            }
            if let Some(&new_p) = map.get(p) {
                let new_idx = edges.len() + 1;
                map.insert(old_idx, new_idx);
                edges.push((new_p, *dir, k.clone()));
            }
        }
        Self {
            trigger: self.trigger.clone(),
            edges,
        }
    }

    pub fn open_and_blocked(&self) -> (Vec<OpenSlot>, Vec<BlockedSlot>) {
        let nodes = self.placed_unchecked();
        let mut open = Vec::new();
        let mut blocked = Vec::new();
        for n in &nodes {
            for port in outputs_of(&n.key) {
                let used = nodes.iter().any(|c| c.parent == Some((n.index, port.dir)));
                if used {
                    continue;
                }
                let (dx, dy) = dir_delta(port.dir);
                let (nx, ny) = (n.x + dx, n.y + dy);
                if let Some(other) = nodes.iter().find(|o| o.x == nx && o.y == ny) {
                    blocked.push(BlockedSlot {
                        parent: n.index,
                        parent_key: n.key.clone(),
                        dir: port.dir,
                        blocker_key: other.key.clone(),
                        x: nx,
                        y: ny,
                    });
                } else {
                    open.push(OpenSlot {
                        parent: n.index,
                        parent_key: n.key.clone(),
                        dir: port.dir,
                        x: nx,
                        y: ny,
                        side: resolve_side(port, n.side),
                    });
                }
            }
        }
        (open, blocked)
    }

    /// Small memoized exhaustive search checking whether all remaining abilities in `pool`
    /// can be placed from this state.
    pub fn can_finish(&self, pool: &[&str]) -> bool {
        let Ok(nodes) = self.placed() else {
            return false;
        };
        let remaining: Vec<&str> = pool
            .iter()
            .copied()
            .filter(|k| !nodes.iter().any(|n| n.key == *k))
            .collect();
        if remaining.is_empty() {
            return true;
        }
        let mut memo = HashMap::new();
        search_finish(&nodes, &remaining, &mut memo)
    }

    /// True if this draft has the exact same trigger and set of `(parent_key, dir, child_key)`
    /// edges as `target`.
    pub fn matches_graph(&self, target: &Graph) -> bool {
        if target.nodes.is_empty() || self.trigger != target.nodes[0].key {
            return false;
        }
        if self.edges.len() + 1 != target.nodes.len() {
            return false;
        }
        let nodes = self.placed_unchecked();
        let mut draft_edges: Vec<(&str, Direction, &str)> = self
            .edges
            .iter()
            .map(|(p, dir, k)| (nodes[*p].key.as_str(), *dir, k.as_str()))
            .collect();
        draft_edges.sort_by_key(|&(p, d, k)| (p, dir_code(d), k));

        let by_id: HashMap<NodeId, &str> = target
            .nodes
            .iter()
            .map(|n| (n.id, n.key.as_str()))
            .collect();
        let mut target_edges: Vec<(&str, Direction, &str)> = target
            .nodes
            .iter()
            .skip(1)
            .map(|n| {
                let (pid, dir) = n.parent.expect("child has parent");
                (by_id[&pid], dir, n.key.as_str())
            })
            .collect();
        target_edges.sort_by_key(|&(p, d, k)| (p, dir_code(d), k));
        draft_edges == target_edges
    }

    pub fn to_graph(
        &self,
        owner: SourceId,
        id_of: impl Fn(&str) -> NodeId,
        amount_of: impl Fn(&str) -> u16,
    ) -> Graph {
        let mut nodes = Vec::with_capacity(self.edges.len() + 1);
        let root_id = id_of(&self.trigger);
        nodes.push(Node {
            id: root_id,
            key: self.trigger.clone(),
            parent: None,
            amount: amount_of(&self.trigger),
        });
        for (p_idx, dir, key) in &self.edges {
            let parent_id = nodes[*p_idx].id;
            nodes.push(Node {
                id: id_of(key),
                key: key.clone(),
                parent: Some((parent_id, *dir)),
                amount: amount_of(key),
            });
        }
        Graph { owner, nodes }
    }
}

fn validate_attach(
    nodes: &[PlacedNode],
    parent: usize,
    dir: Direction,
    key: &str,
) -> Result<PlacedNode, String> {
    let Some(p_node) = nodes.get(parent) else {
        return Err("Missing parent node.".into());
    };
    let Some(ability) = entry_spec(key) else {
        return Err(format!("Unknown ability '{key}'."));
    };
    if ability.is_trigger {
        return Err(format!(
            "{} is a trigger, not an ability.",
            display_name(key)
        ));
    }
    if nodes.iter().any(|n| n.key == key) {
        return Err(format!("{} is already placed.", display_name(key)));
    }
    let Some(port) = port_spec(&p_node.key, dir) else {
        if outputs_of(&p_node.key).is_empty() {
            return Err(format!("{} has no outputs.", display_name(&p_node.key)));
        }
        return Err(format!(
            "{} has no {} output.",
            display_name(&p_node.key),
            dir_arrow(dir)
        ));
    };
    if let Some(existing) = nodes.iter().find(|n| n.parent == Some((parent, dir))) {
        return Err(format!(
            "{} already sits there.",
            display_name(&existing.key)
        ));
    }
    let (dx, dy) = dir_delta(dir);
    let (x, y) = (p_node.x + dx, p_node.y + dy);
    if let Some(other) = nodes.iter().find(|n| n.x == x && n.y == y) {
        return Err(format!("{} already sits there.", display_name(&other.key)));
    }
    let side = resolve_side(port, p_node.side);
    let input = ability.input.unwrap_or(InputKind::Live);
    if !accepts_input(input, port, side) {
        return Err(match input {
            InputKind::Dead => format!("{} only goes on a fallen target.", display_name(key)),
            InputKind::Friendly => format!("{} only goes on an ally.", display_name(key)),
            InputKind::Live => format!("{} only goes on a living target.", display_name(key)),
            InputKind::Either => format!("{} cannot attach there.", display_name(key)),
        });
    }
    Ok(PlacedNode {
        index: nodes.len(),
        key: key.into(),
        parent: Some((parent, dir)),
        side,
        x,
        y,
    })
}

fn state_signature(nodes: &[PlacedNode], remaining: &[&str]) -> String {
    let mut parts: Vec<String> = nodes
        .iter()
        .map(|n| format!("{},{},{},{:?}", n.x, n.y, n.key, n.side))
        .collect();
    parts.sort();
    let mut rem: Vec<&str> = remaining.to_vec();
    rem.sort_unstable();
    format!("{}|{}", parts.join(";"), rem.join(","))
}

fn search_finish(
    nodes: &[PlacedNode],
    remaining: &[&str],
    memo: &mut HashMap<String, bool>,
) -> bool {
    if remaining.is_empty() {
        return true;
    }
    let sig = state_signature(nodes, remaining);
    if let Some(&cached) = memo.get(&sig) {
        return cached;
    }

    // Fast prune: if any remaining ability needs a dead port, make sure one exists or can be created.
    let occupied: HashSet<(i32, i32)> = nodes.iter().map(|n| (n.x, n.y)).collect();
    let mut open_ports = Vec::new();
    for n in nodes {
        for port in outputs_of(&n.key) {
            if nodes.iter().any(|c| c.parent == Some((n.index, port.dir))) {
                continue;
            }
            let (dx, dy) = dir_delta(port.dir);
            if occupied.contains(&(n.x + dx, n.y + dy)) {
                continue;
            }
            open_ports.push((n.index, port.dir));
        }
    }
    if open_ports.is_empty() {
        memo.insert(sig, false);
        return false;
    }

    for (ri, &key) in remaining.iter().enumerate() {
        let mut next_rem = Vec::with_capacity(remaining.len() - 1);
        next_rem.extend_from_slice(&remaining[..ri]);
        next_rem.extend_from_slice(&remaining[ri + 1..]);
        for &(p_idx, dir) in &open_ports {
            if let Ok(placed) = validate_attach(nodes, p_idx, dir, key) {
                let mut next_nodes = nodes.to_vec();
                next_nodes.push(placed);
                if search_finish(&next_nodes, &next_rem, memo) {
                    memo.insert(sig, true);
                    return true;
                }
            }
        }
    }
    memo.insert(sig, false);
    false
}

/// Build a status fragment graph containing `root_id` and its `remaining` descendants,
/// preserving exact edge directions from `source`.
pub fn fragment_graph(source: &Graph, root_id: NodeId, remaining: &[NodeId]) -> Graph {
    let mut nodes = Vec::new();
    for n in &source.nodes {
        if n.id == root_id {
            let mut root = n.clone();
            root.parent = None;
            nodes.push(root);
        } else if remaining.contains(&n.id) {
            nodes.push(n.clone());
        }
    }
    Graph {
        owner: source.owner,
        nodes,
    }
}

/// Extract a branch rooted at `root_key` (optionally hiding `Up` grant child for Shield after grant).
pub fn branch_by_key(source: &Graph, root_key: &str, hide_up_child: bool) -> Option<Graph> {
    let root = source.nodes.iter().find(|n| n.key == root_key)?;
    let mut kept = HashSet::new();
    kept.insert(root.id);
    let mut nodes = vec![Node {
        parent: None,
        ..root.clone()
    }];
    for n in &source.nodes {
        if n.id == root.id {
            continue;
        }
        if let Some((pid, dir)) = n.parent
            && kept.contains(&pid)
            && !(hide_up_child && pid == root.id && dir == Direction::Up)
        {
            kept.insert(n.id);
            nodes.push(n.clone());
        }
    }
    Some(Graph {
        owner: source.owner,
        nodes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALLOWED_7: [&str; 7] = [
        "strike", "wound", "shield", "thorn", "heal", "expose", "shot",
    ];

    fn uses_only_allowed(code: &str) -> bool {
        let mut parts = code.split_whitespace();
        let Some(trigger) = parts.next() else {
            return false;
        };
        if !ALLOWED_7.contains(&trigger) {
            return false;
        }
        for tok in parts {
            let rest = &tok[1..];
            let split = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
            let key = &rest[split..];
            if !ALLOWED_7.contains(&key) {
                return false;
            }
        }
        true
    }

    #[test]
    fn all_study_examples_and_pairs_parse_and_invalid_fail() {
        let s = study();
        let mut filtered_examples = 0;
        for ex in &s.examples {
            let parsed = Draft::parse_code(ex);
            assert!(parsed.is_ok(), "example failed to parse: {ex}: {parsed:?}");
            if uses_only_allowed(ex) {
                filtered_examples += 1;
            }
        }
        assert!(filtered_examples >= 5, "expected multiple 7-key examples");

        let mut filtered_pairs = 0;
        for pair in &s.pairs {
            let parsed = Draft::parse_code(pair);
            assert!(parsed.is_ok(), "pair failed to parse: {pair}: {parsed:?}");
            if uses_only_allowed(pair) {
                filtered_pairs += 1;
            }
        }
        assert!(filtered_pairs >= 3, "expected multiple 7-key pairs");

        for bad in &s.invalid {
            let parsed = Draft::parse_code(bad);
            assert!(parsed.is_err(), "invalid case unexpectedly parsed: {bad}");
        }
        for sc in &s.scale {
            assert!(
                Draft::parse_code(sc).is_ok(),
                "scale example failed to parse: {sc}"
            );
        }
    }

    #[test]
    fn dead_ends_are_detected_and_refused() {
        // On After Strike: place Expose right (1,0), Heal above Expose (1,-1), Missile below Expose (1,1).
        // Missile's only output ↑ is blocked by Expose. Heal has no outputs.
        // Placing Thorns on After Strike ↑ (0,-1) blocks Thorns ↓ with After Strike and Thorns → with Heal,
        // leaving zero open outputs while Shield is still unplaced -> dead end!
        let mut d = Draft::empty("strike");
        d = d
            .try_place(0, Direction::Right, "expose", &STUDY_ABILITIES)
            .unwrap();
        d = d
            .try_place(1, Direction::Up, "heal", &STUDY_ABILITIES)
            .unwrap();
        d = d
            .try_place(1, Direction::Down, "shot", &STUDY_ABILITIES)
            .unwrap();
        let err = d
            .try_place(0, Direction::Up, "thorn", &STUDY_ABILITIES)
            .expect_err("must refuse dead end");
        assert!(
            err.contains("Shield"),
            "dead-end reason should name remaining ability: {err}"
        );

        // Shield on After Strike ↑ succeeds because Shield has ↑ and → (blocked) / ↓ (blocked), leaving ↑ open for Thorns!
        let ok = d
            .try_place(0, Direction::Up, "shield", &STUDY_ABILITIES)
            .expect("Shield leaves ↑ open for Thorns");
        assert!(
            ok.try_place(4, Direction::Up, "thorn", &STUDY_ABILITIES)
                .is_ok()
        );
    }

    #[test]
    fn guided_counter_equivalence_is_order_independent() {
        let a = Draft::parse_code("wound R0shield U1thorn D1heal R1expose U4shot").unwrap();
        let b = Draft::parse_code("wound R0shield R1expose D1heal U2shot U1thorn").unwrap();
        let g = a.to_graph(
            SourceId(1),
            |k| match k {
                "wound" => NodeId(0),
                "shield" => NodeId(1),
                "thorn" => NodeId(2),
                "heal" => NodeId(3),
                "expose" => NodeId(4),
                "shot" => NodeId(5),
                _ => NodeId(99),
            },
            |_| 1,
        );
        assert!(b.matches_graph(&g));
        let other = Draft::parse_code("wound R0shield U1thorn D1heal R1expose D4shot").unwrap();
        assert!(!other.matches_graph(&g));
    }

    #[test]
    fn blocked_cell_and_duplicate_ability_messages_name_parts() {
        let d = Draft::parse_code("wound R0shield U1thorn").unwrap();
        let dup = d
            .try_place(1, Direction::Down, "thorn", &STUDY_ABILITIES)
            .unwrap_err();
        assert!(dup.contains("Thorns"));
        let occupied = d
            .try_place(1, Direction::Up, "heal", &STUDY_ABILITIES)
            .unwrap_err();
        assert!(occupied.contains("Thorns"));
    }
}
