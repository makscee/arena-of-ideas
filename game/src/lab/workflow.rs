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
            lab: Lab::default(),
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
        if (matches!(self.lab.menus.last(), Some(Menu::Pick(_))) || name == "+")
            && let Some((_, pos)) = labels.iter().find(|(n, _)| n == name)
        {
            return *pos;
        }
        for (r, p) in &self.lab.code.hits {
            let span = &self.lab.text().spans[p];
            if &self.lab.text().raw[span.token.clone()] == name {
                return r.center();
            }
        }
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
    fn clicks(&mut self, names: &[&str]) {
        for name in names {
            self.click(name)
        }
    }
}
#[test]
fn orbit_walk() {
    let mut v = View::default();
    v.clicks(&[
        "Orbit",
        "Source",
        "Repeat",
        "Back",
        "Expand",
        "9",
        "−",
        "−",
        "Close",
        "Repeat",
        "Save as…",
        "count 7",
        "Save & collapse",
        "Undo",
    ]);
    v.pos("Repeat");
    v.pos("7");
    v.clicks(&[
        "Redo", "Orbit2", "Wrap", "Spin", "Use", "Join", "Add", "Ring", "Use",
    ]);
    for label in ["Spin", "Orbit2", "Sparks", "Halo", "Ring"] {
        v.pos(label);
    }
}

#[test]
fn scrub_owns_the_pointer_until_release() {
    let mut v = View::default();
    let start = v.pos("9");
    let program = v.lab.program.clone();
    v.press(start, true);
    v.frame(vec![Event::PointerMoved(start - vec2(40., 0.))]);
    assert_eq!(v.lab.program.code, program.code);
    assert_ne!(v.lab.program.values, program.values);
    assert!(v.ctx.memory(|m| m.focused().is_none()));
    v.frame(vec![Event::PointerMoved(start)]);
    v.press(start, false);
    assert_eq!(v.lab.program, program);
    assert!(!v.frame(vec![]).iter().any(|(n, _)| n == "Set value"));
    v.press(start, true);
    v.frame(vec![Event::PointerMoved(start - vec2(20., 0.))]);
    v.frame(vec![Event::WindowFocused(false)]);
    v.press(start - vec2(20., 70.), false);
    assert_eq!(v.lab.program, program);
}

#[test]
fn edit_or_cancel_with_a_narrow_touch_layout() {
    let mut v = View {
        width: 344.,
        ..default()
    };
    let pos = v.pos("9");
    let before = v.lab.program.clone();
    v.press(pos, true);
    v.frame(vec![Event::PointerMoved(pos - vec2(2., 65.))]);
    v.press(pos - vec2(2., 65.), false);
    assert_eq!(v.lab.program, before);
    assert!(v.lab.menus.is_empty());
    v.press(pos, true);
    v.frame(vec![Event::PointerMoved(pos - vec2(35., 0.))]);
    v.frame(vec![Event::WindowFocused(false)]);
    assert_eq!(v.lab.program, before);
    assert!(v.lab.menus.is_empty());
    v.press(pos, false);
    v.press(pos, true);
    for dx in 1..=20 {
        v.frame(vec![Event::PointerMoved(pos - vec2(dx as f32, 0.))]);
    }
    v.press(pos - vec2(20., 0.), false);
    assert_eq!(v.lab.root().at(&[0, 0]).value, 7.);
    assert_eq!(v.lab.history.past.len(), 1);
    v.click("Undo");
    assert_eq!(v.lab.program, before);
    v.clicks(&["9", "Set value", "4", "0", "Apply"]);
    assert!(!v.lab.error.is_empty());
    assert_eq!(v.lab.program, before);
    v.clicks(&["Clear", "7", "Apply"]);
    assert_eq!(v.lab.root().at(&[0, 0]).value, 7.);
    v.clicks(&[
        "Orbit",
        "Expand",
        "Repeat",
        "Save as…",
        "count 7",
        "Save & collapse",
    ]);
    v.pos("Orbit2");
}
#[test]
fn preview_cancel_and_scalar_unwrap_are_exact() {
    let mut v = View::default();
    let before = v.lab.program.clone();
    v.clicks(&["9", "Wrap", "Times"]);
    assert_ne!(v.lab.program, before);
    v.click("Back");
    assert_eq!(v.lab.program, before);
    v.clicks(&["Wrap", "Times", "Use", "Times", "Unwrap"]);
    assert_eq!(v.lab.program, before);
    v.clicks(&["Orbit", "Wrap", "Spin", "Close"]);
    assert_eq!(v.lab.program, before);
}
#[test]
fn source_is_read_only_until_explicit_apply() {
    let mut v = View::default();
    let before = v.lab.doc.clone();
    v.clicks(&["Orbit", "Source", "Repeat", "Back", "Close"]);
    assert_eq!(v.lab.doc, before);
    v.clicks(&[
        "Orbit",
        "Source",
        "Edit definition",
        "38",
        "+",
        "Close",
        "Cancel",
    ]);
    assert_eq!(v.lab.doc, before);
    v.clicks(&[
        "Orbit",
        "Source",
        "Edit definition",
        "38",
        "+",
        "Close",
        "Apply to 1 use",
    ]);
    assert_ne!(v.lab.doc, before);
    v.click("Undo");
    assert_eq!(v.lab.doc, before);
}

