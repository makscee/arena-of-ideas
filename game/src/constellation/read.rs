//! Plain-text reading of any constellation graph or status fragment, generated
//! with the same targets and moments as the tree.
mod preview;
use super::{captions, card, rules};
use arena_core::constellation::{Graph, Node};
pub use preview::Preview;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadLine {
    /// Visual nesting depth (0, 1, 2, ...). Rendered with hanging indent on wrap.
    pub depth: usize,
    pub text: String,
}

pub fn trigger_sentence(key: &str) -> &'static str {
    match key {
        "wound" => "When another ally loses HP",
        "strike" => "After surviving a strike",
        "hurt" => "When this unit loses HP and survives",
        "falls" => "When another ally dies",
        "death" => "When this unit dies",
        "arrive" => "When an enemy is summoned",
        "join" => "When another ally is summoned",
        "slain" => "When an enemy dies",
        "move" => "When this unit changes slots",
        "shatter" => "When another ally loses its last Shield point",
        "blood" => "When an enemy loses HP outside a strike",
        "recovery" => "When Heal restores HP to another ally",
        _ => rules::display_name(key),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    Card { status_root: bool },
    Fusion,
}

fn describe_lines(g: &Graph, reading: Reading, groups: &[Vec<usize>]) -> Vec<ReadLine> {
    let status_root = matches!(reading, Reading::Card { status_root: true });
    let Some(root) = g.nodes.first() else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    if status_root {
        let amt = if root.amount > 0 {
            format!(" {}", root.amount)
        } else {
            String::new()
        };
        lines.push(ReadLine {
            depth: 0,
            text: format!("{}{amt}", rules::display_name(&root.key)),
        });
        let eff = rules::effect_sentence(&root.key, root.amount);
        if !eff.is_empty() {
            lines.push(ReadLine {
                depth: 0,
                text: eff,
            });
        }
    } else {
        lines.push(ReadLine {
            depth: 0,
            text: trigger_sentence(&root.key).to_string(),
        });
    }

    if g.nodes.len() == 1 {
        lines.push(ReadLine {
            depth: 1,
            text: if status_root {
                "No further branches.".into()
            } else {
                "(no abilities placed yet)".into()
            },
        });
        return lines;
    }

    visit_groups(g, root, groups, reading, &mut lines);
    lines
}

// Battle cards can describe a status fragment with no trigger or combat
// context. Walk the stored branches, keeping siblings on the same port
// event together. Fusion supplies the actual combat waves instead.
pub(crate) fn card_groups(g: &Graph) -> Vec<Vec<usize>> {
    let mut groups = vec![vec![0]];
    for parent in &g.nodes {
        // A player can place two responses to the same event on either
        // side of an unrelated branch. Preserve the first occurrence of
        // each moment and the placement order within it.
        let mut moments = Vec::new();
        let start = groups.len();
        for (i, node) in g.nodes.iter().enumerate() {
            let Some((id, dir)) = node.parent else {
                continue;
            };
            if id != parent.id {
                continue;
            }
            let event = &rules::port_spec(&parent.key, dir).unwrap().moment;
            let index = moments.iter().position(|m| m == &event).unwrap_or_else(|| {
                moments.push(event);
                groups.push(Vec::new());
                moments.len() - 1
            });
            groups[start + index].push(i);
        }
    }
    groups
}

pub fn describe_lines_with_effects(g: &Graph, status_root: bool) -> Vec<ReadLine> {
    with_effects(g, Reading::Card { status_root }, &card_groups(g))
}

fn with_effects(g: &Graph, reading: Reading, groups: &[Vec<usize>]) -> Vec<ReadLine> {
    let mut lines = describe_lines(g, reading, groups);
    let status_root = matches!(reading, Reading::Card { status_root: true });
    let mut seen: Vec<&str> = Vec::new();
    let mut effect_rows: Vec<ReadLine> = Vec::new();
    for n in &g.nodes {
        if status_root && g.nodes.first().is_some_and(|r| r.id == n.id) {
            seen.push(&n.key);
            continue;
        }
        if seen.contains(&n.key.as_str()) {
            continue;
        }
        let eff = rules::effect_sentence(&n.key, n.amount);
        if !eff.is_empty() {
            seen.push(&n.key);
            effect_rows.push(ReadLine {
                depth: 0,
                text: format!("{}: {eff}", rules::display_name(&n.key)),
            });
        }
    }
    if !effect_rows.is_empty() {
        lines.extend(effect_rows);
    }
    lines
}

/// Plain indented string representation (2 spaces per depth level).
#[cfg(test)]
pub fn describe_graph(g: &Graph, status_root: bool) -> String {
    describe_lines(g, Reading::Card { status_root }, &card_groups(g))
        .into_iter()
        .map(|l| format!("{}{}", "  ".repeat(l.depth), l.text))
        .collect::<Vec<_>>()
        .join("\n")
}

