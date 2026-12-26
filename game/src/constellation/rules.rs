//! Constellation placement rules loaded from `study.json`.
//! Core layout owns geometry and recipients. The editor owns rearrangement policy.
use arena_core::constellation::graph as core_graph;
use arena_core::constellation::{Direction, Graph, Node, NodeId, SourceId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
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
pub fn effect_sentence(k: &str, n: u16) -> String {
    match k {
        "shield" => format!("Blocks the next {n} damage."),
        "thorn" => format!("Deals {n} back on HP loss."),
        "heal" => format!("Restores up to {n} missing HP."),
        "expose" if n == 1 => "Doubles the next hit.".into(),
        "expose" => format!("Doubles the next {n} hits."),
        "shot" => format!("Deals {n} damage."),
        "swap" if n == 1 => "Swaps the target with a neighbour if possible.".into(),
        "swap" => format!("Moves the target up to {n} slots by swapping neighbours."),
        "curse" => format!("Deals {n} damage on the target's next activation."),
        "summon" => format!("Summons a Treant with 1 power and {n} HP."),
        "plague" => format!("Deals {n} per turn and raises a Skeleton on death."),
        "revive" => format!("Revives the target once with {n} HP."),
        "bone" => format!("Sacrifices the target to fire a {n}-damage shard per HP."),
        "feast" => format!("The next surviving ally to strike steals up to {n} HP."),
        "betray" => format!("Forces a hit on each neighbour at {n}× power."),
        "bomb" => format!("Deals {n} damage to neighbours on death."),
        "silence" if n == 1 => "Prevents the next activation.".into(),
        "silence" => format!("Prevents the next {n} activations."),
        "wound" => "When another ally loses HP. Fully blocked hits do not count.".into(),
        "hurt" => "When this unit loses HP and survives.".into(),
        "falls" => "When another ally dies.".into(),
        "recovery" => "When Heal restores HP to another ally. Feast does not count.".into(),
        "shatter" => "When another ally loses its last Shield point.".into(),
        "strike" | "death" | "arrive" | "join" | "slain" | "move" | "blood" => {
            format!("{}.", crate::read::trigger_sentence(k))
        }
        _ => String::new(),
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
        let mut graph = Graph {
            owner: SourceId(0),
            nodes: vec![Node {
                id: NodeId(0),
                key: self.trigger.clone(),
                amount: 1,
                parent: None,
            }],
        };
        for (parent, dir, key) in &self.edges {
            let at = graph.nodes.get(*parent).ok_or("Missing parent")?.id;
            if graph.nodes.iter().any(|n| n.key == *key) {
                return Err(format!("{} is already placed", display_name(key)));
            }
            graph.nodes.push(Node {
                id: NodeId(graph.nodes.len() as u32),
                key: key.clone(),
                amount: 1,
                parent: Some((at, *dir)),
            });
        }
        let placed = core_graph::layout(&graph).map_err(|why| match why {
            core_graph::Error::Occupied(id) => format!(
                "Blocked by {}",
                display_name(&graph.nodes[id.0 as usize].key)
            ),
            core_graph::Error::WrongRecipient => "Wrong recipient".to_owned(),
            _ => format!("Unavailable direction ({why:?})"),
        })?;
        Ok(placed
            .into_iter()
            .zip(graph.nodes)
            .enumerate()
            .map(|(index, (at, node))| PlacedNode {
                index,
                key: node.key,
                parent: node.parent.map(|(p, d)| (p.0 as usize, d)),
                x: at.position.0.into(),
                y: at.position.1.into(),
                side: if at.side == core_graph::Side::Ally {
                    Side::Ally
                } else {
                    Side::Foe
                },
            })
            .collect())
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
        let mut next = self.clone();
        next.edges.push((parent, dir, key.into()));
        next.placed()?;
        Ok(next)
    }

    /// Rebuild in parent-first order. If an edge disappears, its whole
    /// subtree stays on the shelf. Revalidate recipients against their new
    /// parent, including grandchildren whose side may have changed.
    fn keep_children(
        &self,
        mut next: Self,
        mut indices: Vec<Option<usize>>,
        keys: &[&str],
    ) -> Self {
        for (i, (parent, dir, _)) in self.edges.iter().enumerate() {
            if indices[i + 1].is_some() {
                continue;
            }
            if let Some(p) = indices[*parent]
                && let Ok(attached) = next.attach_single(p, *dir, keys[i])
            {
                indices[i + 1] = Some(attached.edges.len());
                next = attached;
            }
        }
        next
    }

    /// Swap labels at two positions, never the positions' parent pointers.
    /// This also handles a shelf replacement and ancestor/descendant swaps.
    pub fn swap(&self, key: &str, target: &str) -> Result<Self, String> {
        let dest = self.index_of_key(target).ok_or("Missing destination")?;
        let source = self.index_of_key(key);
        if dest == 0 || source == Some(0) {
            return Err("the start stays put".into());
        }
        if source == Some(dest) {
            return Ok(self.clone());
        }
        let mut keys: Vec<_> = self.edges.iter().map(|e| e.2.as_str()).collect();
        if let Some(src) = source {
            keys.swap(src - 1, dest - 1);
        } else {
            keys[dest - 1] = key;
        }
        let mut indices = vec![None; keys.len() + 1];
        indices[0] = Some(0);
        let next = self.keep_children(Self::empty(&self.trigger), indices, &keys);
        if !next.contains_key(key) || (source.is_some() && !next.contains_key(target)) {
            for (i, (p, dir, _)) in self.edges.iter().enumerate() {
                if *p > 0
                    && !next.contains_key(keys[i])
                    && next.contains_key(keys[p - 1])
                    && port_spec(keys[p - 1], *dir).is_none()
                {
                    return Err(format!(
                        "{} has no {}",
                        display_name(keys[p - 1]),
                        dir_arrow(*dir)
                    ));
                }
            }
            return Err("no room".into());
        }
        Ok(next)
    }

    /// Move to a free port by stable parent key. The parent index can change
    /// when a preceding branch is detached. An illegal root rejects the move.
    pub fn move_branch(&self, key: &str, parent: &str, dir: Direction) -> Result<Self, String> {
        let Some(src) = self.index_of_key(key) else {
            return self.attach_single(
                self.index_of_key(parent).ok_or("Missing parent")?,
                dir,
                key,
            );
        };
        if src == 0 {
            return Err("Choose a trigger instead".into());
        }
        if self.edges[src - 1].0 == self.index_of_key(parent).unwrap_or(usize::MAX)
            && self.edges[src - 1].1 == dir
        {
            return Ok(self.clone());
        }
        let rest = self.remove_branch(src);
        let at = rest
            .index_of_key(parent)
            .ok_or("Cannot join its own branch")?;
        let mut indices = vec![None; self.edges.len() + 1];
        // Unmoved nodes are already in rest. Only the moved root has a mapped index.
        let next = rest.attach_single(at, dir, key)?;
        indices[src] = Some(next.edges.len());
        let keys: Vec<_> = self.edges.iter().map(|e| e.2.as_str()).collect();
        Ok(self.keep_children(next, indices, &keys))
    }

    pub fn falling<'a>(&'a self, after: &Self) -> Vec<&'a str> {
        self.edges
            .iter()
            .map(|e| e.2.as_str())
            .filter(|k| !after.contains_key(k))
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
    fn local_placement_can_leave_an_unfinished_draft() {
        let d = Draft::parse_code("hurt R0expose U1heal D1shot U0thorn").unwrap();
        assert_eq!(d.remaining(&STUDY_ABILITIES), ["shield"]);
        assert!(d.open_and_blocked().0.is_empty());
        let editor = crate::model::Fixture::load().editor(&d).unwrap();
        assert_eq!(editor.completion(), core_graph::Completion::Impossible);
        assert_eq!(editor.confirm().unwrap_err(), core_graph::Error::Impossible);
    }

    #[test]
    fn swapping_and_moving_keep_only_legal_children() {
        let d = Draft::parse_code("wound R0shield U1thorn D1heal R1expose U4shot").unwrap();
        let siblings = d.swap("thorn", "heal").unwrap();
        assert_eq!(siblings.edges[1].2, "heal");
        assert_eq!(siblings.swap("heal", "thorn").unwrap(), d);
        let pair = d.swap("expose", "shot").unwrap();
        assert_eq!(pair.edges[3].2, "shot");
        assert_eq!(pair.edges[4].2, "expose");
        assert!(d.swap("shield", "shot").is_err());
        let chain = Draft::parse_code("wound R0shield U1expose U2shot").unwrap();
        assert_eq!(
            chain.swap("shot", "shield").unwrap(),
            Draft::parse_code("wound R0shot U1expose U2shield").unwrap()
        );
        let shelf = Draft::parse_code("wound R0shield U1thorn D1heal").unwrap();
        let removed = shelf.swap("shot", "shield").unwrap();
        assert_eq!(removed, Draft::parse_code("wound R0shot U1thorn").unwrap());
        assert_eq!(shelf.falling(&removed), ["shield", "heal"]);
        let moved = d.move_branch("shield", "wound", Direction::Up).unwrap();
        assert_eq!(d.falling(&moved), ["heal"]);
        assert_eq!(moved.edges.len(), 4);
        assert!(d.move_branch("shield", "shot", Direction::Up).is_err());
        assert!(d.swap("heal", "wound").is_err());
    }

    #[test]
    fn randomized_gestures_preserve_the_pool_and_undo() {
        let f = crate::model::Fixture::load();
        let mut seed = 177u32;
        let mut pick = |len: usize| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as usize % len
        };
        for trigger in ["hurt", "wound"] {
            let start = Draft::empty(trigger);
            let mut d = start.clone();
            let mut undo = Vec::new();
            for _ in 0..4000 {
                let key = STUDY_ABILITIES[pick(STUDY_ABILITIES.len())];
                let nodes = d.placed().unwrap();
                let target = &nodes[pick(nodes.len())];
                let result = match pick(6) {
                    0 => {
                        if let Some(prev) = undo.pop() {
                            d = prev;
                        }
                        continue;
                    }
                    1 => Ok(d.remove_branch(target.index)),
                    2 | 3 => d.swap(key, &target.key),
                    _ => {
                        let open = d.open_and_blocked().0;
                        if open.is_empty() {
                            continue;
                        }
                        let slot = &open[pick(open.len())];
                        d.move_branch(key, &slot.parent_key, slot.dir)
                    }
                };
                if let Ok(after) = result
                    && after != d
                {
                    let mut keys: Vec<_> = after
                        .edges
                        .iter()
                        .map(|e| e.2.as_str())
                        .chain(after.remaining(&STUDY_ABILITIES))
                        .collect();
                    keys.sort_unstable();
                    let mut expected = STUDY_ABILITIES;
                    expected.sort_unstable();
                    assert_eq!(keys, expected);
                    assert!(after.placed().is_ok());
                    let editor = f.editor(&after).unwrap();
                    assert!(after.matches_graph(editor.graph()));
                    if keys.len() == after.edges.len() {
                        editor.confirm().unwrap().validate().unwrap();
                    }
                    undo.push(std::mem::replace(&mut d, after));
                }
            }
            while let Some(prev) = undo.pop() {
                d = prev;
            }
            assert_eq!(d, start);
        }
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
        let dup = d.attach_single(1, Direction::Down, "thorn").unwrap_err();
        assert!(dup.contains("Thorns"));
        let occupied = d.attach_single(1, Direction::Up, "heal").unwrap_err();
        assert!(occupied.contains("Thorns"));
    }
}