#[test]
fn single_frame_tap_and_round_trip_drag() {
    let mut v = View::default();
    let p = v.pos("9");
    let press = |pressed| Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed,
        modifiers: default(),
    };
    v.frame(vec![Event::PointerMoved(p), press(true), press(false)]);
    v.pos("Set value");
    v.click("Close");
    v.press(p, true);
    v.frame(vec![
        Event::PointerMoved(p + vec2(65., 0.)),
        Event::PointerMoved(p),
        press(false),
    ]);
    assert!(v.lab.menus.is_empty());
    assert_eq!(v.lab.root().at(&[0, 0]).value, 9.);
}
#[test]
fn narrow_save_history_and_picker_with_many_items() {
    let mut v = View {
        width: 330.,
        ..default()
    };
    for i in 0..120 {
        let mut copy = v.lab.doc.lib["Orbit"].clone();
        copy.name = format!("Wheel{i}");
        copy.group = "Mine";
        v.lab.doc.lib.insert(format!("wheel{i}"), copy);
    }
    v.clicks(&[
        "Orbit",
        "Expand",
        "Repeat",
        "Save as…",
        "count 9",
        "Save & collapse",
        "Undo",
        "Undo",
    ]);
    assert!(v.lab.doc.lib.values().any(|s| s.name == "Orbit2"));
    v.clicks(&["Orbit", "Replace", "Mine"]);
    v.lab.search = "wheel112".into();
    v.clicks(&["Wheel112", "Back"]);
    assert_eq!(v.lab.root().args[0].op, "wheel112");
}

#[test]
fn replace_visit_keeps_on_back_and_cancel_preserves_redo() {
    let mut v = View::default();
    let original = v.lab.doc.clone();
    v.clicks(&["Orbit", "Replace", "Rosette", "Halo", "Rosette", "Back"]);
    assert_eq!(v.lab.root().args[0], recipe("Rosette(9,84)"));
    v.pos("Wrap");
    v.click("Undo");
    assert_eq!(v.lab.doc, original);
    v.clicks(&["Orbit", "Replace", "Halo", "Cancel", "Redo"]);
    assert_eq!(v.lab.root().args[0], recipe("Rosette(9,84)"));
}

