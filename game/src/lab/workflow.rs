use super::*;
use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, vec2};

struct View {
    lab: Lab,
    ctx: Context,
    width: f32,
}
impl Default for View {
    fn default() -> Self {
        Self {
            lab: {
                let mut lab = Lab::default();
                lab.open_expression();
                lab
            },
            ctx: Context::default(),
            width: 410.,
        }
    }
}
impl View {
    fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.width, 700.))),
            events,
            ..default()
        };
        self.ctx
            .run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| self.lab.panel(ui));
            })
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().into(), t.visual_bounding_rect().center()))
                }
                _ => None,
            })
            .collect()
    }
    fn pos(&mut self, name: &str) -> Pos2 {
        self.frame(vec![]);
        let labels = self.frame(vec![]);
        labels
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("missing {name}: {labels:?}"))
            .1
    }
    fn press(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: default(),
            },
        ]);
    }
    fn click(&mut self, name: &str) {
        let pos = self.pos(name);
        self.press(pos, true);
        self.press(pos, false);
    }
    fn choose_unit(&mut self, current: &str, query: &str) {
        self.click(current);
        self.frame(vec![]);
        self.type_word(query);
        self.key(egui::Key::Enter);
        self.frame(vec![]);
    }
    fn clicks(&mut self, names: &[&str]) {
        for name in names {
            self.click(name)
        }
    }
}
#[test]
fn same_frame_shortcuts_use_the_modifiers_at_keydown() {
    use bevy::{
        input::{
            ButtonState,
            keyboard::{Key, KeyCode, KeyboardFocusLost, KeyboardInput},
        },
        prelude::{App, IntoScheduleConfigs, Messages, PreUpdate},
    };
    use bevy_egui::{EguiClipboard, EguiContext, input::*};

    let mut app = App::new();
    app.add_message::<KeyboardInput>()
        .add_message::<KeyboardFocusLost>()
        .add_message::<EguiInputEvent>()
        .init_resource::<EguiClipboard>()
        .init_resource::<ModifierKeysState>()
        .init_resource::<WindowToEguiContextMap>()
        .add_systems(
            PreUpdate,
            (
                write_modifiers_keys_state_system,
                crate::keyboard::ordered_keys,
            )
                .chain(),
        );
    let window = app.world_mut().spawn_empty().id();
    let context = app.world_mut().spawn(EguiContext::default()).id();
    app.world_mut()
        .resource_mut::<WindowToEguiContextMap>()
        .window_to_contexts
        .entry(window)
        .or_default()
        .insert(context);
    let mut v = View::default();
    v.frame(vec![]);
    v.type_word("Circle");
    v.frame(vec![]);
    let (cmd, code) = if cfg!(target_os = "macos") {
        (Key::Super, KeyCode::SuperLeft)
    } else {
        (Key::Control, KeyCode::ControlLeft)
    };
    let mut keys = |letter: &str, physical, shift, adjacent| {
        let mut press = |logical_key, key_code, down| {
            app.world_mut().write_message(KeyboardInput {
                window,
                logical_key,
                key_code,
                text: None,
                repeat: false,
                state: if down {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                },
            });
        };
        press(cmd.clone(), code, true);
        if shift {
            press(Key::Shift, KeyCode::ShiftLeft, true);
        }
        for down in [true, false] {
            press(Key::Character(letter.into()), physical, down);
        }
        if shift {
            press(Key::Shift, KeyCode::ShiftLeft, false);
        }
        press(cmd.clone(), code, false);
        if adjacent {
            press(Key::Character("7".into()), KeyCode::Digit7, true);
        }
        app.update();
        app.world_mut()
            .resource_mut::<Messages<EguiInputEvent>>()
            .drain()
            .map(|m| m.event)
            .collect::<Vec<_>>()
    };
    v.frame(keys("a", KeyCode::KeyA, false, false));
    assert_eq!(v.expression(), "Circle");
    v.frame(vec![Event::Text("Rect".into())]);
    assert_eq!(v.expression(), "Rect");
    v.frame(keys("z", KeyCode::KeyZ, false, false));
    assert_eq!(v.expression(), "Circle");
    v.frame(keys("Z", KeyCode::KeyZ, true, false));
    assert_eq!(v.expression(), "Rect");
    v.frame(keys("a", KeyCode::KeyA, false, true));
    assert_eq!(v.expression(), "7");
    for (letter, code, want) in [
        ("c", KeyCode::KeyC, Event::Copy),
        ("x", KeyCode::KeyX, Event::Cut),
    ] {
        let events = keys(letter, code, false, false);
        assert!(events.contains(&want));
        assert!(!events.iter().any(|e| matches!(e, Event::Text(_))));
    }
}

