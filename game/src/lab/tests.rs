use super::*;

fn source(lab: &Lab, p: &[usize]) -> Source {
    Source {
        key: lab.root().at(p).op.clone(),
        root: lab.root().clone(),
        path: p.to_vec(),
        from_picker: false,
    }
}
fn set(lab: &mut Lab, s: &str) {
    lab.path.clear();
    lab.replace(recipe(s), "setup");
    assert_eq!(lab.error, "");
}
fn use_at(lab: &mut Lab, p: &[usize], a: Action, k: &str) {
    lab.select(p.to_vec());
    let (doc, path) = lab.offer(a, k, lab.choices(a, k)[0]);
    assert!(lab.commit(doc, path, "apply"), "{}", lab.error);
}

#[test]
fn every_catalog_default_is_well_typed_and_bounded() {
    let mut doc = Doc::default();
    for (key, s) in doc.lib.clone() {
        let call = s.call(&key);
        doc.roots[0] = if s.output == Shape {
            call
        } else {
            Node::call("Disc", vec![call])
        };
        assert!(doc.render().is_ok(), "{key}");
    }
    doc.lib.get_mut("Orbit").unwrap().body = Some(recipe("Orbit(2,34)"));
    assert!(doc.validate_recipes().is_err());
}
#[test]
fn scalar_formula_expands_into_independent_local_copies() {
    let mut l = Lab::default();
    set(&mut l, "Join(Ember(Plus(20,64),59),Ember(84,59))");
    let before = l.doc.clone();
    l.expand(&source(&l, &[0]));
    let local = l.root().at(&[0]);
    let mut paths = vec![];
    local.walk(&mut vec![], &mut |p, n| {
        if n.op == "Plus" {
            paths.push(p.clone())
        }
    });
    assert_eq!(paths.len(), 2);
    assert_eq!(local.at(&paths[0]), local.at(&paths[1]));
    assert_eq!(l.root().args[1], before.roots[0].args[1]);
    assert_eq!(l.doc.lib, before.lib);
    l.travel(false);
    assert_eq!(l.doc, before);
}
#[test]
fn save_child_as_shape_input_and_reuse_after_undo() {
    let mut l = Lab::default();
    set(&mut l, "Move(40,0,Tile(80,21))");
    let before = l.doc.roots[0].clone();
    l.buffer = "Placed".into();
    l.exposed = vec![vec![2], vec![2, 0]];
    l.save();
    let key = l.root().op.clone();
    assert_eq!(l.doc.lib[&key].slots(Shape), [0]);
    assert_eq!(l.root().args.len(), 1);
    assert_eq!(l.doc.expand(l.root()).args, before.args);
    l.travel(false);
    assert_eq!(*l.root(), before);
    assert_eq!(l.choices(Action::Wrap, &key), [0]);
    l.travel(true);
    assert_eq!(l.root().op, key);
    l.doc.lib.get_mut(&key).unwrap().name = "Renamed".into();
    assert_eq!(l.label(l.root()), "Renamed");
}
#[test]
fn save_count_keeps_bounds_and_original_recipe() {
    let mut l = Lab::default();
    l.expand(&source(&l, &[0]));
    l.path = vec![0, 0];
    l.step(7.);
    l.path.pop();
    l.buffer = "Orbit2".into();
    l.exposed = vec![vec![0]];
    l.save();
    let key = l.selected().op.clone();
    assert_eq!(l.slot(&[0, 0]).range, Range::for_name("count"));
    assert_eq!(l.doc.lib["Orbit"].inputs[0].sample.value, 9.);
    l.travel(false);
    assert!(l.doc.lib.contains_key(&key));
    assert_eq!(l.root().args[0].op, "Repeat");
    l.travel(true);
    assert_eq!(l.root().at(&[0, 0]).value, 7.);
}
#[test]
fn shared_draft_can_be_canceled_applied_or_localized() {
    let mut l = Lab::default();
    set(&mut l, "Join(Marks(),Orbit(5,64))");
    let original = l.doc.clone();
    let before = l.program.clone();
    assert_eq!(l.doc.uses("Orbit").0, 2);
    let mut root = l.root().clone();
    root.args[0] = l.doc.expand(&root.args[0]);
    let nested = Source {
        root,
        path: vec![0, 0],
        key: "Orbit".into(),
        from_picker: false,
    };
    l.start_edit(nested.clone());
    l.path = vec![1, 1];
    l.step(20.);
    assert_ne!(before.values, l.program.values);
    l.cancel_edit();
    assert_eq!(l.doc, original);
    assert_eq!(l.program, before);
    l.start_edit(nested.clone());
    l.path = vec![1, 1];
    l.step(12.);
    l.publish(false);
    assert_eq!(l.doc.roots, original.roots);
    assert_eq!(
        l.doc.lib["Orbit"].body.as_ref().unwrap().at(&[1, 1]).value,
        12.
    );
    l.travel(false);
    assert_eq!(l.doc, original);
    l.start_edit(nested);
    l.path = vec![1, 1];
    l.step(44.);
    l.publish(true);
    assert_eq!(l.doc.lib["Orbit"], original.lib["Orbit"]);
    assert_eq!(l.root().args[1], original.roots[0].args[1]);
    assert_eq!(l.label(l.root().at(&[0, 0])), "Orbit2");
}
#[test]
fn invalid_shared_changes_keep_last_picture_and_recover() {
    let mut l = Lab::default();
    let committed = l.program.clone();
    l.start_edit(source(&l, &[0]));
    let old = l.program.clone();
    l.replace(recipe("Orbit(9,84)"), "cycle");
    assert!(!l.error.is_empty());
    assert_eq!(l.program, old);
    l.replace(recipe("Disc(35)"), "ok");
    assert!(l.error.is_empty());
    assert_ne!(l.program, old);
    l.cancel_edit();
    assert_eq!(l.program, committed);
}
#[test]
fn optional_inputs_keep_existing_nested_calls_renderable() {
    let mut l = Lab::default();
    set(&mut l, "Join(Marks(),Orbit(5,64))");
    l.start_edit(source(&l, &[1]));
    let mut draft = l.doc.clone();
    draft.expose(
        "Orbit",
        &[1, 1],
        Input::new("height", Number, Node::number(0.)),
    );
    assert!(l.commit(draft, vec![1, 1], "added"));
    l.publish(false);
    assert!(l.error.is_empty());
    assert_eq!(l.root().args[1].args.len(), 3);
    assert_eq!(
        l.doc.lib["Marks"].body.as_ref().unwrap().args[0].args.len(),
        3
    );
}
#[test]
fn scoped_repeat_and_time_are_live_after_extraction() {
    let mut l = Lab::default();
    set(&mut l, "Repeat(4,Move(Times(Index(),10),Time(),Disc(14)))");
    l.path = vec![1];
    l.buffer = "Orbiting".into();
    l.save();
    assert_eq!(l.selected().args, [recipe("Index()"), recipe("Time()")]);
    assert!(l.program.code.contains("f32(idx"));
    assert!(l.program.code.contains("t *"));
    l.expand(&source(&l, &[1]));
    assert_eq!(l.root().at(&[1, 0, 0]).op, "Index");
}
#[test]
fn wrapper_replacement_and_slots_preserve_the_supplied_branch() {
    let mut l = Lab::default();
    assert_eq!(l.choices(Action::Wrap, "Cut"), [0, 1]);
    assert!(l.choices(Action::Wrap, "Disc").is_empty());
    let original = l.root().clone();
    let (d, p) = l.offer(Action::Wrap, "Cut", 1);
    l.commit(d, p, "wrap");
    assert_eq!(l.wrapper(l.root()), Some(1));
    use_at(&mut l, &[], Action::Swap, "Spin");
    assert_eq!(l.root().args[1], original);
    use_at(&mut l, &[0], Action::Wrap, "Times");
    assert_eq!(l.root().at(&[0, 0]).value, 24.);
    assert!(l.choices(Action::Replace, "Eye").is_empty());
}
#[test]
fn siblings_offsets_full_groups_and_independent_styles() {
    let mut l = Lab::default();
    set(&mut l, "Tile(136,82)");
    use_at(&mut l, &[], Action::Add, "Diamond");
    use_at(&mut l, &[1], Action::Wrap, "Mint");
    use_at(&mut l, &[], Action::Add, "Ring");
    let initial = l.root().clone();
    use_at(&mut l, &[0], Action::Wrap, "Rose");
    assert_eq!(l.root().args[1..], initial.args[1..]);
    use_at(&mut l, &[], Action::Add, "Disc");
    let four = l.root().clone();
    assert_eq!(four.args.len(), 4);
    assert_eq!(four.args[1].op, "Mint");
    use_at(&mut l, &[1, 0, 2], Action::Wrap, "Spin");
    use_at(&mut l, &[1], Action::Wrap, "Glow");
    assert_eq!(l.root().args[2..], four.args[2..]);
    l.travel(false);
    l.travel(false);
    assert_eq!(*l.root(), four);
    for _ in 0..5 {
        use_at(&mut l, &[], Action::Add, "Ring");
    }
    assert_eq!(l.root().args[0].args.len(), 8);
}
#[test]
fn plain_geometry_two_eyes_and_remove_either() {
    let mut l = Lab::default();
    for shape in ["Disc(90)", "Tile(100,45)", "Diamond(45,34)", "Ring(52,6)"] {
        set(&mut l, shape);
        let side = l.program.code.split("fn right_form").next().unwrap();
        for implicit in ["surface(", "iris(", "sin(", "paint("] {
            assert!(!side.contains(implicit));
        }
    }
    set(&mut l, "Disc(90)");
    for _ in 0..2 {
        use_at(&mut l, &[], Action::Add, "Eye");
    }
    let both = l.program.clone();
    for _ in 0..2 {
        l.path = vec![1, 2];
        let (d, p) = l.remove().unwrap();
        l.commit(d, p, "remove");
    }
    assert_eq!(l.root().op, "Disc");
    l.travel(false);
    l.travel(false);
    assert_eq!(l.program, both);
}
#[test]
fn jelly_local_structure_motion_and_finish_are_independent() {
    let mut l = Lab {
        side: 1,
        ..default()
    };
    l.expand(&source(&l, &[]));
    let mut arm = vec![];
    l.root().walk(&mut vec![], &mut |p, n| {
        if n.op == "Arms" {
            arm = p.clone()
        }
    });
    l.expand(&source(&l, &arm));
    assert_eq!(l.selected().op, "Fan");
    let shader = l.program.code.clone();
    for (p, value) in [(&[0][..], 9.), (&[2][..], 1.), (&[3, 1][..], 8.)] {
        l.path = [arm.as_slice(), p].concat();
        l.step(value);
    }
    assert_eq!(l.program.code, shader);
    assert_eq!(l.doc.lib["Arms"].body.as_ref().unwrap().args[0].value, 5.);
}

