//! bevy_egui 0.39 uses the frame's final modifiers for every key in the
//! batch. A complete press/chord/release can fit between two renders.
//! Decode the ordered Bevy messages before egui sees any text. Keep the
//! plugin's frame state for pointer events, IME and the web clipboard.
use bevy::{
    input::keyboard::{Key, KeyboardFocusLost, KeyboardInput},
    prelude::*,
};
use bevy_egui::{
    EguiGlobalSettings, EguiInputSet, EguiPreUpdateSet,
    egui::Event,
    helpers::{bevy_to_egui_key, bevy_to_egui_physical_key},
    input::{EguiContextMessageReader, EguiInputEvent, ModifierKeysState},
};

pub fn install(app: &mut App) {
    app.world_mut()
        .resource_mut::<EguiGlobalSettings>()
        .input_system_settings
        .run_write_keyboard_input_messages_system = false;
    app.add_systems(
        PreUpdate,
        ordered_keys
            .in_set(EguiPreUpdateSet::ProcessInput)
            .in_set(EguiInputSet::ReadBevyMessages),
    );
}

pub(crate) fn ordered_keys(
    mut keys: EguiContextMessageReader<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
    mut held: Local<ModifierKeysState>,
    mut output: MessageWriter<EguiInputEvent>,
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))] mut clipboard: ResMut<
        bevy_egui::EguiClipboard,
    >,
) {
    if !lost.is_empty() {
        lost.clear();
        *held = default();
    }
    for (input, context) in keys.read_with_non_window_focused(|k| k.window) {
        let pressed = input.state.is_pressed();
        let mut emit = |event| {
            output.write(EguiInputEvent { context, event });
        };
        match &input.logical_key {
            Key::Shift => held.shift = pressed,
            Key::Alt => held.alt = pressed,
            Key::Control => held.ctrl = pressed,
            Key::Super | Key::Meta => held.win = pressed,
            key if pressed && held.text_input_is_allowed() => match key {
                Key::Character(s) if !s.chars().any(char::is_control) => {
                    emit(Event::Text(s.to_string()))
                }
                Key::Space => emit(Event::Text(" ".into())),
                _ => {}
            },
            _ => {}
        }
        let physical_key = bevy_to_egui_physical_key(&input.key_code);
        let Some(key) = bevy_to_egui_key(&input.logical_key).or(physical_key) else {
            continue;
        };
        let modifiers = held.to_egui_modifiers();
        emit(Event::Key {
            key,
            physical_key,
            pressed,
            repeat: input.repeat,
            modifiers,
        });

        // Browsers deliver their own copy/cut/paste events.
        #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
        if pressed && modifiers.command && !modifiers.alt {
            match key {
                bevy_egui::egui::Key::C => emit(Event::Copy),
                bevy_egui::egui::Key::X => emit(Event::Cut),
                bevy_egui::egui::Key::V => {
                    if let Some(text) = clipboard.get_text() {
                        emit(Event::Paste(text));
                    }
                }
                _ => {}
            }
        }
    }
}
