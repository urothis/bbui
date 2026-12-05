//! Translate Bevy window messages into BBUI's platform-neutral input queue.

use crate::cursor_bridge::{CursorCaptureState, logical_pointer_motion};
use crate::world_input::WorldPointerState;
use bbui_core::{
    UiInputEvent, UiInputQueue, UiKeyCode, UiModifiers, UiPointerButton, UiTouchPhase, UiWheelUnit,
};
use bevy::ecs::system::SystemParam;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::mouse::{MouseButton, MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel};
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::window::{CursorLeft, CursorMoved, Ime, WindowFocused};
#[cfg(target_os = "macos")]
use bevy::winit::{RawWinitWindowEvent, WinitWindows, converters::convert_keyboard_input};
use std::collections::HashMap;
use std::collections::HashSet;
#[cfg(target_os = "macos")]
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
#[cfg(target_os = "macos")]
use winit::{
    event::WindowEvent as WinitWindowEvent,
    platform::modifier_supplement::KeyEventExtModifierSupplement,
};

fn other_key_code(key: KeyCode) -> UiKeyCode {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    UiKeyCode::Other(hasher.finish() as u32)
}

fn logical_printable_key(key: &Key) -> Option<UiKeyCode> {
    let Key::Character(text) = key else {
        return matches!(key, Key::Dead(_)).then(|| other_logical_key(key));
    };
    let mut characters = text.chars();
    let Some(character) = characters.next() else {
        return Some(other_logical_key(key));
    };
    if characters.next().is_some() {
        return Some(other_logical_key(key));
    }
    let character = character.to_ascii_lowercase();
    const LETTERS: [UiKeyCode; 26] = [
        UiKeyCode::A,
        UiKeyCode::B,
        UiKeyCode::C,
        UiKeyCode::D,
        UiKeyCode::E,
        UiKeyCode::F,
        UiKeyCode::G,
        UiKeyCode::H,
        UiKeyCode::I,
        UiKeyCode::J,
        UiKeyCode::K,
        UiKeyCode::L,
        UiKeyCode::M,
        UiKeyCode::N,
        UiKeyCode::O,
        UiKeyCode::P,
        UiKeyCode::Q,
        UiKeyCode::R,
        UiKeyCode::S,
        UiKeyCode::T,
        UiKeyCode::U,
        UiKeyCode::V,
        UiKeyCode::W,
        UiKeyCode::X,
        UiKeyCode::Y,
        UiKeyCode::Z,
    ];
    const DIGITS: [UiKeyCode; 10] = [
        UiKeyCode::Digit0,
        UiKeyCode::Digit1,
        UiKeyCode::Digit2,
        UiKeyCode::Digit3,
        UiKeyCode::Digit4,
        UiKeyCode::Digit5,
        UiKeyCode::Digit6,
        UiKeyCode::Digit7,
        UiKeyCode::Digit8,
        UiKeyCode::Digit9,
    ];
    if character.is_ascii_lowercase() {
        return Some(LETTERS[(character as u8 - b'a') as usize]);
    }
    if character.is_ascii_digit() {
        return Some(DIGITS[(character as u8 - b'0') as usize]);
    }
    Some(match character {
        ',' => UiKeyCode::Comma,
        '`' => UiKeyCode::Backquote,
        '\\' => UiKeyCode::Backslash,
        '[' => UiKeyCode::BracketLeft,
        ']' => UiKeyCode::BracketRight,
        '=' => UiKeyCode::Equal,
        '-' => UiKeyCode::Minus,
        '.' => UiKeyCode::Period,
        '\'' => UiKeyCode::Quote,
        ';' => UiKeyCode::Semicolon,
        '/' => UiKeyCode::Slash,
        ' ' => UiKeyCode::Space,
        _ => other_logical_key(key),
    })
}

fn shortcut_printable_key(logical: &Key, unmodified: Option<&Key>) -> Option<UiKeyCode> {
    logical_printable_key(unmodified.unwrap_or(logical))
}

