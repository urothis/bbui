//! Contextual shortcuts. Resolve from the focused node to its nearest modal boundary.
use super::*;
use bevy_platform::time::Instant;
use std::time::Duration;

/// Maximum pause between strokes. Duration::MAX disables expiry.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ChordTimeout(pub Duration);
impl Default for ChordTimeout {
    fn default() -> Self {
        Self(Duration::from_millis(1000))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stroke(pub UiKeyCode, pub UiModifiers);
impl Stroke {
    fn normalized(mut self) -> Self {
        use UiKeyCode::*;
        if let Character(ch) = self.0 {
            self.0 = match ch.to_ascii_lowercase() {
                'a' => A,
                'c' => C,
                'n' => N,
                'v' => V,
                'x' => X,
                'y' => Y,
                'z' => Z,
                ' ' => Space,
                c => Character(c),
            }
        }
        self
    }
    pub fn plain(key: UiKeyCode) -> Self {
        Self(key, UiModifiers::default())
    }
    pub fn control(key: UiKeyCode) -> Self {
        Self(
            key,
            UiModifiers {
                control: true,
                ..Default::default()
            },
        )
    }
}
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct KeyContext {
    pub name: String,
    timeout: Option<Duration>,
    bindings: Vec<(Vec<Stroke>, String)>,
}
impl KeyContext {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            bindings: vec![],
            timeout: None,
        }
    }
    /// Override the application timeout for sequences owned by this context.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }
    /// Within a context the last exact match wins. Exact matches precede longer prefixes.
    pub fn bind(
        mut self,
        keys: impl IntoIterator<Item = Stroke>,
        action: impl Into<String>,
    ) -> Self {
        let keys = keys.into_iter().map(Stroke::normalized).collect::<Vec<_>>();
        if !keys.is_empty() {
            self.bindings.push((keys, action.into()));
        }
        self
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispatchedAction {
    pub window: Entity,
    pub target: Entity,
    pub owner: Entity,
    pub context: String,
    pub id: String,
}
#[derive(Resource, Default)]
pub struct UiActions {
    /// Actions from the most recent input pass, in dispatch order.
    pub events: Vec<DispatchedAction>,
    pending: HashMap<Entity, Chord>,
}
struct Chord {
    deadline: Option<Instant>,
    owner: Entity,
    target: Entity,
    keys: Vec<Stroke>,
}
impl UiActions {
    pub fn pending(&self, window: Entity) -> bool {
        self.pending.contains_key(&window)
    }
    pub(crate) fn expire(&mut self, now: Instant) {
        self.pending
            .retain(|_, p| p.deadline.is_none_or(|end| now < end));
    }
    pub fn cancel(&mut self, window: Entity) {
        self.pending.remove(&window);
    }
}

pub(crate) fn route(world: &mut World, window: Entity, stroke: Stroke, repeat: bool) -> bool {
    let stroke = stroke.normalized();
    let Some(target) = world
        .resource::<UiFocus>()
        .state(window)
        .and_then(|s| s.focused)
    else {
        return false;
    };
    if !is_interactable_in_window(world, target, window)
        || world.get::<UiRawKeyboard>(target).is_some()
    {
        return false;
    }
    let modal = world
        .get_resource::<UiModalScopes>()
        .and_then(|s| s.0.get(&window))
        .copied();
    let pending = world.resource_mut::<UiActions>().pending.remove(&window);
    if let Some(mut chord) = pending.filter(|p| {
        p.deadline.is_none_or(|end| Instant::now() < end)
            && p.target == target
            && modal.is_none_or(|root| is_within_ui_subtree(world, p.owner, root))
            && is_within_ui_subtree(world, target, p.owner)
            && is_interactable_in_window(world, p.owner, window)
    }) {
        if stroke.0 == UiKeyCode::Escape {
            return true;
        }
        if repeat {
            world
                .resource_mut::<UiActions>()
                .pending
                .insert(window, chord);
            return true;
        }
        chord.keys.push(stroke);
        if dispatch(world, window, chord, false) {
            return true;
        }
    }
    let mut at = Some(target);
    let mut remaining = world.entities().len();
    while let Some(owner) = at {
        if remaining == 0 {
            break;
        }
        remaining -= 1;
        if world.get::<KeyContext>(owner).is_some()
            && dispatch(
                world,
                window,
                Chord {
                    deadline: None,
                    owner,
                    target,
                    keys: vec![stroke],
                },
                repeat,
            )
        {
            return true;
        }
        if Some(owner) == modal {
            break;
        }
        at = world.get::<UiParent>(owner).map(|p| p.0);
    }
    false
}
fn dispatch(world: &mut World, window: Entity, mut chord: Chord, repeat: bool) -> bool {
    let Some(context) = world.get::<KeyContext>(chord.owner) else {
        return false;
    };
    let mut prefix = false;
    for (binding, id) in context.bindings.iter().rev() {
        if binding == &chord.keys {
            let event = DispatchedAction {
                window,
                target: chord.target,
                owner: chord.owner,
                context: context.name.clone(),
                id: id.clone(),
            };
            world.resource_mut::<UiActions>().events.push(event);
            return true;
        }
        prefix |= binding.starts_with(&chord.keys);
    }
    if prefix && !repeat {
        let timeout = context.timeout.unwrap_or_else(|| {
            world
                .get_resource::<ChordTimeout>()
                .copied()
                .unwrap_or_default()
                .0
        });
        chord.deadline = Instant::now().checked_add(timeout);
        world
            .resource_mut::<UiActions>()
            .pending
            .insert(window, chord);
    }
    prefix
}