#[test]
fn reject_unused_dependency_cycles_and_limit_expansion() {
    let mut d = Doc::default();
    d.lib.get_mut("Halo").unwrap().body = Some(recipe("Sparks(5)"));
    d.lib.get_mut("Sparks").unwrap().body = Some(recipe("Halo(33)"));
    assert!(d.render().is_err());
    let mut deep = Doc::default();
    for _ in 0..45 {
        deep.roots[1] = Node::call("Glow", vec![deep.roots[1].clone()]);
    }
    assert!(deep.render().is_err());
}

#[test]
fn nested_draft_highlights_and_updates_only_the_preview_call() {
    let mut l = Lab::default();
    set(&mut l, "Join(Orbit(9,84),Orbit(5,72))");
    l.start_edit(source(&l, &[0]));
    let before = l.program.clone();
    l.path = vec![1, 1];
    l.step(20.);
    assert_eq!(l.program.code, before.code);
    assert_eq!(
        l.program
            .values
            .iter()
            .zip(&before.values)
            .filter(|(a, b)| a != b)
            .count(),
        1
    );
    l.publish(false);
    assert_eq!(l.doc.uses("Orbit").0, 2);
}

#[test]
fn saved_recipe_survives_undoing_its_dependencies() {
    let mut l = Lab::default();
    l.start_edit(source(&l, &[0]));
    let mut draft = l.doc.clone();
    draft.expose(
        "Orbit",
        &[1, 1],
        Input::new("height", Number, Node::number(0.)),
    );
    assert!(l.commit(draft, vec![1, 1], "added"));
    l.publish(false);
    let mut d = l.doc.clone();
    let key = d.new_key();
    let mut copy = d.lib["Orbit"].clone();
    copy.name = "Other".into();
    d.lib.insert(key.clone(), copy);
    l.commit(d, vec![], "duplicate");
    use_at(&mut l, &[1], Action::Replace, &key);
    l.path.clear();
    l.buffer = "Pair".into();
    l.save();
    let saved = l.root().op.clone();
    while !l.history.past.is_empty() {
        l.travel(false);
        l.doc.validate_recipes().unwrap();
        assert_ne!(saved, l.doc.new_key());
    }
    use_at(&mut l, &[], Action::Replace, &saved);
    assert_eq!(l.root().op, saved);
}

