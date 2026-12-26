use super::*;
use crate::{
    card,
    model::Fixture,
    read::{self, ReadLine, Reading},
    rules::{self, Draft, STUDY_ABILITIES},
};
use arena_core::constellation::{Direction, combat::Report};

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

    let lines = preview.rules(g);
    check_lines(g, preview.waves(g), &lines);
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
        if g.nodes.iter().any(|n| n.key == "heal") {
            let beats = &report.replay.beats;
            let activation = beats
                .iter()
                .position(|b| {
                    b.waves.iter().flatten().any(|e| {
                        e.source == g.owner && report.details[&e.id].kind == Kind::Activate
                    })
                })
                .unwrap();
            // Everyone still alive must be a valid Heal target at the first cast.
            let hp = &beats[activation - 1].hp;
            assert_eq!(
                hp.iter().filter(|(_, hp)| *hp > 0 && *hp < 80).count(),
                3,
                "{d:?} {hp:?}"
            );
        }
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

// These checks depend on the wiring alone, independently of the example roster.
fn check_tree(g: &Graph, groups: &[Vec<usize>]) {
    let mut fired = vec![None; g.nodes.len()];
    let mut conditions = std::collections::BTreeMap::new();
    for (step, group) in groups.iter().enumerate() {
        for &i in group {
            assert!(fired[i].replace(step).is_none());
            let Some((id, dir)) = g.nodes[i].parent else {
                assert_eq!(step, 0);
                continue;
            };
            let parent = g.nodes.iter().position(|n| n.id == id).unwrap();
            let previous = fired[parent].unwrap();
            assert!(previous < step, "{g:?} {groups:?}");
            let key = g.nodes[parent].key.as_str();
            let event = condition(key, dir);
            if parent == 0 || event == "at once" || key == "shot" {
                assert_eq!(step, previous + 1, "{g:?} {groups:?}");
            }
            assert_eq!(
                *conditions.entry((id, event)).or_insert(step),
                step,
                "{g:?} {groups:?}"
            );
        }
    }
    assert!(fired.iter().all(Option::is_some));
}

fn condition(key: &str, dir: Direction) -> &'static str {
    match (key, dir) {
        ("hurt" | "wound", _) => "",
        ("shield" | "expose", Direction::Up) => "at once",
        ("shield", _) => "on block",
        ("thorn", Direction::Down) => "on HP loss",
        ("thorn" | "shot", _) => "on hit",
        ("expose", _) => "after hit",
        _ => panic!("unexpected parent {key}"),
    }
}

fn check_lines(g: &Graph, groups: &[Vec<usize>], lines: &[ReadLine]) {
    use Direction::*;
    let mut rows = lines.iter().skip(1);
    let mut depths = vec![0; g.nodes.len()];
    let mut targets = vec!["self"; g.nodes.len()];
    for group in groups.iter().skip(1) {
        let parent = |i: usize| {
            let (id, dir) = g.nodes[i].parent.unwrap();
            (g.nodes.iter().position(|n| n.id == id).unwrap(), dir)
        };
        let mut depth = group.iter().map(|&i| depths[parent(i).0]).min().unwrap();
        if group.len() > 1 {
            let heading = rows.next().unwrap();
            assert!(heading.text.contains("together"));
            assert_eq!(heading.depth, depth, "{g:?} {lines:?}");
            depth += 1;
        }
        for &i in group {
            let (p, dir) = parent(i);
            let key = g.nodes[p].key.as_str();
            let target = match (key, dir) {
                ("wound" | "hurt", Up) => "self",
                ("wound", Right) => "that ally",
                ("wound", Left) | ("hurt", Right) => "attacker",
                ("shield" | "thorn", Right) if targets[p] == "attacker" => "its attacker",
                ("shield" | "thorn", Right) => "attacker",
                _ => targets[p],
            };
            targets[i] = target;
            let row = rows.next().unwrap();
            assert_eq!(row.depth, depth, "{g:?} {lines:?}");
            depths[i] = row.depth + 1;
            let prefix = if p == 0 {
                String::new()
            } else {
                format!("{} {} ", rules::display_name(key), condition(key, dir))
            };
            let node = &g.nodes[i];
            assert_eq!(
                row.text,
                format!(
                    "{prefix}{} {} to {target}",
                    rules::dir_arrow(dir),
                    card::name(&node.key, node.amount)
                ),
                "{g:?}"
            );
        }
    }
    if g.nodes.len() > 1 {
        assert!(
            rows.all(|l| l.depth == 0 && l.text.contains(": ")),
            "{lines:?}"
        );
    }
}

#[test]
fn all_layouts_follow_tree_timing() {
    every_draft(|_, g| check_tree(g, Preview::default().waves(g)));
}

#[test]
fn mixed_depth_members_share_the_indent_under_their_heading() {
    let f = Fixture::load();
    let editor = f
        .editor(&Draft::parse_code("wound L0expose U1shot U2heal D1thorn R0shield").unwrap())
        .unwrap();
    let g = editor.graph();
    let mut preview = Preview::default();
    let lines = preview.rules(g);
    check_lines(g, preview.waves(g), &lines);
}

#[test]
fn late_trigger_child_still_names_its_condition() {
    let f = Fixture::load();
    let editor = f
        .editor(&Draft::parse_code("wound U0heal R0shield").unwrap())
        .unwrap();
    let lines = read::with_effects(
        editor.graph(),
        Reading::Fusion,
        &[vec![0], vec![2], vec![1]],
    );
    assert_eq!(
        lines[2].text,
        "Ally Hurt (another ally loses HP) ↑ Heal 1 to self"
    );
}

#[test]
fn self_heal_fires_on_the_first_wound() {
    regression(
        "wound U0heal R0shield R2expose D3thorn D4shot",
        "heal+shield expose thorn shot",
    );
}

#[test]
fn preview_tracks_place_swap_undo_and_switch() {
    let f = Fixture::load();
    let mut preview = Preview::default();
    let mut run = crate::model::Run::start(&f, "fusion");
    let mut check = |run: &crate::model::Run| {
        let editor = f.editor(run.current_draft()).unwrap();
        let g = editor.graph();
        let mut fresh = Preview::default();
        assert_eq!(preview.waves(g), fresh.waves(g));
        assert_eq!(preview.rules(g), fresh.rules(g));
        assert_eq!(preview.cached.as_ref().unwrap().0, *g);
    };
    *run.current_draft_mut() = Draft::parse_code("hurt R0shield D1heal U0thorn").unwrap();
    check(&run);
    *run.current_draft_mut() = run
        .current_draft()
        .attach_single(3, Direction::Right, "shot")
        .unwrap();
    check(&run);
    let undo = run.clone();
    *run.current_draft_mut() = run.current_draft().swap("shield", "thorn").unwrap();
    check(&run);
    run = undo;
    check(&run);
    run.ally = true;
    check(&run);
    run.ally = false;
    check(&run);
}