#[test]
fn expose_three_doubles_exactly_three_hits() {
    use arena_core::constellation::{
        ReplayId,
        combat::{Battle, Fighter, simulate},
    };
    // The front unit dies on the first strike. Its one death-triggered
    // application cannot refresh during the following four strikes.
    let fighter = |owner, power, hp, code: &str| {
        let draft = Draft::parse_code(code).unwrap();
        Fighter {
            graph: draft.to_graph(
                SourceId(owner),
                |k| NodeId(draft.index_of_key(k).unwrap() as u32),
                |k| if k == "expose" { 3 } else { 1 },
            ),
            power,
            hp,
        }
    };
    let report = simulate(Battle {
        id: ReplayId(1),
        seed: 1,
        teams: [
            vec![
                fighter(1, 0, 1, "death R0expose"),
                fighter(2, 1, 6, "falls"),
            ],
            vec![fighter(3, 1, 10, "falls")],
        ],
    })
    .unwrap();
    let hits = report
        .replay
        .beats
        .iter()
        .flat_map(|b| b.waves.iter().flatten())
        .filter(|e| e.source == SourceId(2) && e.target == SourceId(3) && e.hp_delta < 0)
        .take(4)
        .map(|e| {
            (
                e.hp_delta,
                e.consumed.iter().map(|c| c.charges).sum::<u16>(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(hits, [(-2, 1), (-2, 1), (-2, 1), (-1, 0)]);
    assert_eq!(effect_sentence("expose", 3), "Doubles the next 3 hits.");
}

#[test]
fn shield_spends_damage_and_thorns_waits_for_hp_loss() {
    use arena_core::constellation::{
        ReplayId,
        combat::{Battle, Fighter, Kind, simulate},
    };
    let fighter = |owner, power, hp, code: &str| {
        let draft = Draft::parse_code(code).unwrap();
        Fighter {
            graph: draft.to_graph(
                SourceId(owner),
                |k| NodeId(draft.index_of_key(k).unwrap() as u32),
                |k| match k {
                    "shield" | "thorn" | "shot" => 3,
                    _ => 1,
                },
            ),
            power,
            hp,
        }
    };
    let report = simulate(Battle {
        id: ReplayId(1),
        seed: 1,
        teams: [
            vec![
                fighter(1, 0, 10, "falls"),
                fighter(3, 0, 10, "wound R0shield U1thorn D1heal R1shot"),
            ],
            vec![fighter(2, 2, 20, "falls")],
        ],
    })
    .unwrap();
    let mut effects = vec![];
    for e in report
        .replay
        .beats
        .iter()
        .flat_map(|b| b.waves.iter().flatten())
    {
        let kind = report.details[&e.id].kind;
        if e.target == SourceId(1) && kind == Kind::Strike {
            effects.push((
                "strike",
                e.hp_delta,
                e.consumed.iter().map(|c| c.absorbed).sum::<u16>(),
            ));
        } else if matches!(kind, Kind::Heal | Kind::Hit) {
            effects.push((
                report
                    .replay
                    .graphs
                    .iter()
                    .find(|g| g.owner == e.source)
                    .unwrap()
                    .nodes[e.node.unwrap().0 as usize]
                    .key
                    .as_str(),
                e.hp_delta,
                0,
            ));
        }
    }
    assert_eq!(
        effects[..5],
        [
            ("strike", -2, 0),
            ("strike", 0, 2),
            ("heal", 1, 0),
            ("shot", -3, 0),
            ("strike", -1, 1)
        ]
    );
    assert!(effects[5..8].contains(&("thorn", -3, 0)));
}

#[test]
fn roster_has_effects_and_trigger_sentences() {
    for entry in arena_core::constellation::roster::POOL {
        for k in [entry.ability, entry.trigger] {
            assert!(!effect_sentence(k, entry.strength).is_empty(), "{k}");
        }
    }
}