#[test]
fn expression_mouse_then_keyboard() {
    let mut v = View::default();
    let original = v.lab.program.clone();
    v.clicks(&["○ Circle", "Circle", "Wrap", "Translate"]);
    assert_eq!(
        v.lab.editors[v.lab.side].as_ref().unwrap().source(),
        "Translate(Circle, vec2(0.0, 0.0))"
    );
    v.click("Clear");
    v.click("○ Circle");
    v.click("Circle");
    v.frame(vec![Event::Text("rc".into())]);
    assert_eq!(v.lab.editors[v.lab.side].as_ref().unwrap().source(), "rc");
    v.frame(vec![Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: default(),
    }]);
    assert_eq!(v.lab.editors[v.lab.side].as_ref().unwrap().source(), "Rect");
    v.click("Duel");
    assert_eq!(v.lab.program, original);
}

#[test]
fn expression_drag_fold_and_restore() {
    let mut v = View::default();
    v.clicks(&["Example"]);
    v.frame(vec![]);
    let editor = v.lab.editors[v.lab.side].as_ref().unwrap();
    let old = editor.source().to_owned();
    let p = editor.points[old.find("2.0").unwrap() + 1];
    let program = v.lab.program.clone();
    v.press(p, true);
    let end = p + vec2(40., 0.);
    v.frame(vec![Event::PointerMoved(end)]);
    v.press(end, false);
    assert_eq!(v.lab.program.code, program.code);
    assert_ne!(v.lab.program.values, program.values);
    v.click("Undo");
    v.frame(vec![]);
    let editor = v.lab.editors[v.lab.side].as_ref().unwrap();
    assert_eq!(editor.source(), old);
    let p = editor.points[old.find("sin(").unwrap() + 3];
    v.press(p, true);
    v.press(p, false);
    let labels = v.frame(vec![]);
    assert!(
        labels.iter().any(|(s, _)| s.contains("sin(…)")),
        "{labels:?}"
    );
    assert_eq!(v.lab.editors[v.lab.side].as_ref().unwrap().source(), old);
}

#[test]
fn expression_hints_values_popup_and_scrub() {
    let mut v = View::default();
    v.clicks(&["Example", "Hints"]);
    v.frame(vec![]);
    let token = |v: &View, name: &str| {
        let e = v.lab.editors[v.lab.side].as_ref().unwrap();
        e.points[e.source().find(name).unwrap() + 1]
    };
    let point = token(&v, "vec2");
    let labels = v.frame(vec![Event::PointerMoved(point)]);
    assert!(
        labels
            .iter()
            .any(|(s, _)| s.starts_with("Index 0   (") && s.contains("Index 2")),
        "{labels:?}"
    );
    let sin = token(&v, "sin");
    assert!(
        v.frame(vec![Event::PointerMoved(sin)])
            .iter()
            .any(|(s, _)| s.starts_with("Index 0   "))
    );
    v.press(sin, true);
    v.press(sin, false);
    let labels = v.frame(vec![]);
    assert!(labels.iter().any(|(s, _)| s == "x: "));
    assert!(
        labels
            .iter()
            .any(|(s, pos)| s == "Wrap" && (pos.y - sin.y).abs() < 100.),
        "{labels:?}"
    );
    assert_eq!(token(&v, "sin"), sin);
    let p = token(&v, "2.0");
    v.press(p, true);
    for x in [20., 45., 90.] {
        let labels = v.frame(vec![Event::PointerMoved(p + vec2(x, 0.))]);
        let e = v.lab.editors[v.lab.side].as_ref().unwrap();
        assert!(!e.selection_visible);
        assert!(labels.iter().any(|(s, _)| s == "x: "));
    }
    v.press(p + vec2(90., 0.), false);
    assert!(
        v.lab.editors[0]
            .as_ref()
            .unwrap()
            .source()
            .contains("3.8 * sin")
    );
    v.click("Undo");
    assert!(
        v.lab.editors[0]
            .as_ref()
            .unwrap()
            .source()
            .contains("2.0 * sin")
    );
}

