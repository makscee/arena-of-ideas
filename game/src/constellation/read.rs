//! Plain-text reading of any constellation graph or status fragment, generated
//! directly from the graph and `study.json` outputs using one shared vocabulary:
//! grant, block, apply, hit.
use super::rules::{self, DIRS};
use arena_core::constellation::{Graph, NodeId};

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

/// Structured lines for hanging-indent rendering, generated directly from `g`.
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
                leaf_status_line(&root.key, root.amount)
            } else {
                "(no abilities placed yet)".into()
            },
        });
        return lines;
    }

    let first_depth = usize::from(status_root);
    visit_children(g, root.id, &root.key, first_depth, &mut lines);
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

fn leaf_status_line(key: &str, amount: u16) -> String {
    let x = amount.max(1);
    match key {
        "thorn" => format!("Returns {x} damage on HP loss. No further branches."),
        "expose" => {
            if x == 1 {
                "Doubles the next hit on this unit. No further branch waiting.".into()
            } else {
                format!("Doubles the next {x} hits on this unit. No further branch waiting.")
            }
        }
        "shield" => format!("Blocks up to {x} damage. No further branches attached."),
        _ => "No further branches.".into(),
    }
}

fn visit_children(
    g: &Graph,
    parent_id: NodeId,
    parent_key: &str,
    depth: usize,
    lines: &mut Vec<ReadLine>,
) {
    for dir in DIRS {
        if let Some(child) = g.nodes.iter().find(|n| n.parent == Some((parent_id, dir))) {
            let port = rules::port_spec(parent_key, dir);
            let moment = port
                .map(|p| moment_label(parent_key, &p.moment))
                .unwrap_or_default();
            let raw_rec = port.map_or("target", |p| p.recipient.as_str());
            let target = target_phrase(&child.key, raw_rec);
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
                    rules::dir_arrow(dir),
                    rules::display_name(&child.key),
                ),
            });
            visit_children(g, child.id, &child.key, depth + 1, lines);
        }
    }
}

/// Structured lines for battle inspection (including spent Expose on Beat 4 Hit).
pub fn inspect_lines(g: &Graph, status_key: Option<&str>, spent: bool) -> Vec<ReadLine> {
    if spent && status_key == Some("expose") {
        return vec![
            ReadLine {
                depth: 0,
                text: "Spent.".into(),
            },
            ReadLine {
                depth: 0,
                text:
                    "Missile fired on apply and spent the only charge, so Expose left the attacker."
                        .into(),
            },
        ];
    }
    describe_lines(g, status_key.is_some())
}

/// Short single-node output list for the Fusion message/preview band.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Draft;
    use arena_core::constellation::SourceId;

    #[test]
    fn guided_counter_reads_with_exact_short_lines_and_vocabulary() {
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
  on block → Expose 1 on the attacker
    on apply ↑ Missile 2 at the exposed unit
  on block ↓ Heal 1 on the bearer";
        assert_eq!(describe_graph(&g, false), expected);

        for banned in ["application", "absorption", "amplified", "impact", "hit(s)"] {
            assert!(
                !expected.to_lowercase().contains(banned),
                "banned word {banned}"
            );
        }

        let empty = Draft::empty("strike").to_graph(SourceId(4), |_| NodeId(7), |_| 0);
        assert!(describe_graph(&empty, false).contains("no abilities placed yet"));
    }
}