fn visit_groups(
    g: &Graph,
    root: &Node,
    groups: &[Vec<usize>],
    reading: Reading,
    lines: &mut Vec<ReadLine>,
) {
    let mut parents = BTreeMap::from([(root.id, (root, captions::root_recipient(&root.key)))]);
    let trigger = !matches!(reading, Reading::Card { status_root: true });
    for (step, wave) in groups.iter().enumerate().skip(1) {
        let together = wave.len() > 1;
        let mut children = Vec::new();
        for &i in wave {
            let child = &g.nodes[i];
            let (id, dir) = child.parent.unwrap();
            let (parent, who) = parents[&id];
            let from_trigger = trigger && parent.id == root.id;
            let condition = if from_trigger && step == 1 {
                String::new()
            } else if from_trigger {
                format!(
                    "{} ({})",
                    rules::display_name(&parent.key),
                    captions::words(&parent.key, dir).0
                )
            } else {
                format!(
                    "{} {}",
                    rules::display_name(&parent.key),
                    captions::words(&parent.key, dir).0
                )
            };
            let target = captions::recipient(&parent.key, dir, who);
            children.push((condition, dir, child, target));
        }
        // A wave can follow a different sibling than the last line above.
        // Only indent members of a simultaneous group. Each new condition
        // names its own parent and starts at the same margin as the trigger.
        let shared = reading != Reading::Fusion && children.iter().all(|c| c.0 == children[0].0);
        if together {
            let title = if shared && !children[0].0.is_empty() {
                format!("{} (together):", children[0].0)
            } else {
                "together:".into()
            };
            lines.push(ReadLine {
                depth: 0,
                text: title,
            });
        }
        for (condition, dir, child, target) in children {
            let prefix = if (shared && together) || condition.is_empty() {
                String::new()
            } else {
                format!("{condition} ")
            };
            let arrow = rules::dir_arrow(dir);
            let name = card::name(&child.key, child.amount);
            lines.push(ReadLine {
                depth: usize::from(together),
                text: format!("{prefix}{arrow} {name} to {target}"),
            });
            parents.insert(child.id, (child, target));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Draft;
    use arena_core::constellation::{NodeId, SourceId};

    #[test]
    fn guided_counter_reads_breadth_first_with_together_and_effects() {
        let d = Draft::parse_code("wound R0shield U1thorn D1heal R1expose U4shot").unwrap();
        let g = d.to_graph(
            SourceId(1),
            |k| match k {
                "wound" => NodeId(0),
                "shield" => NodeId(1),
                "thorn" => NodeId(2),
                "heal" => NodeId(3),
                "expose" => NodeId(4),
                "shot" => NodeId(5),
                _ => NodeId(9),
            },
            |k| if k == "shield" || k == "shot" { 2 } else { 1 },
        );
        let expected = "\
When another ally loses HP
→ Shield 2 to that ally
Shield at once ↑ Thorns 1 to that ally
Shield on block (together):
  ↓ Heal 1 to that ally
  → Expose 1 to attacker
Expose at once ↑ Missile 2 to attacker";
        assert_eq!(describe_graph(&g, false), expected);

        let status =
            rules::fragment_graph(&g, NodeId(1), &[NodeId(1), NodeId(3), NodeId(4), NodeId(5)]);
        let status_text = describe_graph(&status, true);
        assert!(
            status_text.contains("↓ Heal 1 to this unit"),
            "{status_text}"
        );
        assert!(status_text.contains("at once ↑ Missile 2 to attacker"));

        // Breadth-first check: Heal and Expose appear together BEFORE Missile.
        let heal_pos = expected.find("Heal 1").unwrap();
        let expose_pos = expected.find("Expose 1").unwrap();
        let shot_pos = expected.find("Missile 2").unwrap();
        assert!(expected.contains("together"));
        assert!(heal_pos < shot_pos && expose_pos < shot_pos);

        // All five study abilities have non-empty effect sentences with no banned words.
        let with_eff = describe_lines_with_effects(&g, false)
            .into_iter()
            .map(|l| l.text)
            .collect::<Vec<_>>()
            .join("\n");
        for key in rules::STUDY_ABILITIES {
            let s =
                rules::effect_sentence(key, g.nodes.iter().find(|n| n.key == key).unwrap().amount);
            assert!(!s.is_empty(), "missing effect sentence for {key}");
            assert!(with_eff.contains(&s), "Read missing effect for {key}");
        }
        for banned in ["application", "absorption", "amplified", "impact", "hit(s)"] {
            assert!(
                !with_eff.to_lowercase().contains(banned),
                "banned word {banned} in Read output"
            );
        }

        let empty = Draft::empty("strike").to_graph(SourceId(4), |_| NodeId(7), |_| 0);
        assert!(describe_graph(&empty, false).contains("no abilities placed yet"));
    }
}
