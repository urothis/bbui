//! Window-scoped modal dialogs composed from ordinary BBUI widgets.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use bbui_core::{
    UiDirty, UiDirtyDomain, UiEnabled, UiFocus, UiKeyCode, UiModalScopes, UiRoutedEvent,
    UiRoutedEvents, UiSystems,
};
use bbui_layout::{Rect, UiAlign, UiEdges, UiJustify, UiLayoutNode, UiLayoutRoot, UiLength};
use bbui_motion::MotionCurve;
use bbui_render::{Primitive, UiVisualScale};
use bbui_style::{
    Rgba, ThemeColorToken, UiAnimationSpec, UiAutoAnimations, UiInlineStyle, UiReducedMotion,
    UiStyleProperty, UiStyleValue,
};
use bbui_text::UiFontFace;
use bbui_widgets::{
    UiVisualEffects, WidgetEvent, WidgetEventQueue, WidgetNode, WidgetTree, WidgetTreeError,
    overlay_motion::{animate_visual_scale, collect_subtree_opacity, set_subtree_opacity},
};
use bevy::prelude::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalAction {
    pub id: String,
    pub label: String,
}

impl ModalAction {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

pub(crate) fn raise_modal_content(node: &mut WidgetNode) {
    let local_z = node
        .style
        .as_ref()
        .and_then(|style| style.0.get(&UiStyleProperty::ZIndex))
        .and_then(|value| match value {
            UiStyleValue::Integer(value) => Some(*value),
            _ => None,
        })
        .or_else(|| node.layout.as_ref().map(|layout| layout.z_index))
        .unwrap_or_default();
    if local_z < 10_000 {
        node.style.get_or_insert_with(UiInlineStyle::default).set(
            UiStyleProperty::ZIndex,
            UiStyleValue::Integer((10_004 + local_z).max(10_003)),
        );
    }
    for child in &mut node.children {
        raise_modal_content(child);
    }
}

/// The host owns the decision represented by each action ID.
#[derive(Debug, Clone)]
pub struct ModalDialog {
    pub title: String,
    pub message: String,
    pub actions: Vec<ModalAction>,
    pub dismiss_on_escape: bool,
    pub appearance: Option<ModalDialogAppearance>,
    pub content: Option<WidgetNode>,
    pub full_screen: bool,
}

/// Optional window modal styling. The modal still owns focus and action routing.
#[derive(Debug, Clone)]
pub struct ModalDialogAppearance {
    /// Optional entry and exit motion. The modal owns the lifecycle and focus.
    pub motion: Option<ModalDialogMotion>,
    pub backdrop_style: UiInlineStyle,
    pub card_style: UiInlineStyle,
    pub content_style: UiInlineStyle,
    pub title_style: UiInlineStyle,
    pub message_style: UiInlineStyle,
    pub title_font_face: Option<UiFontFace>,
    pub message_font_face: Option<UiFontFace>,
    pub title_letter_spacing: Option<f32>,
    pub action_style: UiInlineStyle,
    pub action_font_face: Option<UiFontFace>,
    pub action_letter_spacing: Option<f32>,
    pub action_height: Option<f32>,
    pub action_styles: HashMap<String, UiInlineStyle>,
    pub action_effects: Option<UiVisualEffects>,
    pub action_effects_by_id: HashMap<String, UiVisualEffects>,
    pub card_paint: Option<Primitive>,
    pub backdrop_paint: Option<Primitive>,
    pub card_effects: Option<UiVisualEffects>,
    pub max_width: f32,
    pub padding: UiEdges,
    pub gap: f32,
}

impl Default for ModalDialogAppearance {
    fn default() -> Self {
        let mut backdrop_style = UiInlineStyle::default();
        backdrop_style.set(
            UiStyleProperty::Background,
            UiStyleValue::Color(Rgba(0.0, 0.0, 0.0, 0.62)),
        );
        backdrop_style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(0.0));
        let mut card_style = UiInlineStyle::default();
        card_style.set_color_token(UiStyleProperty::Background, ThemeColorToken::Surface);
        card_style.set_color_token(UiStyleProperty::BorderColor, ThemeColorToken::Border);
        card_style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(1.0));
        card_style.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_002));
        let mut content_style = UiInlineStyle::default();
        content_style.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
        let mut action_style = content_style.clone();
        action_style.set_color_token(UiStyleProperty::Background, ThemeColorToken::HoverSurface);
        Self {
            motion: None,
            backdrop_style,
            card_style,
            title_style: content_style.clone(),
            message_style: content_style.clone(),
            content_style,
            title_font_face: None,
            message_font_face: None,
            title_letter_spacing: None,
            action_style,
            action_font_face: None,
            action_letter_spacing: None,
            action_height: None,
            action_styles: HashMap::new(),
            action_effects: None,
            action_effects_by_id: HashMap::new(),
            card_paint: None,
            backdrop_paint: None,
            card_effects: None,
            max_width: 520.0,
            padding: UiEdges::all(20.0),
            gap: 12.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModalDialogMotion {
    pub enter: Duration,
    pub exit: Duration,
    pub travel: f32,
    pub curve: MotionCurve,
    pub scale: f32,
}

#[derive(Component)]
pub(crate) struct ModalDialogMarker(pub String);

impl ModalDialog {
    pub fn new(
        title: impl Into<String>,
        message: impl Into<String>,
        actions: Vec<ModalAction>,
    ) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            actions,
            dismiss_on_escape: true,
            appearance: None,
            content: None,
            full_screen: false,
        }
    }

    pub fn with_escape_dismissal(mut self, enabled: bool) -> Self {
        self.dismiss_on_escape = enabled;
        self
    }

    pub fn with_appearance(mut self, appearance: ModalDialogAppearance) -> Self {
        self.appearance = Some(appearance);
        self
    }

    /// Mount a composed BBUI tree as the dialog surface. Action buttons in the
    /// tree use `modal:action:{index}` keys in the order passed to `new`.
    pub fn with_content(mut self, content: WidgetNode) -> Self {
        self.content = Some(content);
        self
    }

    /// Fill the window. The host updates custom content when its viewport changes.
    pub fn full_screen(mut self) -> Self {
        self.full_screen = true;
        self
    }

    /// Use a model-backed view as the dialog body. The dialog owns the
    /// presentation and focus trap. The model outlives dismissal.
    pub fn show_view<M: crate::views::ViewModel>(
        self,
        world: &mut World,
        window: Entity,
        model: Entity,
    ) -> Result<(), ModalError> {
        let body =
            crate::views::bound_view::<M>(world, model).ok_or(ModalError::MissingMountedControl)?;
        self.present(
            world,
            window,
            Some(body.with_component(crate::views::ModalBody(window))),
        )
    }

    /// Show one dialog in `window`. Returns after mounting its widgets and trapping focus.
    pub fn show(self, world: &mut World, window: Entity) -> Result<(), ModalError> {
        self.present(world, window, None)
    }
    fn present(
        self,
        world: &mut World,
        window: Entity,
        body: Option<WidgetNode>,
    ) -> Result<(), ModalError> {
        let Some(window_state) = world.get::<Window>(window) else {
            return Err(ModalError::MissingWindow);
        };
        let dimensions = [
            window_state.resolution.width(),
            window_state.resolution.height(),
        ];
        if (self.actions.is_empty() && self.content.is_none() && body.is_none())
            || self.actions.iter().any(|action| action.id.is_empty())
        {
            return Err(ModalError::InvalidActions);
        }
        let mut ids = HashSet::new();
        if self.actions.iter().any(|action| !ids.insert(&action.id)) {
            return Err(ModalError::InvalidActions);
        }
        world.init_resource::<ModalDialogs>();
        if world
            .resource::<ModalDialogs>()
            .active
            .contains_key(&window)
        {
            return Err(ModalError::AlreadyOpen);
        }
        let retired = {
            let mut dialogs = world.resource_mut::<ModalDialogs>();
            let mut retired = Vec::new();
            dialogs.leaving.retain(|item| {
                if item.window == window {
                    retired.push(item.root);
                    false
                } else {
                    true
                }
            });
            retired
        };
        for root in retired {
            WidgetTree::unmount(world, root);
        }
        let appearance = self.appearance.clone().unwrap_or_default();
        let buttons = self.actions.iter().enumerate().map(|(index, action)| {
            let mut button = WidgetNode::button(action.label.clone())
                .with_key(format!("modal:action:{index}"))
                .with_style(
                    appearance
                        .action_styles
                        .get(&action.id)
                        .cloned()
                        .unwrap_or_else(|| appearance.action_style.clone()),
                );
            if let Some(face) = &appearance.action_font_face {
                button = button.with_font_face(face.clone());
            }
            if let Some(spacing) = appearance.action_letter_spacing {
                button = button.with_letter_spacing(spacing);
            }
            if let Some(height) = appearance.action_height {
                button = button.with_height(UiLength::Px(height));
            }
            if let Some(effects) = appearance
                .action_effects_by_id
                .get(&action.id)
                .or(appearance.action_effects.as_ref())
            {
                button = button.with_visual_effects(effects.clone());
            }
            button
        });
        let mut dialog_layout = UiLayoutNode::column(12.0);
        let max_width = if appearance.max_width.is_finite() {
            appearance.max_width.max(1.0)
        } else {
            520.0
        };
        if !self.full_screen {
            dialog_layout.max_size[0] = Some(max_width);
        }
        let mut title = WidgetNode::label(&self.title)
            .with_role("modal-title")
            .with_style(appearance.title_style.clone());
        if let Some(face) = &appearance.title_font_face {
            title = title.with_font_face(face.clone());
        }
        if let Some(spacing) = appearance.title_letter_spacing {
            title = title.with_letter_spacing(spacing);
        }
        let mut message = WidgetNode::label(&self.message)
            .with_role("modal-message")
            .with_style(appearance.message_style.clone());
        if let Some(face) = &appearance.message_font_face {
            message = message.with_font_face(face.clone());
        }
        let default_card = WidgetNode::column([
            title,
            message,
            WidgetNode::row(buttons)
                .with_gap(8.0)
                .with_style(appearance.content_style.clone()),
        ])
        .with_role("box")
        .with_style(appearance.card_style.clone())
        .with_width(UiLength::Fill(1.0))
        .with_padding(appearance.padding)
        .with_gap(appearance.gap);
        let mut card = self.content.unwrap_or(default_card);
        if let Some(body) = body {
            let index = card.children.len().saturating_sub(1);
            card.children.insert(index, body);
        }
        // Custom trees may contain ordinary controls whose local z-index is
        // zero. The card surface sits at 10_002, so those controls otherwise
        // occupy layout space while their paint remains hidden behind it.
        for child in &mut card.children {
            raise_modal_content(child);
        }
        let card = if let Some(paint) = appearance.card_paint {
            card.with_paint(paint)
        } else {
            card
        };
        let card = if let Some(effects) = appearance.card_effects {
            card.with_visual_effects(effects)
        } else {
            card
        };
        dialog_layout.z_index = 10_001;
        let mut dialog = WidgetNode::column([card])
            .with_key("modal:dialog")
            .with_role("modal-dialog")
            .with_accessible_name(&self.title)
            .with_layout(dialog_layout)
            .with_width(UiLength::Px(if self.full_screen {
                dimensions[0]
            } else {
                (dimensions[0] * 0.9).min(max_width)
            }));
        if self.full_screen {
            let mut dialog_style = UiInlineStyle::default();
            dialog_style.set(
                UiStyleProperty::Padding,
                UiStyleValue::Edges(UiEdges::all(0.0)),
            );
            dialog = dialog
                .with_height(UiLength::Px(dimensions[1]))
                .with_style(dialog_style);
        }
        let mut root_layout = UiLayoutNode::column(0.0);
        root_layout.align_items = UiAlign::Center;
        root_layout.justify_content = UiJustify::Center;
        root_layout.z_index = 10_000;
        let requested_motion = appearance.motion;
        let mut backdrop_style = appearance.backdrop_style;
        if self.full_screen {
            backdrop_style.set(
                UiStyleProperty::Padding,
                UiStyleValue::Edges(UiEdges::all(0.0)),
            );
        }
        let backdrop = WidgetNode::column([dialog])
            .with_key("modal:backdrop")
            .with_role("box")
            .with_layout(root_layout)
            .with_style(backdrop_style)
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Fill(1.0));
        let backdrop = if let Some(paint) = appearance.backdrop_paint {
            backdrop.with_paint(paint)
        } else {
            backdrop
        };
        let root = WidgetTree::new(backdrop)
            .spawn(world, None)
            .map_err(ModalError::Widget)?;
        world.entity_mut(root).insert(UiLayoutRoot::new(
            window,
            Rect::new(0.0, 0.0, dimensions[0], dimensions[1]),
            1.0,
        ));
        let Some(dialog_entity) = find_key(world, root, "modal:dialog") else {
            WidgetTree::unmount(world, root);
            return Err(ModalError::MissingMountedControl);
        };
        let buttons: Option<Vec<_>> = self
            .actions
            .into_iter()
            .enumerate()
            .map(|(index, action)| {
                find_key(world, root, &format!("modal:action:{index}"))
                    .map(|entity| (entity, action.id))
            })
            .collect();
        let Some(buttons) = buttons else {
            WidgetTree::unmount(world, root);
            return Err(ModalError::MissingMountedControl);
        };
        let motion = requested_motion.filter(|motion| {
            motion.scale.is_finite()
                && motion.scale > 0.0
                && world.contains_resource::<Time>()
                && !world
                    .get_resource::<UiReducedMotion>()
                    .is_some_and(|reduced| reduced.0)
                && !motion.enter.is_zero()
        });
        let opacity = motion.map(|motion| {
            world
                .entity_mut(dialog_entity)
                .insert(UiVisualScale(motion.scale));
            let mut opacity = Vec::new();
            collect_subtree_opacity(world, dialog_entity, &mut opacity);
            set_subtree_opacity(
                world,
                &opacity,
                0.0,
                Some(UiAnimationSpec::new(motion.enter).curve(motion.curve)),
            );
            set_dialog_travel(
                world,
                dialog_entity,
                motion.travel,
                motion.enter,
                motion.curve,
            );
            opacity
        });
        world
            .entity_mut(dialog_entity)
            .insert(ModalDialogMarker(self.title));
        let previous_focus = world
            .get_resource::<UiFocus>()
            .and_then(|focus| focus.state(window))
            .and_then(|state| state.focused);
        world.init_resource::<UiModalScopes>();
        world.resource_mut::<UiModalScopes>().0.insert(window, root);
        world
            .resource_mut::<UiDirty>()
            .mark_all(UiDirtyDomain::Accessibility);
        let mut focus = world.resource_mut::<UiFocus>();
        let state = focus.state_mut(window);
        state.focused = buttons
            .first()
            .map(|(entity, _)| *entity)
            .or(Some(dialog_entity));
        state.selection = None;
        state.captured = None;
        state.captured_button = None;
        state.press_position = None;
        focus.set_active(window);
        world.resource_mut::<ModalDialogs>().active.insert(
            window,
            ActiveModal {
                root,
                dialog: dialog_entity,
                buttons,
                previous_focus,
                dismiss_on_escape: self.dismiss_on_escape,
                full_screen: self.full_screen,
                max_width,
                motion,
                opacity,
                entry_pending: if motion.is_some() { 2 } else { 0 },
            },
        );
        Ok(())
    }
}