#[test]
fn paste_edit_invalid_and_repair() {
    let mut v = View::default();
    v.click("Orbit");
    let cmd = egui::Modifiers::COMMAND;
    v.frame(vec![Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: cmd,
    }]);
    v.frame(vec![Event::Paste(
        "Turn(30 * sin(3.0 * t), Tile(90, 12))".into(),
    )]);
    assert_eq!(v.lab.root().op, "Turn");
    let picture = v.lab.program.clone();
    v.frame(vec![Event::Key {
        key: egui::Key::Backspace,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: default(),
    }]);
    assert_eq!(v.lab.program, picture);
    v.frame(vec![Event::Text(")".into())]);
    v.clicks(&["sin", "Replace", "cos", "Back"]);
    assert!(v.lab.program.code.contains("cos("));
}

#[test]
fn vertical_drift_after_capture_and_overtyping() {
    let mut v = View::default();
    let pos = v.pos("84");
    v.press(pos, true);
    v.frame(vec![Event::PointerMoved(pos + vec2(20., 0.))]);
    v.press(pos + vec2(28., 100.), false);
    assert_eq!(v.lab.root().at(&[0, 1]).value, 88.);
    v.frame(vec![Event::Text("7".into())]);
    assert_eq!(v.lab.root().at(&[0, 1]).value, 7.);
    v.clicks(&["Undo", "Undo"]);
    assert_eq!(v.lab.root().at(&[0, 1]).value, 84.);
}

#[test]
fn steps_keep_decimal_places_and_select_for_typing() {
    let mut v = View::default();
    v.clicks(&["3.0", "+", "+"]);
    assert!(
        v.lab.text().raw.contains("sin(3.2 * t)"),
        "{}",
        v.lab.text().raw
    );
    v.frame(vec![Event::Text("7".into())]);
    assert!(v.lab.text().raw.contains("sin(7 * t)"));
}
#[test]
fn replace_an_edited_call_then_type_without_losing_undo() {
    let mut v = View::default();
    v.clicks(&["Halo", "Replace", "Ring", "Back"]);
    assert!(v.lab.text().raw.contains("Ring(38 + 8 * sin(3.0 * t), 4)"));
    v.click("38");
    v.frame(vec![Event::Text("50".into())]);
    assert!(v.lab.text().raw.contains("Ring(50 + 8"));
    v.clicks(&["Undo", "Undo"]);
    assert_eq!(v.lab.text().raw, syntax::START);
}
#[test]
fn format_keeps_signed_formula_and_bracket_grouping() {
    let mut v = View::default();
    v.lab.input_text(
        "Join(Disc(32),Turn(-30 * sin((3.0 + 2) * t), Tile(90, 12)))".into(),
        0.,
        true,
    );
    let before = v.lab.program.clone();
    v.click("Format");
    assert!(v.lab.text().raw.contains("3.0 + 2"));
    assert!(v.lab.text().raw.contains('\n'));
    let parsed = syntax::Text::parse(&v.lab.text().raw, &v.lab.doc.lib, &[])
        .unwrap()
        .1;
    assert_eq!(parsed, *v.lab.root());
    assert_eq!(v.lab.program, before)
}

#[test]
fn undo_during_first_replace_is_one_visit() {
    let mut v = View::default();
    v.clicks(&["Orbit", "Replace", "Rosette", "Undo"]);
    assert_eq!(v.lab.text().raw, syntax::START);
    v.click("Redo");
    assert_eq!(v.lab.text().raw, syntax::START.replace("Orbit", "Rosette"))
}

#[test]
fn folds_are_view_only_and_leave_siblings_editable() {
    let mut v = View::default();
    v.clicks(&["Orbit", "Expand"]);
    let doc = v.lab.doc.clone();
    v.lab.folded.insert(vec![0]);
    v.pos("Sparks");
    assert!(
        !v.lab
            .code
            .hits
            .iter()
            .any(|(_, p)| p.starts_with(&[0]) && p.len() > 1)
    );
    v.click("Sparks");
    assert_eq!(v.lab.doc, doc);
    v.click("Close");
    v.lab.folded.clear();
    v.pos("Tile");
    assert_eq!(v.lab.doc, doc);
}