const MODIFIER_KEYS: [KeyCode; 8] = [
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::AltLeft,
    KeyCode::AltRight,
    KeyCode::SuperLeft,
    KeyCode::SuperRight,
];

fn modifier_key_index(key: KeyCode) -> Option<usize> {
    MODIFIER_KEYS.iter().position(|candidate| *candidate == key)
}

fn apply_modifier_key(held: &mut [bool; 8], event: &KeyboardInput, forward: bool) {
    if !event.repeat
        && let Some(index) = modifier_key_index(event.key_code)
    {
        held[index] = (event.state == ButtonState::Pressed) == forward;
    }
}

fn key_modifiers(held: &[bool; 8]) -> UiModifiers {
    UiModifiers {
        shift: held[0] || held[1],
        control: held[2] || held[3],
        alt: held[4] || held[5],
        super_key: held[6] || held[7],
    }
}

fn other_logical_key(key: &Key) -> UiKeyCode {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    UiKeyCode::Other(hasher.finish() as u32)
}

#[derive(Resource, Default)]
pub struct ImeBridgeState {
    active: HashSet<Entity>,
}

#[derive(Resource, Default)]
pub struct TouchBridgeState {
    active: HashMap<Entity, u64>,
}

#[derive(SystemParam)]
pub struct InputMessages<'w, 's> {
    world_pointers: Res<'w, WorldPointerState>,
    moves: MessageReader<'w, 's, CursorMoved>,
    motions: MessageReader<'w, 's, MouseMotion>,
    exits: MessageReader<'w, 's, CursorLeft>,
    buttons: MessageReader<'w, 's, MouseButtonInput>,
    wheels: MessageReader<'w, 's, MouseWheel>,
    #[cfg(target_os = "macos")]
    trackpad: Option<ResMut<'w, crate::native_macos_input::MacInputFrame>>,
    keys: MessageReader<'w, 's, KeyboardInput>,
    #[cfg(target_os = "macos")]
    raw_keys: Option<MessageReader<'w, 's, RawWinitWindowEvent>>,
    #[cfg(target_os = "macos")]
    winit_windows: Option<NonSend<'w, WinitWindows>>,
    ime: MessageReader<'w, 's, Ime>,
    focus: MessageReader<'w, 's, WindowFocused>,
    touches: MessageReader<'w, 's, TouchInput>,
    touch_state: ResMut<'w, TouchBridgeState>,
}