impl View {
    fn key(&mut self, key: egui::Key) {
        self.chord(key, default());
    }
    fn chord(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame(vec![event(true), event(false)]);
    }
    fn type_word(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())]);
    }
    fn expression(&self) -> &str {
        self.lab.editors[self.lab.side].as_ref().unwrap().source()
    }
}
#[test]
fn keyboard_expression_walk() {
    use egui::Key::*;
    let mut v = View::default();
    v.frame(vec![]);
    v.type_word("cir");
    v.key(Enter);
    assert_eq!(v.expression(), "Circle");
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.key(ArrowDown);
    v.key(Enter);
    v.type_word("tr");
    v.key(Enter);
    assert_eq!(v.expression(), "Translate(Circle, vec2(0.0, 0.0))");
    v.frame(vec![]);
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.type_word("w");
    v.type_word("sin");
    v.key(Enter);
    assert_eq!(v.expression(), "Translate(Circle, vec2(sin(0.0), 0.0))");
    v.type_word("tm");
    v.key(Enter);
    assert!(v.expression().contains("sin(Time)"), "{}", v.expression());
    v.frame(vec![]);
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.type_word("w");
    v.type_word("mul");
    v.key(Enter);
    assert!(
        v.expression().contains("2.0 * sin(Time)"),
        "{}",
        v.expression()
    );
    v.frame(vec![]);
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.type_word("w");
    v.type_word("rpt");
    v.key(Enter);
    assert!(v.expression().starts_with("Repeat("), "{}", v.expression());
    v.frame(vec![]);
    v.key(Tab);
    v.type_word("idx");
    v.key(Enter);
    assert!(v.expression().contains("Index"), "{}", v.expression());
    v.frame(vec![]);
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.type_word("a");
    v.type_word("rc");
    v.key(Enter);
    assert!(
        v.expression().starts_with("Combine(") && v.expression().contains("Rect"),
        "{}",
        v.expression()
    );
    let saved = v.expression().to_owned();
    v.chord(Enter, egui::Modifiers::COMMAND);
    v.key(ArrowDown);
    v.key(Escape);
    assert_eq!(v.expression(), saved);
    v.key(F4);
    assert!(!v.lab.open);
}

#[test]
fn action_menu_keeps_vertical_order_and_keyboard_focus() {
    use egui::Key::*;
    for width in [340., 410.] {
        let mut v = View { width, ..default() };
        v.frame(vec![]);
        v.type_word("cir");
        v.key(Enter);
        v.frame(vec![]);
        v.key(F6);
        let labels = v.frame(vec![]);
        let row = |name: &str| labels.iter().find(|(s, _)| s == name).unwrap().1.y;
        assert!(row("Replace") < row("Wrap") && row("Wrap") < row("Add"));
        v.key(ArrowDown);
        v.key(Enter);
        v.type_word("rpt");
        v.key(Enter);
        assert_eq!(v.expression(), "Repeat(Circle, 3)");
        v.frame(vec![]);
        v.key(F6);
        v.key(F6);
        v.key(ArrowUp);
        v.key(Enter);
        assert!(v.frame(vec![]).iter().any(|(s, _)| s.contains("Repeat(…)")));
        v.key(F6);
        v.key(ArrowUp);
        v.key(Enter);
        assert!(
            v.frame(vec![])
                .iter()
                .any(|(s, _)| s.contains("Repeat(Circle, 3)"))
        );
    }
}

#[test]
fn drafts_survive_switching_sides_and_reopening_the_lab() {
    let mut v = View::default();
    v.frame(vec![]);
    v.click("○ Circle");
    assert_eq!(v.expression(), "Circle");
    v.click("Right");
    assert_eq!(v.expression(), "");
    v.click("□ Rect");
    assert_eq!(v.expression(), "Rect");
    v.click("Left");
    assert_eq!(v.expression(), "Circle");
    v.click("Duel");
    assert!(!v.lab.open);
    v.lab.open_expression();
    v.frame(vec![]);
    assert_eq!(v.expression(), "Circle");
    v.click("Right");
    assert_eq!(v.expression(), "Rect");
}

