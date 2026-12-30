//! A visually hidden IME sink for touch keyboards. Never mirror field content
//! into the DOM. Text shaping, editing, selection and paint stay in BBUI.
use super::*;
use bbui_core::{UiInputEvent, UiInputQueue, UiKeyCode};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{HtmlTextAreaElement, InputEvent, KeyboardEvent, PointerEvent};

thread_local! {static IME:RefCell<Option<Sink>>=const{RefCell::new(None)};}
struct Sink {
    input: HtmlTextAreaElement,
    target: Rc<RefCell<Option<(Entity, Entity, Vec2)>>>,
    events: Rc<RefCell<Vec<(Entity, UiInputEvent)>>>,
    _input: Closure<dyn FnMut(InputEvent)>,
    _key: Closure<dyn FnMut(KeyboardEvent)>,
    _up: Closure<dyn FnMut(PointerEvent)>,
}
fn key(window: Entity, key: UiKeyCode, control: bool) -> UiInputEvent {
    UiInputEvent::Key {
        window,
        key,
        pressed: true,
        repeat: false,
        modifiers: bbui_core::UiModifiers {
            control,
            ..default()
        },
    }
}
impl Sink {
    fn new() -> Option<Self> {
        let doc = web_sys::window()?.document()?;
        let input = doc
            .create_element("textarea")
            .ok()?
            .dyn_into::<HtmlTextAreaElement>()
            .ok()?;
        input.set_attribute("style","position:fixed;left:0;top:0;opacity:0;width:1px;height:1px;font-size:16px;pointer-events:none").ok()?;
        input.set_attribute("aria-label", "BBUI text input").ok()?;
        input.set_tab_index(-1);
        input.set_value(" ");
        doc.body()?.append_child(&input).ok()?;
        let target = Rc::new(RefCell::new(None::<(Entity, Entity, Vec2)>));
        let events = Rc::new(RefCell::new(Vec::new()));
        let (owner, out, el) = (target.clone(), events.clone(), input.clone());
        let on_input = Closure::new(move |event: InputEvent| {
            let Some((w, e, _)) = *owner.borrow() else {
                return;
            };
            if event.is_composing() {
                return;
            }
            let action = match event.input_type().as_str() {
                "deleteContentBackward" => key(w, UiKeyCode::Backspace, false),
                "deleteContentForward" => key(w, UiKeyCode::Delete, false),
                "insertLineBreak" | "insertParagraph" => key(w, UiKeyCode::Enter, false),
                _ => UiInputEvent::Text {
                    window: w,
                    text: event
                        .data()
                        .unwrap_or_else(|| el.value().trim_start_matches(' ').to_string()),
                },
            };
            el.set_value(" ");
            out.borrow_mut().push((e, action));
        });
        input.set_oninput(Some(on_input.as_ref().unchecked_ref()));
        let (owner, out) = (target.clone(), events.clone());
        let on_key = Closure::new(move |event: KeyboardEvent| {
            let Some((w, e, _)) = *owner.borrow() else {
                return;
            };
            if event.is_composing() {
                return;
            }
            let primary = event.ctrl_key() || event.meta_key();
            let code = match event.key().as_str() {
                "a" | "A" if primary => UiKeyCode::A,
                "c" | "C" if primary => UiKeyCode::C,
                "x" | "X" if primary => UiKeyCode::X,
                "ArrowLeft" => UiKeyCode::ArrowLeft,
                "ArrowRight" => UiKeyCode::ArrowRight,
                "Enter" => UiKeyCode::Enter,
                "Backspace" => UiKeyCode::Backspace,
                _ => return,
            };
            event.prevent_default();
            out.borrow_mut().push((e, key(w, code, primary)));
        });
        input.set_onkeydown(Some(on_key.as_ref().unchecked_ref()));
        // Safari requires focus during a trusted gesture, before the next Bevy frame.
        let (owner, el) = (target.clone(), input.clone());
        let up = Closure::new(move |event: PointerEvent| {
            if event.pointer_type() == "touch"
                && let Some((_, _, p)) = *owner.borrow()
                && p.distance(Vec2::new(event.client_x() as f32, event.client_y() as f32)) < 8.
            {
                let _ = el.focus();
            }
        });
        doc.add_event_listener_with_callback("pointerup", up.as_ref().unchecked_ref())
            .ok()?;
        Some(Self {
            input,
            target,
            events,
            _input: on_input,
            _key: on_key,
            _up: up,
        })
    }
}
pub fn arm(target: Option<(Entity, Entity, Vec2)>, focus: bool) {
    IME.with_borrow_mut(|slot| {
        if slot.is_none() && target.is_some() {
            *slot = Sink::new();
        }
        if let Some(s) = slot {
            *s.target.borrow_mut() = target;
            if target.is_none() {
                let _ = s.input.blur();
            } else if focus {
                let _ = s.input.focus();
            }
        }
    });
}
pub fn drain(focus: Res<UiFocus>, mut q: ResMut<UiInputQueue>) {
    IME.with_borrow(|slot| {
        if let Some(s) = slot {
            for (e, event) in s.events.borrow_mut().drain(..) {
                if focus.focused == Some(e) {
                    q.push(event);
                }
            }
        }
    });
}

pub fn owns_focus(w: Entity) -> bool {
    IME.with_borrow(|slot| {
        slot.as_ref().is_some_and(|s| {
            s.target.borrow().is_some_and(|(owner, _, _)| owner == w)
                && web_sys::window()
                    .and_then(|v| v.document())
                    .is_some_and(|d| {
                        d.has_focus().unwrap_or(false)
                            && d.active_element()
                                .is_some_and(|e| e == web_sys::Element::from(s.input.clone()))
                    })
        })
    })
}