#[test]
fn mouse_scrub_from_another_caret_owns_even_a_steep_drag() {
    for rise in [0., 100., 170.] {
        let mut v = View::default();
        v.click("Orbit");
        let p = v.pos("84");
        v.press(p, true);
        for i in 1..=10 {
            v.frame(vec![Event::PointerMoved(
                p + vec2(7., rise / 10.) * i as f32,
            )]);
        }
        v.press(p + vec2(70., 100.), false);
        assert_eq!(v.lab.text().raw, syntax::START.replace("84", "94"));
        v.frame(vec![Event::Text("7".into())]);
        assert_eq!(v.lab.text().raw, syntax::START.replace("84", "7"));
        v.clicks(&["Undo", "Undo"]);
        assert_eq!(v.lab.text().raw, syntax::START);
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
    v.click("Orbit");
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
    assert_eq!(v.lab.text().raw, syntax::START);
    v.frame(vec![Event::Text("Disc(30)".into())]);
    assert_eq!(v.lab.text().raw, "Disc(30)");
    v.frame(keys("z", KeyCode::KeyZ, false, false));
    assert_eq!(v.lab.text().raw, syntax::START);
    v.frame(keys("Z", KeyCode::KeyZ, true, false));
    assert_eq!(v.lab.text().raw, "Disc(30)");
    v.frame(keys("a", KeyCode::KeyA, false, true));
    assert_eq!(v.lab.text().raw, "7");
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
fn vertical_touch_scroll_stays_a_scroll_and_does_not_change_the_next_mouse_drag() {
    let mut v = View::default();
    let raw = syntax::START.replace("Sparks", &format!("{}Sparks", "\n".repeat(34)));
    v.lab.input_text(raw.clone(), 0., true);
    v.click("Orbit");
    let start = v.pos("84");
    let mut touch = |phase, pos| {
        let mut events = vec![
            Event::Touch {
                device_id: egui::TouchDeviceId(1),
                id: egui::TouchId(1),
                phase,
                pos,
                force: None,
            },
            Event::PointerMoved(pos),
        ];
        if phase != egui::TouchPhase::Move {
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: phase == egui::TouchPhase::Start,
                modifiers: default(),
            });
        }
        v.frame(events);
    };
    touch(egui::TouchPhase::Start, start);
    touch(egui::TouchPhase::Move, start - vec2(2., 12.));
    touch(egui::TouchPhase::Move, start + vec2(75., -50.));
    touch(egui::TouchPhase::End, start + vec2(75., -50.));
    assert!(v.lab.code.scroll > 0.);
    assert_eq!(v.lab.text().raw, raw);
    assert!(v.lab.menus.is_empty());
    v.lab.code.scroll_to = Some(0.);
    let p = v.pos("84");
    v.press(p, true);
    v.frame(vec![Event::PointerMoved(p + vec2(7., 10.))]);
    v.press(p + vec2(70., 100.), false);
    assert_eq!(v.lab.text().raw, raw.replace("84", "94"));
}

#[test]
fn shift_press_on_a_number_leaves_native_selection_enabled() {
    let mut v = View::default();
    v.click("Orbit");
    let p = v.pos("84");
    v.frame(vec![
        Event::PointerMoved(p),
        Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::SHIFT,
        },
    ]);
    assert!(v.lab.gesture.is_none());
    v.frame(vec![Event::PointerMoved(p + vec2(70., 100.))]);
    v.press(p + vec2(70., 100.), false);
    assert_eq!(v.lab.text().raw, syntax::START);
}