#[test]
fn rose_is_editable_and_loading_it_is_undoable() {
    let mut v = View::default();
    v.click("○ Circle");
    v.choose_unit("Units", "rose");
    v.click("Hints");
    let labels = v.frame(vec![]);
    let original = v.lab.program.clone();
    assert!(original.code.contains("outline("), "{}", v.expression());
    for name in ["size: ", "radians: ", "thickness: "] {
        assert!(labels.iter().any(|(s, _)| s == name), "{name} {labels:?}");
    }
    let source = v.expression().to_owned();
    let e = v.lab.editors[0].as_ref().unwrap();
    let thickness = labels.iter().find(|(s, _)| s == "thickness: ").unwrap().1;
    let value = e.points[source.find("1.0").unwrap() + 1];
    assert!((thickness.y - value.y).abs() < 5. && thickness.x < value.x);
    let p = e.points[source.find("0.1").unwrap() + 1];
    v.press(p, true);
    let end = p + vec2(25., 0.);
    v.frame(vec![Event::PointerMoved(end)]);
    v.press(end, false);
    v.frame(vec![]);
    assert_eq!(v.lab.program.code, original.code);
    assert_ne!(v.lab.program.values, original.values);
    v.click("Undo");
    assert_eq!(v.lab.program, original);
    v.click("Undo");
    assert_eq!(v.expression(), "Circle");
    v.click("Redo");
    assert_eq!(v.expression(), source);
}

#[test]
fn copied_expression_keeps_the_destination_owner() {
    let mut v = View::default();
    let hover = |v: &mut View, hex: &str| {
        v.frame(vec![]);
        let e = v.lab.editors[v.lab.side].as_ref().unwrap();
        let p = e.points[e.source().find("UnitColor").unwrap() + 2];
        let labels = v.frame(vec![Event::PointerMoved(p)]);
        assert!(labels.iter().any(|(s, _)| s == hex), "{labels:?}");
    };
    v.choose_unit("Units", "rose");
    hover(&mut v, "#EF6C00");
    let rose = v.expression().to_owned();
    let orange = v.lab.program.clone();
    v.choose_unit("Rose", "fght");
    hover(&mut v, "#B86125");
    let fighter = v.lab.program.clone();
    assert!(fighter.code.contains("outline("));
    v.chord(egui::Key::A, egui::Modifiers::COMMAND);
    assert!(
        v.lab.editors[0].as_ref().unwrap().selection_visible,
        "focus {:?}",
        v.ctx.memory(|m| m.focused())
    );
    v.frame(vec![Event::Paste(rose.clone())]);
    hover(&mut v, "#B86125");
    assert_eq!(v.expression(), rose);
    assert_eq!(v.lab.program.code, orange.code);
    assert_ne!(v.lab.program.values, orange.values);
    v.click("Undo");
    assert_eq!(v.lab.program, fighter);
    v.click("Undo");
    assert_eq!(v.lab.program, orange);
    v.click("Redo");
    assert_eq!(v.lab.program, fighter);
}

#[test]
fn units_menu_supports_pointer_filter_and_arrow_selection() {
    let mut v = View::default();
    v.click("Units");
    v.click("Almsgiver");
    assert!(v.expression().contains("Disk("));
    v.click("Almsgiver");
    v.frame(vec![]);
    v.type_word("ba");
    v.key(egui::Key::ArrowDown);
    v.key(egui::Key::Enter);
    v.frame(vec![]);
    assert!(
        v.expression().contains("LinearGradient("),
        "{}",
        v.expression()
    );
    v.click("Undo");
    assert!(v.expression().contains("Disk("));
    assert!(!v.expression().contains("LinearGradient("));
}

#[test]
fn gradient_owner_color_hover_and_copy_keep_destination_owner() {
    let mut v = View::default();
    v.choose_unit("Units", "balista");
    assert!(v.expression().contains("LinearGradient("));
    v.frame(vec![]);
    let e = v.lab.editors[v.lab.side].as_ref().unwrap();
    let rgba_pos = e.points[e.source().find("Rgba").unwrap() + 1];
    let labels = v.frame(vec![Event::PointerMoved(rgba_pos)]);
    assert!(labels.iter().any(|(s, _)| s == "#FFFFFFFF"), "{labels:?}");
    let balista = v.expression().to_owned();
    let balista_prog = v.lab.program.clone();

    v.choose_unit("Balista", "rose");
    v.chord(egui::Key::A, egui::Modifiers::COMMAND);
    v.frame(vec![Event::Paste(balista.clone())]);
    assert_eq!(v.expression(), balista);
    assert_eq!(v.lab.program.code, balista_prog.code);
    assert_ne!(v.lab.program.values, balista_prog.values);
}

