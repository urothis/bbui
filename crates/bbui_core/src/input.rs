//! Platform-neutral pointer and keyboard routing for BBUI controls.

use std::collections::{HashMap, VecDeque};

use bevy_ecs::prelude::*;
use bevy_ecs::{change_detection::Tick, component::ComponentId};

type HitTestStructuralChanged<'w, 's> = Query<
    'w,
    's,
    Entity,
    Or<(
        Changed<UiNode>,
        Changed<UiEnabled>,
        Changed<UiVisible>,
        Changed<UiParent>,
        Changed<UiChildren>,
        Changed<UiHitTestExclude>,
    )>,
>;

use crate::{
    UiChildren, UiClickRecord, UiComponentSummaryCache, UiDirty, UiDirtyDomain, UiEnabled, UiFocus,
    UiFocusable, UiGestureSurface, UiHitBox, UiHitTestExclude, UiLifecycleEvents, UiNode, UiParent,
    UiRawKeyboard, UiRect, UiTabIndex, UiVisible, has_visible_focus_geometry,
    has_window_assignment, is_interactable_in_window,
};

const DOUBLE_CLICK_SECONDS: f64 = 0.35;
const DOUBLE_CLICK_DISTANCE: f32 = 5.0;

#[derive(Resource, Default)]
pub(crate) struct UiHoverValidation {
    windows: HashMap<Entity, ([f32; 2], u64)>,
    prepared: bool,
    #[cfg(test)]
    hit_tests: u64,
}

#[derive(Resource, Default)]
struct UiHitTestSummaryGate {
    components: Vec<ComponentId>,
    summary: UiComponentSummaryCache,
    last: Tick,
    initialized: bool,
}

pub(crate) fn collect_hit_test_changes(world: &mut World) {
    world.init_resource::<UiHitTestSummaryGate>();
    world.init_resource::<UiHoverValidation>();
    world.init_resource::<UiDirty>();
    let changed = world.resource_scope(|world, mut gate: Mut<UiHitTestSummaryGate>| {
        if !gate.initialized {
            gate.components = vec![
                world.register_component::<UiNode>(),
                world.register_component::<UiEnabled>(),
                world.register_component::<UiVisible>(),
                world.register_component::<UiParent>(),
                world.register_component::<UiChildren>(),
                world.register_component::<UiHitBox>(),
                world.register_component::<UiHitTestExclude>(),
            ];
            gate.initialized = true;
        }
        let gate = &mut *gate;
        let changed = gate
            .summary
            .changed_since(world, &gate.components, gate.last);
        gate.last = world.read_change_tick();
        changed
    });
    if changed
        && world
            .run_system_cached(collect_hit_test_changes_query)
            .is_err()
    {
        world
            .resource_mut::<UiDirty>()
            .mark_all(UiDirtyDomain::HitTest);
    }
    world.resource_mut::<UiHoverValidation>().prepared = true;
    world.increment_change_tick();
}

