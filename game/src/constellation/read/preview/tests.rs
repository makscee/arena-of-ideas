use super::*;
use crate::{
    captions, card,
    model::Fixture,
    rules::{self, Draft, STUDY_ABILITIES},
};
use arena_core::constellation::combat::Report;

// Search from each individual node, independently of the preview's event scan.
fn observed(g: &Graph, report: &Report) -> Vec<Vec<usize>> {
    let mut groups = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    for (i, node) in g.nodes.iter().enumerate().skip(1) {
        let first = report
            .replay
            .beats
            .iter()
            .flat_map(|b| &b.waves)
            .position(|wave| {
                wave.iter().any(|e| {
                    e.source == g.owner
                        && e.node == Some(node.id)
                        && report.details[&e.id].kind != Kind::Death
                })
            });
        if let Some(step) = first {
            groups.entry(step).or_default().push(i);
        }
    }
    groups.into_values().collect()
}

fn verify(g: &Graph, expected: &[Vec<usize>]) {
    let mut preview = Preview::default();
    let mut actual = preview.waves(g)[1..].to_vec();
    for group in &mut actual {
        group.sort_unstable();
    }
    assert_eq!(actual, expected, "{g:?}");

    // Read the displayed sequence and its group headings, excluding the glossary.
    let lines = preview.rules(g);
    let mut rows = lines.iter().skip(1);
    for group in expected {
        let heading = if group.len() > 1 {
            let text = &rows.next().unwrap().text;
            assert!(text.contains("together"), "{lines:?}");
            text.as_str()
        } else {
            ""
        };
        let mut remaining = group.clone();
        for _ in group {
            let text = &rows.next().unwrap().text;
            let position = remaining
                .iter()
                .position(|&i| {
                    let node = &g.nodes[i];
                    let (parent, dir) = node.parent.unwrap();
                    let parent = &g.nodes.iter().find(|p| p.id == parent).unwrap().key;
                    let condition = format!(
                        "{} {}",
                        rules::display_name(parent),
                        captions::words(parent, dir).0
                    );
                    let label = format!(
                        "{} {} to ",
                        rules::dir_arrow(dir),
                        card::name(&node.key, node.amount)
                    );
                    text.contains(&label)
                        && (parent == &g.nodes[0].key
                            || heading.contains(&condition)
                            || text.contains(&condition))
                })
                .unwrap_or_else(|| panic!("{g:?} {lines:?}"));
            remaining.remove(position);
        }
    }
    if g.nodes.len() > 1 {
        assert!(
            rows.all(|l| l.depth == 0 && l.text.contains(": ")),
            "{lines:?}"
        );
    }
}

fn regression(code: &str, expected: &str) {
    let f = Fixture::load();
    let editor = f.editor(&Draft::parse_code(code).unwrap()).unwrap();
    let g = editor.graph();
    let report = combat::simulate(example(g)).unwrap();
    let order = observed(g, &report);
    let names = order.iter().map(|group| {
        let mut keys = group
            .iter()
            .map(|&i| g.nodes[i].key.as_str())
            .collect::<Vec<_>>();
        keys.sort_unstable();
        keys.join("+")
    });
    assert_eq!(names.collect::<Vec<_>>().join(" "), expected);
    verify(g, &order);
}

#[test]
fn parallel_immediate_branches() {
    regression(
        "wound R0shield U1thorn D1heal L0expose U4shot",
        "expose+shield shot+thorn heal",
    );
}
#[test]
fn missile_impact_precedes_a_later_block() {
    regression(
        "wound R0shield R1thorn R2heal L0shot U4expose",
        "shield+shot expose thorn heal",
    );
}
#[test]
fn missile_contact_coincides_with_expose() {
    regression(
        "wound R0shield U1expose U2heal L0shot U4thorn",
        "shield+shot expose+thorn heal",
    );
}
#[test]
fn hp_loss_precedes_retaliation_contact() {
    regression(
        "hurt R0thorn D1heal R1shot U3shield U4expose",
        "thorn heal shot shield expose",
    );
}
#[test]
fn guided_fight_matches_preview() {
    let f = Fixture::load();
    verify(&f.build, &observed(&f.build, &f.report));
}

fn every_draft(mut check: impl FnMut(&Draft, &Graph)) {
    let f = Fixture::load();
    for (trigger, expected) in [
        ("wound", [1, 15, 136, 837, 3076, 5008]),
        ("hurt", [1, 10, 72, 390, 1288, 1874]),
    ] {
        let mut drafts = vec![Draft::empty(trigger)];
        let mut counts = [0; 6];
        while let Some(d) = drafts.pop() {
            counts[d.edges.len()] += 1;
            // Unique parent-first traversal with a fixed tie-break between siblings.
            for slot in d.open_and_blocked().0 {
                if d.edges
                    .last()
                    .is_some_and(|(p, dir, _)| (*p, *dir as u8) >= (slot.parent, slot.dir as u8))
                {
                    continue;
                }
                for key in d.remaining(&STUDY_ABILITIES) {
                    if let Ok(next) = d.attach_single(slot.parent, slot.dir, key) {
                        drafts.push(next);
                    }
                }
            }
            check(&d, f.editor(&d).unwrap().graph());
        }
        assert_eq!(counts, expected);
    }
}

#[test]
fn every_draft_and_rules_match_the_first_combat_wave_of_each_ability() {
    every_draft(|d, g| {
        let report = combat::simulate(example(g)).unwrap();
        let order = observed(g, &report);
        assert_eq!(order.iter().flatten().count(), d.edges.len(), "{d:?}");
        verify(g, &order);
    });
}

#[test]
fn t1_thorns_hp_loss_before_expose_on_retaliation() {
    regression(
        "wound R0thorn D1heal R1expose L0shot U0shield",
        "shield+shot+thorn heal expose",
    );
}

#[test]
fn t2_hurt_retaliation_launches_missile_after_heal() {
    regression(
        "hurt R0thorn D1heal R1shot U3expose U0shield",
        "shield+thorn heal shot expose",
    );
}

#[test]
fn t3_missile_heal_coincides_with_shield_expose() {
    regression(
        "wound L0shot U1heal R0shield U3expose U4thorn",
        "shield+shot expose+heal thorn",
    );
}

#[test]
fn t4_hurt_missile_expose_coincides_with_shield_thorns() {
    regression(
        "hurt R0shot U1expose U2heal U0shield U4thorn",
        "shield+shot expose+thorn heal",
    );
}

#[test]
fn t5_block_grants_thorns_before_hp_loss_and_retaliation() {
    regression(
        "wound R0shield R1thorn D2expose R2shot U4heal",
        "shield thorn expose shot heal",
    );
}

#[test]
fn t6_marked_missile_activates_both_contact_branches() {
    regression(
        "wound L0expose U1shot U2heal D1thorn R0shield",
        "expose+shield shot heal+thorn",
    );
}

#[test]
fn t7_block_fires_both_siblings_before_missile() {
    regression(
        "hurt R0shield D1heal R1expose U3shot U4thorn",
        "shield expose+heal shot thorn",
    );
}