#[derive(Debug)]
pub enum ModalError {
    MissingWindow,
    MissingMountedControl,
    AlreadyOpen,
    InvalidActions,
    Widget(WidgetTreeError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalDismissal {
    Action(String),
    Escape,
    Programmatic,
}

#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct ModalEvent {
    pub window: Entity,
    pub dismissal: ModalDismissal,
}

struct ActiveModal {
    root: Entity,
    dialog: Entity,
    buttons: Vec<(Entity, String)>,
    previous_focus: Option<Entity>,
    dismiss_on_escape: bool,
    full_screen: bool,
    max_width: f32,
    motion: Option<ModalDialogMotion>,
    opacity: Option<Vec<(Entity, f32)>>,
    entry_pending: u8,
}

struct LeavingModal {
    window: Entity,
    root: Entity,
    until: Duration,
}

/// Read this resource to suspend application input, such as a 3D viewport,
/// while a dialog is open in the same window.
#[derive(Resource, Default)]
pub struct ModalDialogs {
    active: HashMap<Entity, ActiveModal>,
    leaving: Vec<LeavingModal>,
}

fn set_dialog_travel(
    world: &mut World,
    dialog: Entity,
    travel: f32,
    duration: Duration,
    curve: MotionCurve,
) {
    if world.get_entity(dialog).is_err() {
        return;
    }
    let mut style = world
        .get::<UiInlineStyle>(dialog)
        .cloned()
        .unwrap_or_default();
    style.set(UiStyleProperty::TranslateY, UiStyleValue::Scalar(travel));
    world.entity_mut(dialog).insert(style);
    let mut animations = world
        .get::<UiAutoAnimations>(dialog)
        .cloned()
        .unwrap_or_default();
    animations.set(
        UiStyleProperty::TranslateY,
        UiAnimationSpec::new(duration).curve(curve),
    );
    world.entity_mut(dialog).insert(animations);
}

fn advance_modal_motion(world: &mut World) {
    let now = world
        .get_resource::<Time>()
        .map(Time::elapsed)
        .unwrap_or_default();
    let reduced = world
        .get_resource::<UiReducedMotion>()
        .is_some_and(|motion| motion.0);
    let entering: Vec<_> = world
        .resource::<ModalDialogs>()
        .active
        .iter()
        .filter_map(|(&window, active)| (active.entry_pending > 0).then_some(window))
        .collect();
    for window in entering {
        let transition = {
            let mut dialogs = world.resource_mut::<ModalDialogs>();
            let Some(active) = dialogs.active.get_mut(&window) else {
                continue;
            };
            active.entry_pending -= 1;
            (active.entry_pending == 0)
                .then(|| Some((active.dialog, active.motion?, active.opacity.clone()?)))
                .flatten()
        };
        if let Some((dialog, motion, opacity)) = transition {
            set_subtree_opacity(
                world,
                &opacity,
                1.0,
                Some(UiAnimationSpec::new(motion.enter).curve(motion.curve)),
            );
            set_dialog_travel(world, dialog, 0.0, motion.enter, motion.curve);
            animate_visual_scale(world, dialog, 1.0, motion.enter, motion.curve);
        }
    }
    let leaving = &mut world.resource_mut::<ModalDialogs>().leaving;
    let mut finished = Vec::new();
    leaving.retain(|item| {
        if reduced || now >= item.until {
            finished.push(item.root);
            false
        } else {
            true
        }
    });
    for root in finished {
        WidgetTree::unmount(world, root);
    }
}

impl ModalDialogs {
    pub fn is_open(&self, window: Entity) -> bool {
        self.active.contains_key(&window)
    }
}

fn find_key(world: &World, root: Entity, key: &str) -> Option<Entity> {
    crate::views::ViewMount(root).keyed(world, key)
}

/// Close the active dialog without selecting an action.
pub fn dismiss_dialog(world: &mut World, window: Entity) -> bool {
    finish_dialog(world, window, ModalDismissal::Programmatic)
}

fn finish_dialog(world: &mut World, window: Entity, dismissal: ModalDismissal) -> bool {
    let Some(active) = world.resource_mut::<ModalDialogs>().active.remove(&window) else {
        return false;
    };
    world.resource_mut::<UiModalScopes>().0.remove(&window);
    world
        .resource_mut::<UiDirty>()
        .mark_all(UiDirtyDomain::Accessibility);
    let motion = active.motion.filter(|motion| {
        motion.scale.is_finite()
            && motion.scale > 0.0
            && !motion.exit.is_zero()
            && world.contains_resource::<Time>()
            && !world
                .get_resource::<UiReducedMotion>()
                .is_some_and(|reduced| reduced.0)
    });
    if let Some(motion) = motion {
        world.entity_mut(active.root).insert(UiEnabled(false));
        set_subtree_opacity(
            world,
            active.opacity.as_deref().unwrap_or(&[]),
            0.0,
            Some(UiAnimationSpec::new(motion.exit).curve(motion.curve)),
        );
        set_dialog_travel(
            world,
            active.dialog,
            motion.travel,
            motion.exit,
            motion.curve,
        );
        animate_visual_scale(
            world,
            active.dialog,
            motion.scale,
            motion.exit,
            motion.curve,
        );
        let now = world.resource::<Time>().elapsed();
        world
            .resource_mut::<ModalDialogs>()
            .leaving
            .push(LeavingModal {
                window,
                root: active.root,
                until: now + motion.exit,
            });
    } else {
        WidgetTree::unmount(world, active.root);
    }
    let restored = active
        .previous_focus
        .filter(|entity| bbui_core::is_interactable_in_window(world, *entity, window));
    let mut focus = world.resource_mut::<UiFocus>();
    let state = focus.state_mut(window);
    state.focused = restored;
    state.selection = None;
    focus.set_active(window);
    world
        .resource_mut::<Messages<ModalEvent>>()
        .write(ModalEvent { window, dismissal });
    true
}

fn process_modal_events(world: &mut World) {
    if world.resource::<ModalDialogs>().active.is_empty() {
        return;
    }
    let mut dismissals = Vec::new();
    let activated: HashSet<_> = world
        .resource::<WidgetEventQueue>()
        .0
        .iter()
        .filter_map(|event| {
            if let WidgetEvent::Activated { target } = event {
                Some(*target)
            } else {
                None
            }
        })
        .collect();
    for (&window, active) in &world.resource::<ModalDialogs>().active {
        if world.get::<bbui_core::UiNode>(active.root).is_none()
            || world.get::<Window>(window).is_none()
        {
            dismissals.push((window, ModalDismissal::Programmatic));
        } else if let Some((_, action)) = active.buttons.iter().find(|(entity, _)| activated.contains(entity)) {
            dismissals.push((window, ModalDismissal::Action(action.clone())));
        } else if active.dismiss_on_escape && world.resource::<UiRoutedEvents>().events.iter().any(|event| {
            matches!(event, UiRoutedEvent::Key { window: owner, key: UiKeyCode::Escape, pressed: true, .. } if *owner == window)
        }) {
            dismissals.push((window, ModalDismissal::Escape));
        }
    }
    for (window, dismissal) in dismissals {
        let buttons: HashSet<_> = world.resource::<ModalDialogs>().active[&window]
            .buttons
            .iter()
            .map(|(entity, _)| *entity)
            .collect();
        world.resource_mut::<WidgetEventQueue>().0.retain(
            |event| !matches!(event, WidgetEvent::Activated { target } if buttons.contains(target)),
        );
        finish_dialog(world, window, dismissal);
    }
}

fn sync_modal_width(
    windows: Query<&Window>,
    dialogs: Res<ModalDialogs>,
    mut styles: Query<&mut UiInlineStyle>,
) {
    for (&window, active) in &dialogs.active {
        let (Ok(window), Ok(mut style)) = (windows.get(window), styles.get_mut(active.dialog))
        else {
            continue;
        };
        let width = UiStyleValue::Length(UiLength::Px(if active.full_screen {
            window.resolution.width()
        } else {
            (window.resolution.width() * 0.9).min(active.max_width)
        }));
        if style.0.get(&UiStyleProperty::Width) != Some(&width) {
            style.set(UiStyleProperty::Width, width);
        }
        if active.full_screen {
            let height = UiStyleValue::Length(UiLength::Px(window.resolution.height()));
            if style.0.get(&UiStyleProperty::Height) != Some(&height) {
                style.set(UiStyleProperty::Height, height);
            }
        }
    }
}

pub struct ModalPlugin;

impl Plugin for ModalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModalDialogs>()
            .init_resource::<UiModalScopes>()
            .add_message::<ModalEvent>()
            .add_systems(PreUpdate, sync_modal_width)
            .add_systems(PreUpdate, advance_modal_motion)
            .add_systems(
                Update,
                process_modal_events
                    .in_set(UiSystems::Widgets)
                    .after(bbui_widgets::actions::apply_widget_actions),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_core::{UiInputEvent, UiInputQueue, UiModifiers, UiPointerButton};
    use bbui_layout::UiLayoutResult;
    use bevy::{
        asset::AssetPlugin, clipboard::ClipboardPlugin, input::InputPlugin, window::PrimaryWindow,
    };

    fn app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .add_plugins(WindowPlugin {
                primary_window: None,
                ..default()
            })
            .add_plugins((ImagePlugin::default(), InputPlugin, ClipboardPlugin))
            .add_plugins(crate::BbuiPlugin);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let base = WidgetTree::new(WidgetNode::button("Behind dialog"))
            .spawn(app.world_mut(), None)
            .unwrap();
        app.world_mut().entity_mut(base).insert(UiLayoutRoot::new(
            window,
            Rect::new(0.0, 0.0, 1280.0, 720.0),
            1.0,
        ));
        app.update();
        (app, window, base)
    }