pub(crate) fn collect_hit_test_changes_query(
    changed: HitTestStructuralChanged,
    changed_hitboxes: Query<Entity, Changed<UiHitBox>>,
    children: Query<&UiChildren>,
    mut validation: ResMut<UiHoverValidation>,
    mut dirty: ResMut<UiDirty>,
) {
    for entity in &changed {
        let mut pending = vec![entity];
        let mut visited = std::collections::HashSet::new();
        while let Some(at) = pending.pop() {
            if !visited.insert(at) {
                continue;
            }
            dirty.mark(UiDirtyDomain::HitTest, at);
            if let Ok(descendants) = children.get(at) {
                pending.extend(descendants.0.iter().copied());
            }
        }
    }
    for entity in &changed_hitboxes {
        dirty.mark(UiDirtyDomain::HitTest, entity);
    }
    validation.prepared = true;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UiModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub super_key: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiPointerButton {
    Primary,
    Secondary,
    Middle,
    Other(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiWheelUnit {
    Lines,
    Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiKeyCode {
    Tab,
    Escape,
    Enter,
    Space,
    Backspace,
    Delete,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    PageUp,
    PageDown,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    F21,
    F22,
    F23,
    F24,
    F25,
    F26,
    F27,
    F28,
    F29,
    F30,
    F31,
    F32,
    F33,
    F34,
    F35,
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Comma,
    Backquote,
    Backslash,
    BracketLeft,
    BracketRight,
    Equal,
    Minus,
    Period,
    Quote,
    Semicolon,
    Slash,
    /// A physical printable key for terminal shortcuts with modifiers.
    Character(char),
    Function(u8),
    Insert,
    Other(u32),
}

impl UiKeyCode {
    /// Represent named printable and function keys by their character or
    /// number. Preserve explicit character case for terminal input.
    pub const fn key_value(self) -> Self {
        match self {
            Self::F1 => Self::Function(1),
            Self::F2 => Self::Function(2),
            Self::F3 => Self::Function(3),
            Self::F4 => Self::Function(4),
            Self::F5 => Self::Function(5),
            Self::F6 => Self::Function(6),
            Self::F7 => Self::Function(7),
            Self::F8 => Self::Function(8),
            Self::F9 => Self::Function(9),
            Self::F10 => Self::Function(10),
            Self::F11 => Self::Function(11),
            Self::F12 => Self::Function(12),
            Self::F13 => Self::Function(13),
            Self::F14 => Self::Function(14),
            Self::F15 => Self::Function(15),
            Self::F16 => Self::Function(16),
            Self::F17 => Self::Function(17),
            Self::F18 => Self::Function(18),
            Self::F19 => Self::Function(19),
            Self::F20 => Self::Function(20),
            Self::F21 => Self::Function(21),
            Self::F22 => Self::Function(22),
            Self::F23 => Self::Function(23),
            Self::F24 => Self::Function(24),
            Self::F25 => Self::Function(25),
            Self::F26 => Self::Function(26),
            Self::F27 => Self::Function(27),
            Self::F28 => Self::Function(28),
            Self::F29 => Self::Function(29),
            Self::F30 => Self::Function(30),
            Self::F31 => Self::Function(31),
            Self::F32 => Self::Function(32),
            Self::F33 => Self::Function(33),
            Self::F34 => Self::Function(34),
            Self::F35 => Self::Function(35),
            Self::A => Self::Character('a'),
            Self::B => Self::Character('b'),
            Self::C => Self::Character('c'),
            Self::D => Self::Character('d'),
            Self::E => Self::Character('e'),
            Self::F => Self::Character('f'),
            Self::G => Self::Character('g'),
            Self::H => Self::Character('h'),
            Self::I => Self::Character('i'),
            Self::J => Self::Character('j'),
            Self::K => Self::Character('k'),
            Self::L => Self::Character('l'),
            Self::M => Self::Character('m'),
            Self::N => Self::Character('n'),
            Self::O => Self::Character('o'),
            Self::P => Self::Character('p'),
            Self::Q => Self::Character('q'),
            Self::R => Self::Character('r'),
            Self::S => Self::Character('s'),
            Self::T => Self::Character('t'),
            Self::U => Self::Character('u'),
            Self::V => Self::Character('v'),
            Self::W => Self::Character('w'),
            Self::X => Self::Character('x'),
            Self::Y => Self::Character('y'),
            Self::Z => Self::Character('z'),
            Self::Digit0 => Self::Character('0'),
            Self::Digit1 => Self::Character('1'),
            Self::Digit2 => Self::Character('2'),
            Self::Digit3 => Self::Character('3'),
            Self::Digit4 => Self::Character('4'),
            Self::Digit5 => Self::Character('5'),
            Self::Digit6 => Self::Character('6'),
            Self::Digit7 => Self::Character('7'),
            Self::Digit8 => Self::Character('8'),
            Self::Digit9 => Self::Character('9'),
            Self::Space => Self::Character(' '),
            Self::Comma => Self::Character(','),
            Self::Backquote => Self::Character('`'),
            Self::Backslash => Self::Character('\\'),
            Self::BracketLeft => Self::Character('['),
            Self::BracketRight => Self::Character(']'),
            Self::Equal => Self::Character('='),
            Self::Minus => Self::Character('-'),
            Self::Period => Self::Character('.'),
            Self::Quote => Self::Character('\''),
            Self::Semicolon => Self::Character(';'),
            Self::Slash => Self::Character('/'),
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum UiInputEvent {
    Touch {
        window: Entity,
        id: u64,
        position: [f32; 2],
        phase: UiTouchPhase,
    },
    /// A positioned macOS trackpad sample, already converted to logical UI
    /// pixels by the host. `scale` is the incremental magnification ratio.
    TrackpadGesture(UiTrackpadGesture),
    PointerMove {
        window: Entity,
        position: [f32; 2],
        time_seconds: f64,
    },
    PointerButton {
        window: Entity,
        button: UiPointerButton,
        pressed: bool,
        position: [f32; 2],
        time_seconds: f64,
    },
    /// Modifier-bearing pointer edge for hosts that can query keyboard state
    /// while reading mouse button messages. Routing also emits the legacy
    /// pointer event variant so existing consumers keep working.
    PointerButtonWithModifiers {
        window: Entity,
        button: UiPointerButton,
        pressed: bool,
        position: [f32; 2],
        time_seconds: f64,
        modifiers: UiModifiers,
    },
    PointerCancel {
        window: Entity,
    },
    PointerLeave {
        window: Entity,
    },
    WindowBlur {
        window: Entity,
    },
    Key {
        window: Entity,
        key: UiKeyCode,
        pressed: bool,
        repeat: bool,
        modifiers: UiModifiers,
    },
    Text {
        window: Entity,
        text: String,
    },
    ImePreedit {
        window: Entity,
        text: String,
        cursor_range: Option<[usize; 2]>,
    },
    ImeCommit {
        window: Entity,
        text: String,
    },
    ImeDisabled {
        window: Entity,
    },
    Wheel {
        window: Entity,
        position: [f32; 2],
        delta: [f32; 2],
        unit: UiWheelUnit,
        modifiers: UiModifiers,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiTouchPhase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiGesturePhase {
    Started,
    Updated,
    Ended,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiTrackpadKind {
    Scroll,
    Magnify,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiTrackpadGesture {
    pub window: Entity,
    pub position: [f32; 2],
    pub delta: [f32; 2],
    pub scale: f32,
    pub kind: UiTrackpadKind,
    pub phase: UiGesturePhase,
    pub phased: bool,
}

#[derive(Resource, Debug, Default)]
pub struct UiInputQueue {
    events: VecDeque<UiInputEvent>,
}

impl UiInputQueue {
    /// Inspect pending platform input before routing consumes this frame's queue.
    pub fn iter(&self) -> impl Iterator<Item = &UiInputEvent> {
        self.events.iter()
    }

    pub fn push(&mut self, event: UiInputEvent) {
        self.events.push_back(event);
    }

    pub fn extend(&mut self, events: impl IntoIterator<Item = UiInputEvent>) {
        self.events.extend(events);
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum UiRoutedEvent {
    /// A touchscreen or trackpad gesture on an opted-in surface. `delta` and
    /// `scale` describe the change since the preceding event.
    SurfaceGesture {
        window: Entity,
        target: Entity,
        phase: UiGesturePhase,
        center: [f32; 2],
        delta: [f32; 2],
        scale: f32,
    },
    PointerEnter {
        window: Entity,
        target: Entity,
    },
    PointerLeave {
        window: Entity,
        target: Entity,
    },
    PointerMoved {
        window: Entity,
        target: Entity,
        position: [f32; 2],
        delta: [f32; 2],
        dragging: bool,
    },
    PointerDown {
        window: Entity,
        target: Entity,
        button: UiPointerButton,
        position: [f32; 2],
    },
    /// Modifier annotation for the matching legacy [`Self::PointerDown`].
    /// Consumers should handle only one of the two variants per pointer edge.
    PointerDownWithModifiers {
        window: Entity,
        target: Entity,
        button: UiPointerButton,
        position: [f32; 2],
        modifiers: UiModifiers,
    },
    PointerUp {
        window: Entity,
        target: Entity,
        button: UiPointerButton,
        position: [f32; 2],
        cancelled: bool,
    },
    /// Modifier annotation for a non-cancelled [`Self::PointerUp`].
    PointerUpWithModifiers {
        window: Entity,
        target: Entity,
        button: UiPointerButton,
        position: [f32; 2],
        modifiers: UiModifiers,
    },
    Click {
        window: Entity,
        target: Entity,
        button: UiPointerButton,
        click_count: u32,
        position: [f32; 2],
    },
    /// Modifier annotation for the matching legacy [`Self::Click`].
    /// Consumers should handle only one of the two variants per click.
    ClickWithModifiers {
        window: Entity,
        target: Entity,
        button: UiPointerButton,
        click_count: u32,
        position: [f32; 2],
        modifiers: UiModifiers,
    },
    PointerCancel {
        window: Entity,
        target: Entity,
    },
    Wheel {
        window: Entity,
        target: Entity,
        position: [f32; 2],
        delta: [f32; 2],
        unit: UiWheelUnit,
        modifiers: UiModifiers,
    },
    Key {
        window: Entity,
        target: Entity,
        key: UiKeyCode,
        pressed: bool,
        repeat: bool,
        modifiers: UiModifiers,
    },
    Text {
        window: Entity,
        target: Entity,
        text: String,
    },
    ImePreedit {
        window: Entity,
        target: Entity,
        text: String,
        cursor_range: Option<[usize; 2]>,
    },
    ImeCommit {
        window: Entity,
        target: Entity,
        text: String,
    },
    ImeDisabled {
        window: Entity,
        target: Entity,
    },
    FocusChanged {
        window: Entity,
        previous: Option<Entity>,
        current: Option<Entity>,
    },
}

#[derive(Resource, Debug, Default)]
pub struct UiRoutedEvents {
    /// Events are replaced on every routing pass; consumers should drain or
    /// copy them before the next update.
    pub events: Vec<UiRoutedEvent>,
}

impl UiRoutedEvents {
    pub fn clear(&mut self) {
        self.events.clear();
    }
}

mod process;
pub use process::{process_ui_input, refresh_ui_hover};
pub use validate::clear_invalid_ui_focus;

mod pointer;
use pointer::*;

mod touch;
use touch::*;

mod trackpad;
use trackpad::*;

mod focus;
use focus::*;

mod validate;
use validate::*;

// Keep the rectangle type available as part of this module's routing contract.
const _: Option<UiRect> = None;

#[cfg(test)]
#[path = "input/tests.rs"]
mod tests;
