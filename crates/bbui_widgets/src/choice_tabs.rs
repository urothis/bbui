//! Compact, single-choice tabs for settings and view modes.

use bbui_core::{UiDirty, UiDirtyDomain, UiFocusable, UiTabIndex};
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_style::{Rgba, Theme, UiReducedMotion};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::prelude::Component;
use bevy_ecs::prelude::{Changed, Commands, Entity, Or, Query, Res, ResMut, With, World};
use bevy_time::Time;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceTabsVariant {
    Pill,
    Outline,
    Underline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceTabsCorners {
    Rounded,
    Square,
}

/// Accessibility semantics for the generated option controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceTabSemantics {
    Selection,
    Tabs,
}

/// Paint treatment for compact choices. These treatments are available to any theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChoiceTabsTreatment {
    #[default]
    Standard,
    Segmented {
        subtle: bool,
    },
    Rail {
        subtle: bool,
    },
    LampBars,
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct ChoiceTabs {
    pub options: Vec<String>,
    pub selected: usize,
    pub variant: ChoiceTabsVariant,
    pub corners: ChoiceTabsCorners,
    pub semantics: ChoiceTabSemantics,
    pub treatment: ChoiceTabsTreatment,
    pub enabled: bool,
    /// Optional selected fill for each option; the theme accent is the fallback.
    pub selected_colors: Vec<Option<Rgba>>,
    /// Optional selected text color for each option; the variant's ink is the fallback.
    pub selected_foregrounds: Vec<Option<Rgba>>,
    /// Rendered selection position in option units; smoothly approaches `selected`.
    pub visual_index: f32,
    /// Opt out of the moving selection when cells have independent state visuals.
    pub animate_selection: bool,
}

impl crate::WidgetDefinition for ChoiceTabs {
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(
            UiLength::Px(300.0),
            if matches!(self.treatment, ChoiceTabsTreatment::Segmented { .. }) {
                UiLength::Auto
            } else {
                UiLength::Px(34.0)
            },
        )
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        // A declarative rebuild supplies a new target. Keep the paint position
        // for the same cells, including when retargeting partway through a slide.
        let mut next = self.clone();
        if next.animate_selection
            && let Some(previous) = world.get::<Self>(entity)
            && previous.options == next.options
            && previous.visual_index.is_finite()
        {
            next.visual_index = previous.visual_index;
        }
        world
            .entity_mut(entity)
            .insert((next, UiFocusable, UiTabIndex(0)));
    }
}

impl ChoiceTabs {
    pub fn new(options: impl IntoIterator<Item = impl Into<String>>, selected: usize) -> Self {
        let options: Vec<String> = options.into_iter().map(Into::into).collect();
        let selected = selected.min(options.len().saturating_sub(1));
        Self {
            options,
            selected,
            variant: ChoiceTabsVariant::Pill,
            corners: ChoiceTabsCorners::Rounded,
            semantics: ChoiceTabSemantics::Selection,
            treatment: ChoiceTabsTreatment::Standard,
            enabled: true,
            selected_colors: Vec::new(),
            selected_foregrounds: Vec::new(),
            visual_index: selected as f32,
            animate_selection: true,
        }
    }

    pub fn with_variant(mut self, variant: ChoiceTabsVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn with_corners(mut self, corners: ChoiceTabsCorners) -> Self {
        self.corners = corners;
        self
    }

    pub fn with_semantics(mut self, semantics: ChoiceTabSemantics) -> Self {
        self.semantics = semantics;
        self
    }

    pub fn with_treatment(mut self, treatment: ChoiceTabsTreatment) -> Self {
        self.treatment = treatment;
        self
    }

    pub fn with_selected_colors(mut self, colors: impl IntoIterator<Item = Option<Rgba>>) -> Self {
        self.selected_colors = colors.into_iter().collect();
        self
    }

    pub fn with_selected_foregrounds(
        mut self,
        colors: impl IntoIterator<Item = Option<Rgba>>,
    ) -> Self {
        self.selected_foregrounds = colors.into_iter().collect();
        self
    }

    pub fn with_animated_selection(mut self, animate: bool) -> Self {
        self.animate_selection = animate;
        self
    }

    pub fn select(&mut self, index: usize) -> bool {
        if !self.enabled || index >= self.options.len() || index == self.selected {
            return false;
        }
        self.selected = index;
        true
    }
}

#[derive(Component)]
pub(crate) struct ChoiceTabAnimating {
    from: f32,
    target: usize,
    elapsed: f32,
}

#[expect(
    clippy::type_complexity,
    reason = "select changed tabs or those still animating"
)]
pub(crate) fn advance_choice_tabs(
    mut commands: Commands,
    time: Option<Res<Time>>,
    theme: Res<Theme>,
    reduced_motion: Option<Res<UiReducedMotion>>,
    mut dirty: Option<ResMut<UiDirty>>,
    mut tabs: Query<
        (Entity, &mut ChoiceTabs, Option<&mut ChoiceTabAnimating>),
        Or<(Changed<ChoiceTabs>, With<ChoiceTabAnimating>)>,
    >,
    scopes: crate::MotionThemes,
) {
    for (entity, mut tab, animating) in &mut tabs {
        let theme = scopes.get(entity).unwrap_or(&theme);
        let still =
            reduced_motion.as_ref().is_some_and(|setting| setting.0) || theme.motion_scale <= 0.0;
        let delta = time
            .as_ref()
            .map_or(0.0, |time| time.delta_secs())
            .clamp(0.0, 0.05);

        let spec = theme.motion.selector;
        let duration = spec.duration.as_secs_f32() * theme.motion_scale;
        let mut motion = ChoiceTabAnimating {
            from: tab.visual_index,
            target: tab.selected,
            elapsed: 0.,
        };
        if let Some(previous) = animating.as_ref()
            && previous.target == tab.selected
        {
            motion.from = previous.from;
            motion.elapsed = previous.elapsed;
        }
        motion.elapsed += delta;
        let next = if still
            || !tab.animate_selection
            || motion.elapsed >= duration
            || motion.from == tab.selected as f32
        {
            tab.selected as f32
        } else {
            motion.from
                + (tab.selected as f32 - motion.from) * spec.curve.sample(motion.elapsed / duration)
        };
        if next != tab.visual_index {
            // Selection changes use ChoiceTabs change detection. Motion only
            // changes paint and must not rebuild its accessible option rows.
            tab.bypass_change_detection().visual_index = next;
            if let Some(dirty) = &mut dirty {
                dirty.mark(UiDirtyDomain::Paint, entity);
            }
        }
        if next != tab.selected as f32 {
            if let Some(mut active) = animating {
                *active = motion;
            } else {
                commands.entity(entity).insert(motion);
            }
        } else if animating.is_some() {
            commands.entity(entity).remove::<ChoiceTabAnimating>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WidgetDefinition;

    #[test]
    fn rebuilding_same_options_preserves_in_flight_selection() {
        let mut world = World::new();
        let mut tabs = ChoiceTabs::new(["Off", "Low", "High"], 1);
        tabs.visual_index = 0.4;
        let entity = world.spawn(tabs).id();
        ChoiceTabs::new(["Off", "Low", "High"], 2).insert(&mut world, entity);
        let updated = world.get::<ChoiceTabs>(entity).unwrap();
        assert_eq!(updated.selected, 2);
        assert_eq!(updated.visual_index, 0.4);
        ChoiceTabs::new(["Dry", "Wet"], 1).insert(&mut world, entity);
        assert_eq!(world.get::<ChoiceTabs>(entity).unwrap().visual_index, 1.);
    }
}