    #[test]
    fn model_survives_dialog_and_updates_its_second_host() {
        use crate::views::{ViewAppExt, ViewFrame, ViewModel, ViewMount, bound_view};
        #[derive(Component, Debug, PartialEq)]
        struct State(u32);
        #[derive(Component, Debug, PartialEq, Clone)]
        struct Increment;
        impl ViewModel for State {
            fn view(&self) -> WidgetNode {
                WidgetNode::column([
                    WidgetNode::button("Increment").with_component(Increment),
                    WidgetNode::label(self.0.to_string()).with_key("display"),
                ])
            }
            fn update(frame: ViewFrame<Self>) -> bool {
                frame.actions::<Increment>(|state, _, event| {
                    if matches!(event, WidgetEvent::Activated { .. }) {
                        state.0 += 1
                    }
                });
                false
            }
        }
        let (mut app, window, _) = app();
        app.register_view::<State>();
        let w = app.world_mut();
        let id = w.spawn(State(0)).id();
        let camera = w.spawn_empty().id();
        let tree = WidgetTree::new(bound_view::<State>(w, id).unwrap());
        let mirror = ViewMount::surface(w, tree, camera, Rect::new(0., 0., 240., 100.)).unwrap();
        ModalDialog::new("Settings", "", vec![ModalAction::new("ok", "OK")])
            .show_view::<State>(w, window, id)
            .unwrap();
        let target = w
            .query_filtered::<Entity, With<Increment>>()
            .iter(w)
            .find(|e| ViewMount::owner(w, *e) != Some(mirror))
            .unwrap();
        w.resource_mut::<WidgetEventQueue>()
            .0
            .push(WidgetEvent::Activated { target });
        app.update();
        let w = app.world_mut();
        let text = mirror.keyed(w, "display").unwrap();
        assert_eq!(w.get::<bbui_widgets::Label>(text).unwrap().text, "1");
        assert!(dismiss_dialog(w, window));
        assert_eq!(w.get::<State>(id).unwrap().0, 1);
        assert!(w.get::<bbui_layout::UiFixedLayoutRoot>(mirror.0).is_some());
    }