#[test]
fn gallery_filters_loads_persists_edits_and_resets() {
    let mut lab = Lab::default();
    let ctx = Context::default();
    lab.open_gallery();
    let run_gallery = |ctx: &Context, lab: &mut Lab, width: f32, events: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 640.))),
            events,
            ..default()
        };
        ctx.run(input, |ctx| gallery::ui(ctx, lab))
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().into(), t.visual_bounding_rect().center()))
                }
                _ => None,
            })
            .collect::<Vec<(String, Pos2)>>()
    };

    // Full gallery renders live tiles and all 101 match unfiltered.
    assert_eq!(
        gallery::filtered_heroes(&lab.gallery_state, &lab.hero_drafts).len(),
        VISUALS.len()
    );
    let _ = run_gallery(&ctx, &mut lab, 960., vec![]);
    let labels = run_gallery(&ctx, &mut lab, 960., vec![]);
    assert!(!lab.gallery_state.visible_tiles.is_empty());
    assert!(labels.iter().any(|(s, _)| s == "Absolver"));

    // Filter by rarity and house narrows results cleanly.
    lab.gallery_state.rarity = Some(3);
    let legendaries = gallery::filtered_heroes(&lab.gallery_state, &lab.hero_drafts);
    assert!(!legendaries.is_empty() && legendaries.iter().all(|(_, v)| v.rarity == 3));
    lab.gallery_state.rarity = None;
    lab.gallery_state.house = Some("Druids");
    let druids = gallery::filtered_heroes(&lab.gallery_state, &lab.hero_drafts);
    assert!(!druids.is_empty() && druids.iter().all(|(_, v)| v.house == "Druids"));
    lab.gallery_state.house = None;

    // Clicking Rose opens her in the editor on the active side.
    lab.gallery_state.query = "rose".into();
    let _ = run_gallery(&ctx, &mut lab, 960., vec![]);
    let labels = run_gallery(&ctx, &mut lab, 960., vec![]);
    let rose_pos = labels
        .iter()
        .find(|(s, _)| s == "Rose")
        .expect("Rose tile missing")
        .1;
    let click = |pressed| {
        vec![
            Event::PointerMoved(rose_pos),
            Event::PointerButton {
                pos: rose_pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: default(),
            },
        ]
    };
    let _ = run_gallery(&ctx, &mut lab, 960., click(true));
    let _ = run_gallery(&ctx, &mut lab, 960., click(false));
    assert!(!lab.gallery);
    assert_eq!(lab.side_owner(lab.side).unwrap().name, "Rose");

    // Editing Rose saves a per-hero draft and marks her gallery shader dirty.
    let mut v = View {
        lab,
        ctx: Context::default(),
        width: 410.,
    };
    v.frame(vec![]);
    let original_rose = v.expression().to_owned();
    v.chord(egui::Key::A, egui::Modifiers::COMMAND);
    v.frame(vec![Event::Paste("Color(Disk(0.8), UnitColor)".into())]);
    v.frame(vec![]);
    assert!(v.lab.hero_drafts.contains_key("Rose"));
    assert!(
        v.lab
            .dirty_gallery_heroes
            .contains(&expression_editor::visual_index("Rose").unwrap())
    );

    // Switching to Fighter then re-opening Rose from the gallery restores Rose's edited draft.
    let fighter_idx = expression_editor::visual_index("Fighter").unwrap();
    let rose_idx = expression_editor::visual_index("Rose").unwrap();
    v.lab.open_hero(fighter_idx);
    v.frame(vec![]);
    assert_eq!(v.lab.side_owner(v.lab.side).unwrap().name, "Fighter");
    v.lab.open_hero(rose_idx);
    v.frame(vec![]);
    assert_eq!(v.expression(), "Color(Disk(0.8), UnitColor)");

    // Clicking Reset restores the original 2024 source and clears the draft.
    v.click("Reset");
    v.frame(vec![]);
    assert_eq!(v.expression(), original_rose);
    assert!(!v.lab.hero_drafts.contains_key("Rose"));

    // 320px narrow viewport renders at least 2 columns of visible tiles without panicking.
    v.lab.open_gallery();
    v.lab.gallery_state.query.clear();
    let _ = run_gallery(&ctx, &mut v.lab, 320., vec![]);
    let _ = run_gallery(&ctx, &mut v.lab, 320., vec![]);
    assert!(v.lab.gallery_state.visible_tiles.len() >= 4);
}
