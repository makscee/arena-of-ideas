//! Plain-text reading of any constellation graph or status fragment, generated
//! directly from the graph and `study.json` outputs.
use super::rules::{self, DIRS};
use arena_core::constellation::{Direction, Graph, Node, NodeId};
use std::collections::BTreeMap;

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

fn ability_sentence(key: &str, recipient: &str, amount: u16) -> String {
    let x = amount.max(1);
    match key {
        "shield" => format!("give {recipient} Shield {x}"),
        "thorn" => format!("give {recipient} Thorns {x} (return damage on HP loss)"),
        "heal" => format!("restore {x} HP to {recipient}"),
        "expose" => format!("double damage on the next {x} hit(s) against {recipient}"),
        "shot" => format!("hit {recipient} for {x}"),
        "swap" => format!("exchange {recipient} with a neighbor"),
        "summon" => format!("summon a 1/{x} Treant on the side of {recipient}"),
        "plague" => format!("infect {recipient} for {x} per turn"),
        "revive" => format!("revive {recipient} once with {x} HP"),
        "bone" => format!("sacrifice {recipient} and fire {x}-damage shards"),
        "feast" => format!("mark {recipient} to steal {x} HP"),
        "betray" => format!("force {recipient} to attack its neighbors"),
        "bomb" => format!("arm {recipient} to deal {x} damage on death"),
        "silence" => format!("prevent the next {x} activation(s) by {recipient}"),
        "curse" => format!("deal {x} damage to {recipient} on its next activation"),
        _ => format!("{} {x} on {recipient}", rules::display_name(key)),
    }
}

/// Produce indented event lines with directional arrows from a graph.
/// Works for full builds, incomplete drafts, and status fragments.
pub fn describe_graph(g: &Graph, status_root: bool) -> String {
    let Some(root) = g.nodes.first() else {
        return String::new();
    };
    let mut rows = Vec::new();
    if status_root {
        let amt = if root.amount > 0 {
            format!(" {}", root.amount)
        } else {
            String::new()
        };
        rows.push(format!("{}{amt}", rules::display_name(&root.key)));
    } else {
        rows.push(trigger_sentence(&root.key).to_string());
    }
    if g.nodes.len() == 1 {
        if status_root {
            rows.push(format!("  {}", leaf_status_line(&root.key, root.amount)));
        } else {
            rows.push("  (no abilities placed yet)".into());
        }
        return rows.join("\n");
    }
    visit_children(g, root.id, &root.key, "  ", &mut rows);
    rows.join("\n")
}

fn leaf_status_line(key: &str, amount: u16) -> String {
    let x = amount.max(1);
    match key {
        "thorn" => format!("Returns {x} damage when the bearer loses HP. No further branches."),
        "expose" => {
            format!("Doubles the next {x} hit(s) on this unit. No further branch waiting.")
        }
        "shield" => format!("Absorbs up to {x} damage. No further branches attached."),
        _ => "No further branches.".into(),
    }
}

fn visit_children(
    g: &Graph,
    parent_id: NodeId,
    parent_key: &str,
    pad: &str,
    rows: &mut Vec<String>,
) {
    // Group children by port moment while preserving U, R, D, L order.
    let mut moment_order: Vec<String> = Vec::new();
    let mut groups: BTreeMap<String, Vec<(Direction, &Node)>> = BTreeMap::new();
    for dir in DIRS {
        if let Some(child) = g.nodes.iter().find(|n| n.parent == Some((parent_id, dir))) {
            let moment = rules::port_spec(parent_key, dir)
                .map(|p| p.moment.clone())
                .unwrap_or_default();
            if !groups.contains_key(&moment) {
                moment_order.push(moment.clone());
            }
            groups.entry(moment).or_default().push((dir, child));
        }
    }
    for moment in moment_order {
        let children = &groups[&moment];
        let indent = if moment.is_empty() {
            pad.to_string()
        } else {
            rows.push(format!("{pad}{moment}"));
            format!("{pad}  ")
        };
        for &(dir, child) in children {
            let recipient = rules::port_spec(parent_key, dir)
                .map(|p| p.recipient.as_str())
                .unwrap_or("target");
            let text = ability_sentence(&child.key, recipient, child.amount);
            let amt = if child.amount > 0 {
                format!(" {}", child.amount)
            } else {
                String::new()
            };
            rows.push(format!(
                "{indent}{} {}{amt} · {text}",
                rules::dir_arrow(dir),
                rules::display_name(&child.key),
            ));
            visit_children(g, child.id, &child.key, &format!("{indent}  "), rows);
        }
    }
}

/// Concise inspection prose for battle fragments (including spent Expose on impact).
pub fn inspect_summary(g: &Graph, status_key: Option<&str>, spent: bool) -> String {
    if spent && status_key == Some("expose") {
        return "Spent. Missile fired on application and consumed the only Expose charge, so Expose left the attacker.".into();
    }
    describe_graph(g, status_key.is_some())
}

/// Compact 2-3 line summary generated from `g` for narrow inline panels before pressing Open.
pub fn compact_summary(g: &Graph, status_key: Option<&str>, spent: bool) -> String {
    if spent && status_key == Some("expose") {
        return "Spent. Missile fired on application and consumed the only Expose charge.".into();
    }
    let Some(root) = g.nodes.first() else {
        return String::new();
    };
    if g.nodes.len() == 1 {
        return leaf_status_line(&root.key, root.amount);
    }
    let head = if status_key.is_some() {
        format!("{} {}", rules::display_name(&root.key), root.amount.max(1))
    } else {
        trigger_sentence(&root.key).to_string()
    };
    let mut parts = Vec::new();
    for n in g.nodes.iter().skip(1) {
        if let Some((_, dir)) = n.parent {
            let amt = if n.amount > 0 {
                format!(" {}", n.amount)
            } else {
                String::new()
            };
            parts.push(format!(
                "{} {}{amt}",
                rules::dir_arrow(dir),
                rules::display_name(&n.key)
            ));
        }
    }
    format!("{head}: {}. Tap Open for full graph.", parts.join(", "))
}

/// List a single node's outputs as short lines for the Fusion preview band.
pub fn output_lines(key: &str) -> Vec<String> {
    let ports = rules::outputs_of(key);
    if ports.is_empty() {
        return vec!["No further outputs".into()];
    }
    ports
        .iter()
        .map(|p| {
            let role = p.recipient.trim_start_matches("the ");
            if p.moment.is_empty() {
                format!("{} {role}", rules::dir_arrow(p.dir))
            } else {
                format!("{} {} · {role}", rules::dir_arrow(p.dir), p.moment)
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
    fn describes_complete_and_incomplete_graphs() {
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
        let text = describe_graph(&g, false);
        assert!(text.contains("When another ally loses HP"));
        assert!(text.contains("→ Shield 2"));
        assert!(text.contains("on application"));
        assert!(text.contains("on each absorption"));
        assert!(text.contains("↑ Missile 2"));

        let empty = Draft::empty("strike").to_graph(SourceId(4), |_| NodeId(7), |_| 0);
        assert!(describe_graph(&empty, false).contains("no abilities placed yet"));
    }
}