    #[test]
    fn animated_modal_keeps_exit_tree_only_until_motion_finishes() {
        let (mut app, window, base) = app();
        let motion = ModalDialogMotion {
            enter: Duration::from_millis(140),
            exit: Duration::from_millis(140),
            travel: 8.0,
            curve: MotionCurve::EaseOut,
            scale: 0.96,
        };
        ModalDialog::new("Title", "Message", vec![ModalAction::new("ok", "OK")])
            .with_appearance(ModalDialogAppearance {
                motion: Some(motion),
                ..Default::default()
            })
            .show(app.world_mut(), window)
            .unwrap();
        let (root, dialog) = {
            let active = &app.world().resource::<ModalDialogs>().active[&window];
            (active.root, active.dialog)
        };
        assert_eq!(
            app.world().get::<UiVisualScale>(dialog),
            Some(&UiVisualScale(0.96))
        );
        assert_eq!(
            app.world()
                .get::<UiInlineStyle>(dialog)
                .unwrap()
                .0
                .get(&UiStyleProperty::Opacity),
            Some(&UiStyleValue::Scalar(0.0))
        );
        app.update();
        assert_eq!(
            app.world()
                .get::<UiInlineStyle>(dialog)
                .unwrap()
                .0
                .get(&UiStyleProperty::Opacity),
            Some(&UiStyleValue::Scalar(0.0))
        );
        app.update();
        assert_eq!(
            app.world()
                .get::<UiInlineStyle>(dialog)
                .unwrap()
                .0
                .get(&UiStyleProperty::Opacity),
            Some(&UiStyleValue::Scalar(1.0))
        );
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(141),
        ));
        app.update();
        assert!(
            app.world()
                .get::<bbui_style::UiComputedStyle>(dialog)
                .and_then(|style| style.scalar(UiStyleProperty::Opacity))
                .is_some_and(|value| value > 0.9)
        );
        assert_eq!(
            app.world().get::<UiVisualScale>(dialog),
            Some(&UiVisualScale(1.0))
        );
        assert!(dismiss_dialog(app.world_mut(), window));
        assert!(!app.world().resource::<ModalDialogs>().is_open(window));
        assert!(app.world().get_entity(root).is_ok());
        assert!(!bbui_core::is_interactable_in_window(
            app.world(),
            dialog,
            window
        ));
        assert!(bbui_core::is_interactable_in_window(
            app.world(),
            base,
            window
        ));
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(141));
        advance_modal_motion(app.world_mut());
        assert!(app.world().get_entity(root).is_err());
        assert!(app.world().resource::<ModalDialogs>().leaving.is_empty());
    }

    #[test]
    fn reduced_motion_mounts_and_removes_modal_without_transition() {
        let (mut app, window, _) = app();
        app.insert_resource(UiReducedMotion(true));
        ModalDialog::new("Title", "Message", vec![ModalAction::new("ok", "OK")])
            .with_appearance(ModalDialogAppearance {
                motion: Some(ModalDialogMotion {
                    enter: Duration::from_millis(140),
                    exit: Duration::from_millis(140),
                    travel: 8.0,
                    curve: MotionCurve::EaseOut,
                    scale: 0.96,
                }),
                ..Default::default()
            })
            .show(app.world_mut(), window)
            .unwrap();
        let active = &app.world().resource::<ModalDialogs>().active[&window];
        let root = active.root;
        let dialog = active.dialog;
        assert!(app.world().get::<UiVisualScale>(dialog).is_none());
        assert!(
            app.world()
                .get::<UiInlineStyle>(dialog)
                .is_none_or(|style| !style.0.contains_key(&UiStyleProperty::Opacity))
        );
        assert!(dismiss_dialog(app.world_mut(), window));
        assert!(app.world().get_entity(root).is_err());
        assert!(app.world().resource::<ModalDialogs>().leaving.is_empty());
    }

    #[test]
    fn new_modal_retires_previous_exit_tree_in_same_window() {
        let (mut app, window, _) = app();
        let appearance = ModalDialogAppearance {
            motion: Some(ModalDialogMotion {
                enter: Duration::from_millis(140),
                exit: Duration::from_millis(140),
                travel: 8.0,
                curve: MotionCurve::EaseOut,
                scale: 0.96,
            }),
            ..Default::default()
        };
        ModalDialog::new("First", "", vec![ModalAction::new("ok", "OK")])
            .with_appearance(appearance.clone())
            .show(app.world_mut(), window)
            .unwrap();
        let old_root = app.world().resource::<ModalDialogs>().active[&window].root;
        assert!(dismiss_dialog(app.world_mut(), window));
        assert!(app.world().get_entity(old_root).is_ok());
        ModalDialog::new("Second", "", vec![ModalAction::new("ok", "OK")])
            .with_appearance(appearance)
            .show(app.world_mut(), window)
            .unwrap();
        assert!(app.world().get_entity(old_root).is_err());
        assert!(app.world().resource::<ModalDialogs>().leaving.is_empty());
        assert!(app.world().resource::<ModalDialogs>().is_open(window));
    }

    #[test]
    fn full_screen_custom_dialog_without_actions_is_programmatically_dismissible() {
        let (mut app, window, base) = app();
        app.world_mut()
            .resource_mut::<UiFocus>()
            .state_mut(window)
            .focused = Some(base);
        ModalDialog::new("Emergency", "", vec![])
            .with_content(WidgetNode::overlay([WidgetNode::label("EMERGENCY")]))
            .with_escape_dismissal(false)
            .full_screen()
            .show(app.world_mut(), window)
            .unwrap();
        app.update();
        let active = &app.world().resource::<ModalDialogs>().active[&window];
        let dialog = active.dialog;
        let rect = app.world().get::<UiLayoutResult>(dialog).unwrap().rect;
        assert_eq!([rect.width, rect.height], [1280.0, 720.0]);
        assert_eq!(
            app.world()
                .resource::<UiFocus>()
                .state(window)
                .unwrap()
                .focused,
            Some(dialog)
        );
        assert!(!bbui_core::is_interactable_in_window(
            app.world(),
            base,
            window
        ));
        app.world_mut()
            .resource_mut::<UiInputQueue>()
            .push(UiInputEvent::Key {
                window,
                key: UiKeyCode::Escape,
                pressed: true,
                repeat: false,
                modifiers: UiModifiers::default(),
            });
        app.update();
        assert!(app.world().resource::<ModalDialogs>().is_open(window));
        assert!(dismiss_dialog(app.world_mut(), window));
        assert_eq!(
            app.world()
                .resource::<UiFocus>()
                .state(window)
                .unwrap()
                .focused,
            Some(base)
        );
    }

    #[test]
    fn custom_modal_max_width_survives_updates_and_window_resize() {
        let (mut app, window, _) = app();
        let appearance = ModalDialogAppearance {
            max_width: 800.0,
            ..Default::default()
        };
        ModalDialog::new("Title", "Message", vec![ModalAction::new("ok", "OK")])
            .with_appearance(appearance)
            .show(app.world_mut(), window)
            .unwrap();
        app.update();
        let dialog = app.world().resource::<ModalDialogs>().active[&window].dialog;
        assert_eq!(
            app.world()
                .get::<UiLayoutResult>(dialog)
                .unwrap()
                .rect
                .width,
            800.0
        );

        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(700.0, 720.0);
        app.update();
        assert_eq!(
            app.world()
                .get::<UiLayoutResult>(dialog)
                .unwrap()
                .rect
                .width,
            630.0
        );

        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(1280.0, 720.0);
        app.update();
        assert_eq!(
            app.world()
                .get::<UiLayoutResult>(dialog)
                .unwrap()
                .rect
                .width,
            800.0
        );
    }

    #[test]
    fn dialog_traps_focus_blocks_background_and_restores_focus() {
        let (mut app, window, base) = app();
        app.world_mut()
            .resource_mut::<UiFocus>()
            .state_mut(window)
            .focused = Some(base);
        ModalDialog::new(
            "Unsaved work",
            "Save changes before closing?",
            vec![
                ModalAction::new("save", "Save"),
                ModalAction::new("cancel", "Cancel"),
            ],
        )
        .show(app.world_mut(), window)
        .unwrap();
        app.update();
        assert!(app.world().resource::<ModalDialogs>().is_open(window));
        let active = &app.world().resource::<ModalDialogs>().active[&window];
        assert!(!bbui_core::is_interactable_in_window(
            app.world(),
            base,
            window
        ));
        let first = active.buttons[0].0;
        let second = active.buttons[1].0;
        assert_eq!(
            app.world()
                .resource::<UiFocus>()
                .state(window)
                .unwrap()
                .focused,
            Some(first)
        );
        let root_rect = app.world().get::<UiLayoutResult>(active.root).unwrap().rect;
        let dialog_entity = find_key(app.world(), active.root, "modal:dialog").unwrap();
        let dialog_rect = app
            .world()
            .get::<UiLayoutResult>(dialog_entity)
            .unwrap()
            .rect;
        assert!(dialog_rect.x > root_rect.x && dialog_rect.right() < root_rect.right());
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(400.0, 500.0);
        app.update();
        app.update();
        let resized = app
            .world()
            .get::<UiLayoutResult>(dialog_entity)
            .unwrap()
            .rect;
        assert_eq!(resized.width, 360.0);
        assert_eq!(resized.x, 20.0);
        assert_eq!(
            app.world()
                .get::<bevy::a11y::AccessibilityNode>(dialog_entity)
                .unwrap()
                .0
                .role(),
            accesskit::Role::Dialog,
        );
        assert!(
            app.world()
                .get::<bevy::a11y::AccessibilityNode>(base)
                .unwrap()
                .0
                .is_hidden()
        );
        let behind = app.world().get::<UiLayoutResult>(base).unwrap().rect;
        let position = [
            behind.x + behind.width * 0.5,
            behind.y + behind.height * 0.5,
        ];
        app.world_mut()
            .resource_mut::<UiInputQueue>()
            .push(UiInputEvent::PointerButton {
                window,
                button: UiPointerButton::Primary,
                pressed: true,
                position,
                time_seconds: 1.0,
            });
        app.update();
        assert!(
            !app.world()
                .resource::<UiRoutedEvents>()
                .events
                .iter()
                .any(|event| {
                    matches!(event, UiRoutedEvent::PointerDown { target, .. } if *target == base)
                })
        );
        app.world_mut()
            .resource_mut::<UiInputQueue>()
            .push(UiInputEvent::Key {
                window,
                key: UiKeyCode::Tab,
                pressed: true,
                repeat: false,
                modifiers: UiModifiers::default(),
            });
        app.update();
        assert_eq!(
            app.world()
                .resource::<UiFocus>()
                .state(window)
                .unwrap()
                .focused,
            Some(second)
        );
        app.world_mut()
            .resource_mut::<UiInputQueue>()
            .push(UiInputEvent::Key {
                window,
                key: UiKeyCode::Enter,
                pressed: true,
                repeat: false,
                modifiers: UiModifiers::default(),
            });
        app.update();
        assert!(!app.world().resource::<ModalDialogs>().is_open(window));
        assert!(
            !app.world()
                .resource::<ModalDialogs>()
                .active
                .contains_key(&window)
        );
        assert_eq!(
            app.world()
                .resource::<UiFocus>()
                .state(window)
                .unwrap()
                .focused,
            Some(base)
        );
        assert!(bbui_core::is_interactable_in_window(
            app.world(),
            base,
            window
        ));
        assert!(
            app.world()
                .resource::<Messages<ModalEvent>>()
                .iter_current_update_messages()
                .any(|event| event.dismissal == ModalDismissal::Action("cancel".into()))
        );
    }

    #[test]
    fn escape_dismisses_only_when_enabled() {
        let (mut app, window, _) = app();
        let dialog = ModalDialog::new(
            "Delete",
            "Delete this area?",
            vec![ModalAction::new("delete", "Delete")],
        )
        .with_escape_dismissal(false);
        dialog.show(app.world_mut(), window).unwrap();
        app.update();
        app.world_mut()
            .resource_mut::<UiInputQueue>()
            .push(UiInputEvent::Key {
                window,
                key: UiKeyCode::Escape,
                pressed: true,
                repeat: false,
                modifiers: UiModifiers::default(),
            });
        app.update();
        assert!(
            app.world()
                .resource::<ModalDialogs>()
                .active
                .contains_key(&window)
        );
        assert!(dismiss_dialog(app.world_mut(), window));
        assert!(!dismiss_dialog(app.world_mut(), window));
    }
}
