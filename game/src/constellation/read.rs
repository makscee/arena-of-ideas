//! Plain-text reading of any constellation graph or status fragment, generated
//! with the same targets and moments as the tree, in breadth-first firing order.
use super::{captions, card, rules};
use arena_core::constellation::{Direction, Graph, Node};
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
        "hurt" => "When this unit loses HP",
        "falls" => "When another ally dies",
        "death" => "When this unit dies",
        "arrive" => "When an enemy is summoned",
        "join" => "When another ally is summoned",
        "slain" => "When an enemy dies",
        "move" => "When this unit changes slots",
        "shatter" => "When another ally loses its last Shield point",
        "blood" => "When an enemy loses HP outside a strike",
        "recovery" => "When another ally regains HP",
        _ => rules::display_name(key),
    }
}

fn moment_order(moment: &str) -> u8 {
    match moment {
        "" => 0,
        "at once" => 1,
        "on block" | "on hit" => 2,
        "after hit" | "on HP loss" => 3,
        _ => 4,
    }
}

fn dir_wave_order(dir: Direction) -> u8 {
    match dir {
        Direction::Up => 0,
        Direction::Down => 1,
        Direction::Right => 2,
        Direction::Left => 3,
    }
}

/// Structured lines for hanging-indent rendering, generated breadth-first in firing order.
/// Siblings sharing a `(parent, moment)` wave are grouped with `"together"`.
pub fn describe_lines(g: &Graph, status_root: bool) -> Vec<ReadLine> {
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

    let first_depth = usize::from(status_root);
    visit_bfs(g, root, first_depth, &mut lines);
    lines
}

/// Full Read view: breadth-first firing order followed by each present ability's
/// shared effect sentence from `rules::effect_sentence`.
pub fn describe_lines_with_effects(g: &Graph, status_root: bool) -> Vec<ReadLine> {
    let mut lines = describe_lines(g, status_root);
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
    describe_lines(g, status_root)
        .into_iter()
        .map(|l| format!("{}{}", "  ".repeat(l.depth), l.text))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A wave settles every parent before it schedules its children. Resolve
/// immediate continuations before waiting for a later hit or block.
pub fn waves(g: &Graph) -> Vec<Vec<usize>> {
    let mut groups = vec![vec![0]];
    let mut index = 0;
    while index < groups.len() {
        let mut next = BTreeMap::<_, Vec<usize>>::new();
        for &parent in &groups[index] {
            let node = &g.nodes[parent];
            let mut children = g
                .nodes
                .iter()
                .enumerate()
                .filter_map(|(i, n)| {
                    let (id, dir) = n.parent?;
                    (id == node.id).then_some((dir, i))
                })
                .collect::<Vec<_>>();
            children.sort_by_key(|(dir, _)| dir_wave_order(*dir));
            for (dir, i) in children {
                let moment = captions::words(&node.key, dir).0;
                let rank = if rules::entry_spec(&node.key).is_some_and(|e| e.is_trigger) {
                    0
                } else {
                    moment_order(moment)
                };
                next.entry(rank).or_default().push(i);
            }
        }
        groups.extend(next.into_values());
        index += 1;
    }
    groups
}

fn visit_bfs(g: &Graph, root: &Node, first_depth: usize, lines: &mut Vec<ReadLine>) {
    let mut parents = BTreeMap::from([(
        root.id,
        (root, captions::root_recipient(&root.key), first_depth),
    )]);
    for wave in waves(g).into_iter().skip(1) {
        let together = wave.len() > 1;
        let mut children = Vec::new();
        for i in wave {
            let child = &g.nodes[i];
            let (id, dir) = child.parent.unwrap();
            let (parent, who, depth) = parents[&id];
            let moment = if depth == 0 {
                ""
            } else {
                captions::words(&parent.key, dir).0
            };
            let condition = if moment.is_empty() {
                String::new()
            } else {
                format!("{} {moment}", rules::display_name(&parent.key))
            };
            let target = captions::recipient(&parent.key, dir, who);
            children.push((condition, depth, dir, child, target));
        }
        let shared = children.iter().all(|c| c.0 == children[0].0);
        if together {
            let title = if shared && !children[0].0.is_empty() {
                format!("{} (together):", children[0].0)
            } else {
                "together:".into()
            };
            lines.push(ReadLine {
                depth: children[0].1,
                text: title,
            });
        }
        for (condition, depth, dir, child, target) in children {
            let depth = depth + usize::from(together);
            let prefix = if (shared && together) || condition.is_empty() {
                String::new()
            } else {
                format!("{condition} ")
            };
            let arrow = rules::dir_arrow(dir);
            let name = card::name(&child.key, child.amount);
            lines.push(ReadLine {
                depth,
                text: format!("{prefix}{arrow} {name} to {target}"),
            });
            parents.insert(child.id, (child, target, depth + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Draft;
    use arena_core::constellation::{NodeId, SourceId};

    #[test]
    fn parallel_preview_matches_combat() {
        use arena_core::constellation::{
            ReplayId,
            combat::{self, Battle, Fighter, Kind},
        };
        let f = crate::model::Fixture::load();
        let draft = Draft::parse_code("wound R0shield U1thorn D1heal L0expose U4shot").unwrap();
        let g = f.editor(&draft).unwrap().graph().clone();
        let fighter = |graph| Fighter {
            graph,
            power: 2,
            hp: 20,
        };
        let report = combat::simulate(Battle {
            id: ReplayId(1),
            seed: 177,
            teams: [
                vec![fighter(f.graph(SourceId(2)).clone()), fighter(g.clone())],
                vec![fighter(f.graph(SourceId(3)).clone())],
            ],
        })
        .unwrap();
        let mut seen = std::collections::BTreeSet::new();
        let actual: Vec<_> = report
            .replay
            .beats
            .iter()
            .flat_map(|b| &b.waves)
            .map(|events| {
                let mut ids = events
                    .iter()
                    .filter(|e| e.source == g.owner && report.details[&e.id].kind != Kind::Activate)
                    .filter_map(|e| e.node)
                    .filter(|id| seen.insert(*id))
                    .collect::<Vec<_>>();
                ids.sort();
                ids
            })
            .filter(|v| !v.is_empty())
            .collect();
        let preview = waves(&g)
            .into_iter()
            .skip(1)
            .map(|group| {
                let mut ids = group.iter().map(|&i| g.nodes[i].id).collect::<Vec<_>>();
                ids.sort();
                ids
            })
            .collect::<Vec<_>>();
        assert_eq!(preview, actual);
        let text = describe_graph(&g, false);
        assert!(text.contains("Shield at once ↑ Thorns"));
        assert!(
            text.find("Expose at once ↑ Missile").unwrap() < text.find("Shield on block").unwrap()
        );
    }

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
