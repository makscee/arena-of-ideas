//! Plain-text reading of any constellation graph or status fragment, generated
//! directly from the graph and `study.json` outputs using one shared vocabulary:
//! grant, block, apply, hit. Effects are listed breadth-first in firing order.
use super::rules::{self, DIRS, Draft};
use arena_core::constellation::{Direction, Graph, NodeId};
use std::collections::VecDeque;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadLine {
    /// Visual nesting depth (0, 1, 2, ...). Rendered with hanging indent on wrap.
    pub depth: usize,
    pub text: String,
}

fn trigger_sentence(key: &str) -> &'static str {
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

/// Normalize `study.json` event wording into the player-facing vocabulary
/// (grant, block, apply, hit).
fn moment_label(parent_key: &str, raw_moment: &str) -> String {
    match (parent_key, raw_moment) {
        ("shield", "on application") => "on grant".into(),
        (_, "on application") => "on apply".into(),
        (_, "on each absorption") => "on block".into(),
        (_, "on impact") => "on hit".into(),
        (_, "after each amplified hit") => "after hit".into(),
        (_, "when Thorns hits") => "Thorns hits".into(),
        (_, "when the bearer loses HP") => "on HP loss".into(),
        (_, other) => other.to_string(),
    }
}

fn recipient_label(raw_recipient: &str) -> &str {
    match raw_recipient {
        "the shield bearer" => "the bearer",
        "the opponent just struck" => "the opponent",
        "the attacker who hurt the ally" => "the attacker",
        other => other,
    }
}

fn short_recipient(raw_recipient: &str) -> &str {
    match recipient_label(raw_recipient) {
        "the bearer" => "bearer",
        "the attacker" => "attacker",
        "the exposed unit" => "exposed",
        "the hurt ally" => "hurt ally",
        "the opponent" => "opponent",
        "the unit hit" => "unit hit",
        other => other.trim_start_matches("the "),
    }
}

fn target_phrase(child_key: &str, raw_recipient: &str) -> String {
    let who = recipient_label(raw_recipient);
    if child_key == "shot" {
        format!("at {who}")
    } else {
        format!("on {who}")
    }
}