#[test]
fn prototype_mouse_then_keyboard() {
    let mut v = View::default();
    let original = v.lab.program.clone();
    v.clicks(&[
        "Expression prototype",
        "○ Circle",
        "Circle",
        "Wrap",
        "Translate",
    ]);
    assert_eq!(
        v.lab.prototype.as_ref().unwrap().source(),
        "Translate(Circle, vec2(0.0, 0.0))"
    );
    v.click("Clear");
    v.click("○ Circle");
    v.click("Circle");
    v.frame(vec![Event::Text("rc".into())]);
    assert_eq!(v.lab.prototype.as_ref().unwrap().source(), "rc");
    v.frame(vec![Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: default(),
    }]);
    assert_eq!(v.lab.prototype.as_ref().unwrap().source(), "Rect");
    v.click("‹ Visual Lab");
    assert_eq!(v.lab.program, original);
}

#[test]
fn prototype_drag_fold_and_restore() {
    let mut v = View::default();
    v.clicks(&["Expression prototype", "Example"]);
    v.frame(vec![]);
    let editor = v.lab.prototype.as_ref().unwrap();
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
    let editor = v.lab.prototype.as_ref().unwrap();
    assert_eq!(editor.source(), old);
    let p = editor.points[old.find("sin(").unwrap() + 3];
    v.press(p, true);
    v.press(p, false);
    let labels = v.frame(vec![]);
    assert!(
        labels.iter().any(|(s, _)| s.contains("sin(…)")),
        "{labels:?}"
    );
    assert_eq!(v.lab.prototype.as_ref().unwrap().source(), old);
}

#[test]
fn prototype_hints_values_popup_and_scrub() {
    let mut v = View::default();
    v.clicks(&["Expression prototype", "Example", "Hints"]);
    v.frame(vec![]);
    let token = |v: &View, name: &str| {
        let e = v.lab.prototype.as_ref().unwrap();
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
        let e = v.lab.prototype.as_ref().unwrap();
        assert!(!e.selection_visible);
        assert!(labels.iter().any(|(s, _)| s == "x: "));
    }
    v.press(p + vec2(90., 0.), false);
    assert!(
        v.lab
            .prototype
            .as_ref()
            .unwrap()
            .source()
            .contains("3.8 * sin")
    );
    v.click("Undo");
    assert!(
        v.lab
            .prototype
            .as_ref()
            .unwrap()
            .source()
            .contains("2.0 * sin")
    );
}

impl View {
    fn key(&mut self, key: egui::Key) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: default(),
        };
        self.frame(vec![event(true), event(false)]);
    }
    fn type_word(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())]);
    }
    fn expression(&self) -> &str {
        self.lab.prototype.as_ref().unwrap().source()
    }
}
#[test]
fn keyboard_expression_walk() {
    use egui::Key::*;
    let mut v = View::default();
    v.key(F4);
    v.frame(vec![]);
    v.type_word("cir");
    v.key(Enter);
    assert_eq!(v.expression(), "Circle");
    v.key(F6);
    v.key(ArrowDown);
    v.key(Enter);
    v.type_word("tr");
    v.key(Enter);
    assert_eq!(v.expression(), "Translate(Circle, vec2(0.0, 0.0))");
    v.frame(vec![]);
    v.key(F6);
    v.type_word("w");
    v.type_word("sin");
    v.key(Enter);
    assert_eq!(v.expression(), "Translate(Circle, vec2(sin(0.0), 0.0))");
    v.type_word("tm");
    v.key(Enter);
    assert!(v.expression().contains("sin(Time)"), "{}", v.expression());
    v.frame(vec![]);
    v.key(F6);
    v.key(F6);
    v.type_word("w");
    v.type_word("mul");
    v.key(Enter);
    assert!(
        v.expression().contains("2.0 * sin(Time)"),
        "{}",
        v.expression()
    );
    v.frame(vec![]);
    v.key(F6);
    v.key(F6);
    v.key(F6);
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
    v.key(F6);
    v.key(F6);
    v.key(F6);
    v.type_word("a");
    v.type_word("rc");
    v.key(Enter);
    assert!(
        v.expression().starts_with("Combine(") && v.expression().contains("Rect"),
        "{}",
        v.expression()
    );
    let saved = v.expression().to_owned();
    v.key(F6);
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
        v.key(F4);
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
