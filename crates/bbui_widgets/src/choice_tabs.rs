//! Compact, single-choice tabs for settings and view modes.

use bbui_style::{Theme, UiReducedMotion};
use bevy_ecs::prelude::Component;
use bevy_ecs::prelude::{Query, Res};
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

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct ChoiceTabs {
    pub options: Vec<String>,
    pub selected: usize,
    pub variant: ChoiceTabsVariant,
    pub corners: ChoiceTabsCorners,
    pub enabled: bool,
    /// Rendered selection position in option units; smoothly approaches `selected`.
    pub visual_index: f32,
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
            enabled: true,
            visual_index: selected as f32,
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

    pub fn select(&mut self, index: usize) -> bool {
        if !self.enabled || index >= self.options.len() || index == self.selected {
            return false;
        }
        self.selected = index;
        true
    }
}

pub(crate) fn advance_choice_tabs(
    time: Option<Res<Time>>,
    theme: Res<Theme>,
    reduced_motion: Option<Res<UiReducedMotion>>,
    mut tabs: Query<&mut ChoiceTabs>,
) {
    let still = reduced_motion.is_some_and(|setting| setting.0) || theme.motion_scale <= 0.0;
    let delta = time.map_or(0.0, |time| time.delta_secs()).clamp(0.0, 0.05);
    for mut tab in &mut tabs {
        let difference = tab.selected as f32 - tab.visual_index;
        if still {
            if difference != 0.0 {
                tab.visual_index = tab.selected as f32;
            }
            continue;
        }
        if difference.abs() < 0.002 {
            if difference != 0.0 {
                tab.visual_index = tab.selected as f32;
            }
            continue;
        }
        tab.visual_index += difference * (delta * 20.0 / theme.motion_scale).clamp(0.0, 1.0);
    }
}