/// Ordering key for moments of one parent so immediate grant/apply precedes delayed block/hit,
/// and within one shared moment (`on block`) Heal (Down) precedes Expose (Right) matching combat order.
fn moment_order(parent_key: &str, moment: &str) -> u8 {
    match (parent_key, moment) {
        (_, "") => 0,
        ("shield", "on grant") => 1,
        (_, "on apply") => 1,
        (_, "on block") => 2,
        (_, "on hit") => 2,
        (_, "after hit") => 3,
        (_, "Thorns hits") => 3,
        (_, "on HP loss") => 3,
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
        let eff = rules::effect_sentence(&root.key);
        if !eff.is_empty() {
            lines.push(ReadLine {
                depth: 0,
                text: eff.into(),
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
    visit_bfs(g, root.id, &root.key, first_depth, &mut lines);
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
        let eff = rules::effect_sentence(&n.key);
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

fn visit_bfs(
    g: &Graph,
    root_id: NodeId,
    root_key: &str,
    first_depth: usize,
    lines: &mut Vec<ReadLine>,
) {
    let mut queue: VecDeque<(NodeId, String, usize)> = VecDeque::new();
    queue.push_back((root_id, root_key.to_string(), first_depth));

    while let Some((parent_id, parent_key, depth)) = queue.pop_front() {
        // Gather all direct children of `parent_id`, grouped by normalized moment in firing order.
        let mut children: Vec<(Direction, String, &arena_core::constellation::Node, String)> =
            Vec::new();
        for dir in DIRS {
            if let Some(child) = g.nodes.iter().find(|n| n.parent == Some((parent_id, dir))) {
                let port = rules::port_spec(&parent_key, dir);
                let moment = port
                    .map(|p| moment_label(&parent_key, &p.moment))
                    .unwrap_or_default();
                let raw_rec = port.map_or("target", |p| p.recipient.as_str());
                let target = target_phrase(&child.key, raw_rec);
                children.push((dir, moment, child, target));
            }
        }
        children.sort_by_key(|(dir, m, _, _)| (moment_order(&parent_key, m), dir_wave_order(*dir)));

        // Group contiguous children with the same moment.
        let mut idx = 0;
        while idx < children.len() {
            let moment = children[idx].1.clone();
            let mut end = idx + 1;
            while end < children.len() && children[end].1 == moment {
                end += 1;
            }
            let group = &children[idx..end];
            if group.len() > 1 {
                let header = if moment.is_empty() {
                    "together:".into()
                } else {
                    format!("{moment} (together):")
                };
                lines.push(ReadLine {
                    depth,
                    text: header,
                });
                for (dir, _, child, target) in group {
                    let amt = if child.amount > 0 {
                        format!(" {}", child.amount)
                    } else {
                        String::new()
                    };
                    lines.push(ReadLine {
                        depth: depth + 1,
                        text: format!(
                            "{} {}{amt} {target}",
                            rules::dir_arrow(*dir),
                            rules::display_name(&child.key),
                        ),
                    });
                    queue.push_back((child.id, child.key.clone(), depth + 1));
                }
            } else {
                let (dir, _, child, target) = &group[0];
                let amt = if child.amount > 0 {
                    format!(" {}", child.amount)
                } else {
                    String::new()
                };
                let prefix = if moment.is_empty() {
                    String::new()
                } else {
                    format!("{moment} ")
                };
                lines.push(ReadLine {
                    depth,
                    text: format!(
                        "{prefix}{} {}{amt} {target}",
                        rules::dir_arrow(*dir),
                        rules::display_name(&child.key),
                    ),
                });
                queue.push_back((child.id, child.key.clone(), depth + 1));
            }
            idx = end;
        }
    }
}

/// Structured lines for battle inspection (uses shared effect sentences and state labels:
/// `"live"`, `"firing"`, `"spent"`).
pub fn inspect_lines(
    g: &Graph,
    status_key: Option<&str>,
    state_label: Option<&str>,
    spent: bool,
    include_all_effects: bool,
) -> Vec<ReadLine> {
    if spent && let Some(key) = status_key {
        let root_amt = g.nodes.first().map_or(1, |n| n.amount.max(1));
        let mut lines = vec![ReadLine {
            depth: 0,
            text: format!("{} {root_amt} (spent)", rules::display_name(key)),
        }];
        let eff = rules::effect_sentence(key);
        if !eff.is_empty() {
            lines.push(ReadLine {
                depth: 0,
                text: eff.into(),
            });
        }
        if let Some(fired_child) = g.nodes.get(1) {
            let amt = if fired_child.amount > 0 {
                format!(" {}", fired_child.amount)
            } else {
                String::new()
            };
            lines.push(ReadLine {
                depth: 1,
                text: format!(
                    "on apply ↑ {}{amt} fired and spent the only charge.",
                    rules::display_name(&fired_child.key)
                ),
            });
        }
        return lines;
    }

    let mut lines = if status_key.is_some() {
        describe_lines(g, true)
    } else if include_all_effects {
        describe_lines_with_effects(g, false)
    } else {
        describe_lines(g, false)
    };
    if let (Some(_), Some(tag), Some(first)) = (status_key, state_label, lines.first_mut()) {
        first.text = format!("{} ({tag})", first.text);
    }
    lines
}

/// Short single-node output list for the Fusion message/preview band (no blocked info).
pub fn output_lines(key: &str) -> Vec<String> {
    let ports = rules::outputs_of(key);
    if ports.is_empty() {
        return vec!["No outputs".into()];
    }
    ports
        .iter()
        .map(|p| {
            let m = moment_label(key, &p.moment);
            let who = short_recipient(&p.recipient);
            if m.is_empty() {
                format!("{} {who}", rules::dir_arrow(p.dir))
            } else {
                format!("{} {m} · {who}", rules::dir_arrow(p.dir))
            }
        })
        .collect()
}

/// Output list for a placed node in Fusion inspect, reporting blocked outputs inline
/// (e.g. `"↓ blocked by Shield"`) instead of floating `×` markers.
pub fn output_lines_for_placed(draft: &Draft, node_idx: usize, key: &str) -> Vec<String> {
    let ports = rules::outputs_of(key);
    if ports.is_empty() {
        return vec!["No outputs".into()];
    }
    let blocked = draft.blocked_outputs_for(node_idx);
    ports
        .iter()
        .map(|p| {
            if let Some((_, blocker_key)) = blocked.iter().find(|(d, _)| *d == p.dir) {
                format!(
                    "{} blocked by {}",
                    rules::dir_arrow(p.dir),
                    rules::display_name(blocker_key)
                )
            } else {
                let m = moment_label(key, &p.moment);
                let who = short_recipient(&p.recipient);
                if m.is_empty() {
                    format!("{} {who}", rules::dir_arrow(p.dir))
                } else {
                    format!("{} {m} · {who}", rules::dir_arrow(p.dir))
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Draft;
    use arena_core::constellation::SourceId;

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
→ Shield 2 on the hurt ally
  on grant ↑ Thorns 1 on the bearer
  on block (together):
    ↓ Heal 1 on the bearer
    → Expose 1 on the attacker
    on apply ↑ Missile 2 at the exposed unit";
        assert_eq!(describe_graph(&g, false), expected);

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
            let s = rules::effect_sentence(key);
            assert!(!s.is_empty(), "missing effect sentence for {key}");
            assert!(with_eff.contains(s), "Read missing effect for {key}");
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