#[test]
fn duplicate_at_name_limit_still_suggests_a_free_name() {
    let d = Doc::default();
    let name = "a".repeat(30);
    assert!(d.available(&name));
    assert!(d.available(&d.fresh(&name)));
}

#[test]
fn match_original_source_and_constraints() {
    for (input, key, want) in [
        ("Tile(50, 9)", "Orbit", "Orbit(9, 50)"),
        (
            "Turn(-32 + sin(t), Disc(9))",
            "Repeat",
            "Repeat(5, Disc(9))",
        ),
        ("Tile(9.5, 6 + 2)", "Orbit", "Orbit(6 + 2, 9.5)"),
        (
            "Turn(-32,\n  Tile(  90 + 5 * sin(t), 12 )\n)",
            "Spin",
            "Spin(-32,\n  Tile(  90 + 5 * sin(t), 12 )\n)",
        ),
        ("Turn(-32, Tile(44, 9))", "Repeat", "Repeat(5, Tile(44, 9))"),
        (
            "Spin(22, Move(30, 0, Tile(45, 37)))",
            "Turn",
            "Turn(22, Move(30, 0, Tile(45, 37)))",
        ),
        (
            "Halo(38 + 8 * sin(3.0 * t))",
            "Ring",
            "Ring(38 + 8 * sin(3.0 * t), 4)",
        ),
        (
            "Gold(Tile(60, 12))",
            "Color",
            "Color(0.1, 0.8, 0.7, Tile(60, 12))",
        ),
    ] {
        let mut l = Lab::default();
        l.input_text(input.into(), 0., true);
        assert!(l.text().error.is_none());
        l.begin_replace();
        l.trial(key);
        assert_eq!(l.text().raw, want);
        l.finish_replace(true);
        assert_eq!(l.text().raw, input);
    }
}
#[test]
fn domain_errors_are_local_and_small_traces_stay_readable() {
    let mut l = Lab::default();
    l.input_text(
        "Join(Disc(38 + 0.02 * sin(3.0 * t)), Tile(20 / sin(t), 8))".into(),
        0.,
        true,
    );
    assert!(l.program.code.contains("visible_if("));
    l.path = vec![0, 0, 1, 1];
    let trace = l.trace();
    assert!(trace.label.contains("37.98…38.02"), "{}", trace.label);
    l.input_text("Turn(30 * sin(125.66 * t), Tile(90, 12))".into(), 0., true);
    l.path = vec![0, 1];
    assert!(l.trace().label.contains("Fast motion"));
}
#[test]
fn reorder_uses_actual_sibling_text_and_can_cancel() {
    let mut l = Lab::default();
    l.select(vec![1]);
    l.reorder(0);
    assert_eq!(
        l.text().raw,
        "Join(\n  Sparks(9),\n  Orbit(9, 84),\n  Halo(38 + 8 * sin(3.0 * t))\n)"
    );
    l.travel(false);
    assert_eq!(l.text().raw, syntax::START);
}
#[test]
fn exact_invalid_text_keeps_picture_and_typed_argument_hints() {
    let mut l = Lab::default();
    let before = l.program.clone();
    l.input_text("Move(31,\n  0, Til".into(), 0., true);
    assert_eq!(l.program, before);
    assert!(l.text().error.is_some());
    let hint = l.hint(l.text().raw.len());
    assert!(hint.label.contains("part"));
    assert!(hint.items.contains(&"Tile".to_owned()));
    l.input_text("Move(31,\n  0, Tile(10,11))".into(), 1., false);
    l.travel(false);
    assert_eq!(l.text().raw, "Move(31,\n  0, Til");
}