pub fn bridge_bevy_input(
    mut messages: InputMessages,
    windows: Query<&Window>,
    key_state: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut ime_state: ResMut<ImeBridgeState>,
    mut capture: ResMut<CursorCaptureState>,
    mut queue: ResMut<UiInputQueue>,
) {
    let now = time.elapsed_secs_f64();
    for event in messages.moves.read() {
        #[cfg(target_os = "macos")]
        if messages
            .trackpad
            .as_ref()
            .is_some_and(|frame| frame.recovered_drag_window == Some(event.window))
        {
            continue;
        }
        if messages.world_pointers.hover_target(event.window).is_some() {
            continue;
        }
        if capture
            .active
            .as_ref()
            .is_some_and(|active| active.physical_window == event.window)
        {
            continue;
        }
        queue.push(UiInputEvent::PointerMove {
            window: event.window,
            position: event.position.to_array(),
            time_seconds: now,
        });
    }
    if let Some(active) = capture
        .active
        .as_mut()
        .filter(|active| active.physical_window == active.window)
    {
        let scale_factor = windows
            .get(active.physical_window)
            .map_or(1.0, Window::scale_factor);
        for event in messages.motions.read() {
            active.virtual_position += logical_pointer_motion(event.delta, scale_factor);
            queue.push(UiInputEvent::PointerMove {
                window: active.window,
                position: active.virtual_position.to_array(),
                time_seconds: now,
            });
        }
    } else {
        // Advance the reader while no scrub is active so old motion cannot replay later.
        for _ in messages.motions.read() {}
    }
    for event in messages.exits.read() {
        queue.push(UiInputEvent::PointerLeave {
            window: event.window,
        });
    }
    let modifiers = UiModifiers {
        shift: key_state.pressed(KeyCode::ShiftLeft) || key_state.pressed(KeyCode::ShiftRight),
        control: key_state.pressed(KeyCode::ControlLeft)
            || key_state.pressed(KeyCode::ControlRight),
        alt: key_state.pressed(KeyCode::AltLeft) || key_state.pressed(KeyCode::AltRight),
        super_key: key_state.pressed(KeyCode::SuperLeft) || key_state.pressed(KeyCode::SuperRight),
    };
    for event in messages.touches.read() {
        let position = event.position.to_array();
        match event.phase {
            TouchPhase::Started if !messages.touch_state.active.contains_key(&event.window) => {
                messages.touch_state.active.insert(event.window, event.id);
                queue.push(UiInputEvent::PointerMove {
                    window: event.window,
                    position,
                    time_seconds: now,
                });
                queue.push(UiInputEvent::PointerButtonWithModifiers {
                    window: event.window,
                    button: UiPointerButton::Primary,
                    pressed: true,
                    position,
                    time_seconds: now,
                    modifiers: UiModifiers::default(),
                });
            }
            TouchPhase::Moved
                if messages.touch_state.active.get(&event.window) == Some(&event.id) =>
            {
                queue.push(UiInputEvent::PointerMove {
                    window: event.window,
                    position,
                    time_seconds: now,
                });
            }
            TouchPhase::Ended
                if messages.touch_state.active.get(&event.window) == Some(&event.id) =>
            {
                queue.push(UiInputEvent::PointerButtonWithModifiers {
                    window: event.window,
                    button: UiPointerButton::Primary,
                    pressed: false,
                    position,
                    time_seconds: now,
                    modifiers: UiModifiers::default(),
                });
                messages.touch_state.active.remove(&event.window);
            }
            TouchPhase::Canceled
                if messages.touch_state.active.get(&event.window) == Some(&event.id) =>
            {
                queue.push(UiInputEvent::PointerCancel {
                    window: event.window,
                });
                messages.touch_state.active.remove(&event.window);
            }
            _ => {}
        }
        queue.push(UiInputEvent::Touch {
            window: event.window,
            id: event.id,
            position,
            phase: match event.phase {
                TouchPhase::Started => UiTouchPhase::Started,
                TouchPhase::Moved => UiTouchPhase::Moved,
                TouchPhase::Ended => UiTouchPhase::Ended,
                TouchPhase::Canceled => UiTouchPhase::Cancelled,
            },
        });
    }
    for event in messages.buttons.read() {
        #[cfg(target_os = "macos")]
        if event.state == ButtonState::Released
            && messages
                .trackpad
                .as_ref()
                .is_some_and(|frame| frame.recovered_release(event.window, event.button))
        {
            // The native bridge already queued this release with its precise
            // AppKit position; Bevy listeners still receive the message.
            continue;
        }
        if messages.touch_state.active.contains_key(&event.window) {
            continue;
        }
        if messages.world_pointers.hover_target(event.window).is_some()
            || capture.active.as_ref().is_some_and(|active| {
                active.physical_window == event.window && active.window != event.window
            })
        {
            continue;
        }
        let Ok(window) = windows.get(event.window) else {
            continue;
        };
        let Some(position) = window.cursor_position() else {
            continue;
        };
        let button = match event.button {
            MouseButton::Left => UiPointerButton::Primary,
            MouseButton::Right => UiPointerButton::Secondary,
            MouseButton::Middle => UiPointerButton::Middle,
            MouseButton::Back => UiPointerButton::Other(4),
            MouseButton::Forward => UiPointerButton::Other(5),
            MouseButton::Other(number) => UiPointerButton::Other(number.min(u8::MAX as u16) as u8),
        };
        queue.push(UiInputEvent::PointerButtonWithModifiers {
            window: event.window,
            button,
            pressed: event.state == ButtonState::Pressed,
            position: position.to_array(),
            time_seconds: now,
            modifiers,
        });
    }
    for (event, id) in messages.wheels.read_with_id() {
        #[cfg(target_os = "macos")]
        if messages
            .trackpad
            .as_deref_mut()
            .is_some_and(|trackpad| trackpad.take_native_wheel(id))
        {
            continue;
        }
        #[cfg(not(target_os = "macos"))]
        let _ = id;
        let Ok(window) = windows.get(event.window) else {
            continue;
        };
        let Some(position) = window.cursor_position() else {
            continue;
        };
        let (target, position) = messages
            .world_pointers
            .hover_target(event.window)
            .unwrap_or((event.window, position.to_array()));
        queue.push(UiInputEvent::Wheel {
            window: target,
            position,
            delta: [event.x, event.y],
            unit: match event.unit {
                MouseScrollUnit::Line => UiWheelUnit::Lines,
                MouseScrollUnit::Pixel => UiWheelUnit::Pixels,
            },
            modifiers,
        });
    }
    let mut composed_this_frame = HashSet::new();
    for event in messages.ime.read() {
        match event {
            Ime::Enabled { window } => {
                ime_state.active.insert(*window);
                composed_this_frame.insert(*window);
            }
            Ime::Disabled { window } => {
                ime_state.active.remove(window);
                composed_this_frame.insert(*window);
                queue.push(UiInputEvent::ImeDisabled {
                    window: messages
                        .world_pointers
                        .keyboard_target(*window)
                        .unwrap_or(*window),
                });
            }
            Ime::Preedit {
                window,
                value,
                cursor,
            } => {
                composed_this_frame.insert(*window);
                queue.push(UiInputEvent::ImePreedit {
                    window: messages
                        .world_pointers
                        .keyboard_target(*window)
                        .unwrap_or(*window),
                    text: value.clone(),
                    cursor_range: cursor.map(|(start, end)| [start, end]),
                });
            }
            Ime::Commit { window, value } => {
                composed_this_frame.insert(*window);
                queue.push(UiInputEvent::ImeCommit {
                    window: messages
                        .world_pointers
                        .keyboard_target(*window)
                        .unwrap_or(*window),
                    text: value.clone(),
                });
            }
        }
    }
    #[cfg(target_os = "macos")]
    let mut unmodified_keys: HashMap<KeyboardInput, VecDeque<Key>> = HashMap::new();
    #[cfg(target_os = "macos")]
    if let Some(raw_keys) = messages.raw_keys.as_mut() {
        for raw in raw_keys.read() {
            let WinitWindowEvent::KeyboardInput { event, .. } = &raw.event else {
                continue;
            };
            let Some(window) = messages
                .winit_windows
                .as_ref()
                .and_then(|windows| windows.get_window_entity(raw.window_id))
            else {
                continue;
            };
            unmodified_keys
                .entry(convert_keyboard_input(event, window))
                .or_default()
                .push_back(bevy::winit::converters::convert_logical_key(
                    &event.key_without_modifiers(),
                ));
        }
    }
    let key_events: Vec<_> = messages.keys.read().collect();
    // ButtonInput contains the state after this batch. Replay the modifier
    // transitions backwards to recover the state before its first key event.
    let mut held_modifiers = MODIFIER_KEYS.map(|key| key_state.pressed(key));
    for event in key_events.iter().rev() {
        apply_modifier_key(&mut held_modifiers, event, false);
    }
    for event in key_events {
        apply_modifier_key(&mut held_modifiers, event, true);
        let modifiers = key_modifiers(&held_modifiers);
        // AppKit menu equivalents use the unmodified character. On macOS,
        // Winit exposes that character even when Bevy's logical key is Dead.
        #[cfg(target_os = "macos")]
        let shortcut_key = unmodified_keys.get_mut(event).and_then(VecDeque::pop_front);
        #[cfg(target_os = "macos")]
        let shortcut_key = shortcut_key.as_ref();
        #[cfg(not(target_os = "macos"))]
        let shortcut_key = None;
        let key =
            shortcut_printable_key(&event.logical_key, shortcut_key).unwrap_or_else(|| match event
                .key_code
            {
                KeyCode::Tab => UiKeyCode::Tab,
                KeyCode::Escape => UiKeyCode::Escape,
                KeyCode::Enter | KeyCode::NumpadEnter => UiKeyCode::Enter,
                KeyCode::Space => UiKeyCode::Space,
                KeyCode::Backspace => UiKeyCode::Backspace,
                KeyCode::Delete => UiKeyCode::Delete,
                KeyCode::Insert => UiKeyCode::Insert,
                KeyCode::ArrowLeft => UiKeyCode::ArrowLeft,
                KeyCode::ArrowRight => UiKeyCode::ArrowRight,
                KeyCode::ArrowUp => UiKeyCode::ArrowUp,
                KeyCode::ArrowDown => UiKeyCode::ArrowDown,
                KeyCode::PageUp => UiKeyCode::PageUp,
                KeyCode::PageDown => UiKeyCode::PageDown,
                KeyCode::Home => UiKeyCode::Home,
                KeyCode::End => UiKeyCode::End,
                KeyCode::F1 => UiKeyCode::F1,
                KeyCode::F2 => UiKeyCode::F2,
                KeyCode::F3 => UiKeyCode::F3,
                KeyCode::F4 => UiKeyCode::F4,
                KeyCode::F5 => UiKeyCode::F5,
                KeyCode::F6 => UiKeyCode::F6,
                KeyCode::F7 => UiKeyCode::F7,
                KeyCode::F8 => UiKeyCode::F8,
                KeyCode::F9 => UiKeyCode::F9,
                KeyCode::F10 => UiKeyCode::F10,
                KeyCode::F11 => UiKeyCode::F11,
                KeyCode::F12 => UiKeyCode::F12,
                KeyCode::F13 => UiKeyCode::F13,
                KeyCode::F14 => UiKeyCode::F14,
                KeyCode::F15 => UiKeyCode::F15,
                KeyCode::F16 => UiKeyCode::F16,
                KeyCode::F17 => UiKeyCode::F17,
                KeyCode::F18 => UiKeyCode::F18,
                KeyCode::F19 => UiKeyCode::F19,
                KeyCode::F20 => UiKeyCode::F20,
                KeyCode::F21 => UiKeyCode::F21,
                KeyCode::F22 => UiKeyCode::F22,
                KeyCode::F23 => UiKeyCode::F23,
                KeyCode::F24 => UiKeyCode::F24,
                KeyCode::F25 => UiKeyCode::F25,
                KeyCode::F26 => UiKeyCode::F26,
                KeyCode::F27 => UiKeyCode::F27,
                KeyCode::F28 => UiKeyCode::F28,
                KeyCode::F29 => UiKeyCode::F29,
                KeyCode::F30 => UiKeyCode::F30,
                KeyCode::F31 => UiKeyCode::F31,
                KeyCode::F32 => UiKeyCode::F32,
                KeyCode::F33 => UiKeyCode::F33,
                KeyCode::F34 => UiKeyCode::F34,
                KeyCode::F35 => UiKeyCode::F35,
                KeyCode::KeyA => UiKeyCode::A,
                KeyCode::KeyB => UiKeyCode::B,
                KeyCode::KeyC => UiKeyCode::C,
                KeyCode::KeyD => UiKeyCode::D,
                KeyCode::KeyE => UiKeyCode::E,
                KeyCode::KeyF => UiKeyCode::F,
                KeyCode::KeyG => UiKeyCode::G,
                KeyCode::KeyH => UiKeyCode::H,
                KeyCode::KeyI => UiKeyCode::I,
                KeyCode::KeyJ => UiKeyCode::J,
                KeyCode::KeyK => UiKeyCode::K,
                KeyCode::KeyL => UiKeyCode::L,
                KeyCode::KeyM => UiKeyCode::M,
                KeyCode::KeyN => UiKeyCode::N,
                KeyCode::KeyO => UiKeyCode::O,
                KeyCode::KeyP => UiKeyCode::P,
                KeyCode::KeyQ => UiKeyCode::Q,
                KeyCode::KeyR => UiKeyCode::R,
                KeyCode::KeyS => UiKeyCode::S,
                KeyCode::KeyT => UiKeyCode::T,
                KeyCode::KeyU => UiKeyCode::U,
                KeyCode::KeyV => UiKeyCode::V,
                KeyCode::KeyW => UiKeyCode::W,
                KeyCode::KeyX => UiKeyCode::X,
                KeyCode::KeyY => UiKeyCode::Y,
                KeyCode::KeyZ => UiKeyCode::Z,
                KeyCode::Digit0 => UiKeyCode::Digit0,
                KeyCode::Digit1 => UiKeyCode::Digit1,
                KeyCode::Digit2 => UiKeyCode::Digit2,
                KeyCode::Digit3 => UiKeyCode::Digit3,
                KeyCode::Digit4 => UiKeyCode::Digit4,
                KeyCode::Digit5 => UiKeyCode::Digit5,
                KeyCode::Digit6 => UiKeyCode::Digit6,
                KeyCode::Digit7 => UiKeyCode::Digit7,
                KeyCode::Digit8 => UiKeyCode::Digit8,
                KeyCode::Digit9 => UiKeyCode::Digit9,
                KeyCode::Comma => UiKeyCode::Comma,
                KeyCode::Backquote => UiKeyCode::Backquote,
                KeyCode::Backslash => UiKeyCode::Backslash,
                KeyCode::BracketLeft => UiKeyCode::BracketLeft,
                KeyCode::BracketRight => UiKeyCode::BracketRight,
                KeyCode::Equal => UiKeyCode::Equal,
                KeyCode::Minus => UiKeyCode::Minus,
                KeyCode::Period => UiKeyCode::Period,
                KeyCode::Quote => UiKeyCode::Quote,
                KeyCode::Semicolon => UiKeyCode::Semicolon,
                KeyCode::Slash => UiKeyCode::Slash,
                _ => other_key_code(event.key_code),
            });
        let pressed = event.state == ButtonState::Pressed;
        let routed_window = messages
            .world_pointers
            .keyboard_target(event.window)
            .unwrap_or(event.window);
        queue.push(UiInputEvent::Key {
            window: routed_window,
            key,
            pressed,
            repeat: event.repeat,
            modifiers,
        });
        if pressed
            && !modifiers.control
            && !modifiers.alt
            && !modifiers.super_key
            && !ime_state.active.contains(&event.window)
            && !composed_this_frame.contains(&event.window)
            && let Some(text) = &event.text
            // Some platforms provide control characters as text for editing
            // keys (for example, Backspace supplies U+0008). The key event
            // already performs the edit; inserting that text leaves a glyph.
            && !text.chars().any(char::is_control)
        {
            queue.push(UiInputEvent::Text {
                window: routed_window,
                text: text.to_string(),
            });
        }
    }
    for event in messages.focus.read() {
        if !event.focused {
            ime_state.active.remove(&event.window);
            messages.touch_state.active.remove(&event.window);
            queue.push(UiInputEvent::WindowBlur {
                window: event.window,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cursor_bridge::ActiveCapture;
    use bbui_core::{
        CorePlugin, UiHitBox, UiNode, UiRect, UiRoutedEvent, UiRoutedEvents, UiSystems,
    };
    use bevy::window::CursorGrabMode;

    #[test]
    fn printable_shortcuts_follow_the_active_keyboard_layout() {
        // On AZERTY the physical A position produces a logical Q.
        assert_eq!(
            logical_printable_key(&Key::Character("q".into())),
            Some(UiKeyCode::Q)
        );
        assert_eq!(
            logical_printable_key(&Key::Character("A".into())),
            Some(UiKeyCode::A)
        );
        assert_eq!(
            logical_printable_key(&Key::Character("/".into())),
            Some(UiKeyCode::Slash)
        );
        assert!(matches!(
            logical_printable_key(&Key::Character("é".into())),
            Some(UiKeyCode::Other(_))
        ));
        assert!(matches!(
            logical_printable_key(&Key::Dead(Some('´'))),
            Some(UiKeyCode::Other(_))
        ));
        assert_eq!(
            shortcut_printable_key(&Key::Dead(Some('´')), Some(&Key::Character("e".into()))),
            Some(UiKeyCode::E)
        );
    }

    #[test]
    fn modifier_chord_uses_the_state_at_each_key_event() {
        let event = |key_code, state, repeat| KeyboardInput {
            key_code,
            logical_key: Key::Character("x".into()),
            state,
            text: None,
            repeat,
            window: Entity::PLACEHOLDER,
        };
        let events = [
            event(KeyCode::SuperLeft, ButtonState::Pressed, false),
            event(KeyCode::KeyK, ButtonState::Pressed, false),
            event(KeyCode::SuperLeft, ButtonState::Released, false),
        ];
        let final_state = ButtonInput::<KeyCode>::default();
        let mut held = MODIFIER_KEYS.map(|key| final_state.pressed(key));
        for input in events.iter().rev() {
            apply_modifier_key(&mut held, input, false);
        }
        assert!(!key_modifiers(&held).super_key);
        let states: Vec<_> = events
            .iter()
            .map(|input| {
                apply_modifier_key(&mut held, input, true);
                key_modifiers(&held).super_key
            })
            .collect();
        assert_eq!(states, [true, true, false]);

        // A key repeat does not undo the original modifier press when
        // reconstructing the beginning of a batch.
        let repeated = [
            event(KeyCode::ShiftLeft, ButtonState::Pressed, false),
            event(KeyCode::ShiftLeft, ButtonState::Pressed, true),
        ];
        let mut held = MODIFIER_KEYS.map(|key| key == KeyCode::ShiftLeft);
        for input in repeated.iter().rev() {
            apply_modifier_key(&mut held, input, false);
        }
        assert!(!key_modifiers(&held).shift);
    }

    #[test]
    fn captured_raw_motion_uses_logical_pixels_when_dpi_changes() {
        let mut app = App::new();
        app.add_plugins(CorePlugin)
            .add_message::<CursorMoved>()
            .add_message::<MouseMotion>()
            .add_message::<CursorLeft>()
            .add_message::<MouseButtonInput>()
            .add_message::<MouseWheel>()
            .add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_message::<WindowFocused>()
            .add_message::<TouchInput>()
            .init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<WorldPointerState>()
            .init_resource::<ImeBridgeState>()
            .init_resource::<TouchBridgeState>()
            .init_resource::<CursorCaptureState>()
            .add_systems(
                Update,
                bridge_bevy_input
                    .in_set(UiSystems::Input)
                    .before(bbui_core::process_ui_input),
            );
        let window = app.world_mut().spawn(Window::default()).id();
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set_scale_factor_override(Some(2.0));
        let target = app
            .world_mut()
            .spawn((
                UiNode,
                UiHitBox {
                    window: Some(window),
                    rect: UiRect::new(0.0, 0.0, 100.0, 100.0),
                    clip: None,
                    z_index: 0,
                },
            ))
            .id();
        app.world_mut()
            .resource_mut::<UiInputQueue>()
            .push(UiInputEvent::PointerButton {
                window,
                button: UiPointerButton::Primary,
                pressed: true,
                position: [10.0, 10.0],
                time_seconds: 1.0,
            });
        app.update();
        app.world_mut().resource_mut::<CursorCaptureState>().active = Some(ActiveCapture {
            window,
            physical_window: window,
            target,
            original_position: Some(Vec2::new(10.0, 10.0)),
            virtual_position: Vec2::new(10.0, 10.0),
            original_visible: true,
            original_grab_mode: CursorGrabMode::None,
        });

        // The third motion crosses the 100-pixel surface edge. Capture must
        // still route it to the original target, then continue after a DPI
        // change and a return across the opposite edge.
        for (dpi, raw_x, expected_x, delta_x) in [
            (2.0, 12.0, 16.0, 6.0),
            (1.0, 12.0, 28.0, 12.0),
            (1.0, 120.0, 148.0, 120.0),
            (2.0, -300.0, -2.0, -150.0),
        ] {
            app.world_mut()
                .get_mut::<Window>(window)
                .unwrap()
                .resolution
                .set_scale_factor_override(Some(dpi));
            app.world_mut().write_message(MouseMotion {
                delta: Vec2::new(raw_x, 0.0),
            });
            app.update();
            assert!(
                app.world()
                    .resource::<UiRoutedEvents>()
                    .events
                    .iter()
                    .any(|event| {
                        matches!(event, UiRoutedEvent::PointerMoved {
                    window: routed_window,
                    target: routed_target,
                    position,
                    delta,
                    ..
                } if *routed_window == window
                    && *routed_target == target
                    && *position == [expected_x, 10.0]
                    && *delta == [delta_x, 0.0])
                    })
            );
        }
        // The OS cursor remains at its original position while virtual motion
        // crosses logical window bounds; release restores the stored position.
        assert_eq!(
            app.world()
                .resource::<CursorCaptureState>()
                .active
                .as_ref()
                .unwrap()
                .original_position,
            Some(Vec2::new(10.0, 10.0))
        );
    }

    #[test]
    fn primary_touch_routes_click_and_ignores_second_finger() {
        let mut app = App::new();
        app.add_plugins(CorePlugin)
            .add_message::<CursorMoved>()
            .add_message::<MouseMotion>()
            .add_message::<CursorLeft>()
            .add_message::<MouseButtonInput>()
            .add_message::<MouseWheel>()
            .add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_message::<WindowFocused>()
            .add_message::<TouchInput>()
            .init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<WorldPointerState>()
            .init_resource::<ImeBridgeState>()
            .init_resource::<TouchBridgeState>()
            .init_resource::<CursorCaptureState>()
            .add_systems(
                Update,
                bridge_bevy_input
                    .in_set(UiSystems::Input)
                    .before(bbui_core::process_ui_input),
            );
        let window = app.world_mut().spawn(Window::default()).id();
        let target = app
            .world_mut()
            .spawn((
                UiNode,
                UiHitBox {
                    window: Some(window),
                    rect: UiRect::new(0.0, 0.0, 100.0, 100.0),
                    clip: None,
                    z_index: 0,
                },
            ))
            .id();
        for id in [1, 2] {
            app.world_mut().write_message(TouchInput {
                phase: TouchPhase::Started,
                position: Vec2::new(20.0, 20.0),
                window,
                force: None,
                id,
            });
        }
        app.update();
        assert_eq!(
            app.world()
                .resource::<TouchBridgeState>()
                .active
                .get(&window),
            Some(&1)
        );
        app.world_mut().write_message(TouchInput {
            phase: TouchPhase::Ended,
            position: Vec2::new(20.0, 20.0),
            window,
            force: None,
            id: 1,
        });
        app.update();
        assert!(app.world().resource::<TouchBridgeState>().active.is_empty());
        assert!(app.world().resource::<UiRoutedEvents>().events.iter().any(|event| {
            matches!(event, UiRoutedEvent::Click { target: clicked, .. } if *clicked == target)
        }));
    }
}
