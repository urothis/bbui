//! Small, non-interactive indicators that share BBUI's theme and style cascade.

use crate::{UiEffectColor, WidgetDefinition};
use bbui_core::{UiAccessibleName, UiDirtyDomain};
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_motion::MotionBinding;
use bbui_style::{Rgba, UiRole};
use bevy_ecs::change_detection::{DetectChanges, Ref};
use bevy_ecs::prelude::{Component, Entity, Query, With, World};

impl WidgetDefinition for Tag {
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(
            UiLength::Px((self.text.chars().count() as f32 * 8.0 + 20.0).max(32.0)),
            UiLength::Px(22.0),
        )
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        world
            .entity_mut(entity)
            .insert((self.clone(), UiRole::new("tag")));
        if world.get::<UiAccessibleName>(entity).is_none() {
            world
                .entity_mut(entity)
                .insert((UiAccessibleName(self.text.clone()), IndicatorAutoName));
        }
    }
}

impl WidgetDefinition for Badge {
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(
            UiLength::Px(if matches!(self.content, BadgeContent::Count(0)) {
                0.0
            } else {
                (self.label().chars().count() as f32 * 8.0 + 12.0).max(18.0)
            }),
            UiLength::Px(18.0),
        )
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        world
            .entity_mut(entity)
            .insert((self.clone(), UiRole::new("badge")));
        if world.get::<UiAccessibleName>(entity).is_none() {
            world
                .entity_mut(entity)
                .insert((UiAccessibleName(self.accessible_name()), IndicatorAutoName));
        }
    }
}

impl WidgetDefinition for KeyboardHint {
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(
            UiLength::Px((self.display().chars().count() as f32 * 8.0 + 16.0).max(24.0)),
            UiLength::Px(22.0),
        )
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        world
            .entity_mut(entity)
            .insert((self.clone(), UiRole::new("keyboard-hint")));
        if world.get::<UiAccessibleName>(entity).is_none() {
            world
                .entity_mut(entity)
                .insert((UiAccessibleName(self.display()), IndicatorAutoName));
        }
    }
}

#[derive(Component)]
pub(crate) struct IndicatorAutoName;

#[expect(
    clippy::type_complexity,
    reason = "the query observes three optional indicator components and their shared accessible name"
)]
pub(crate) fn sync_indicator_names(
    mut indicators: Query<
        (
            Option<Ref<Tag>>,
            Option<Ref<Badge>>,
            Option<Ref<KeyboardHint>>,
            &mut UiAccessibleName,
        ),
        With<IndicatorAutoName>,
    >,
) {
    for (tag, badge, hint, mut name) in &mut indicators {
        let updated = if let Some(tag) = tag.filter(|tag| tag.is_changed()) {
            Some(tag.text.clone())
        } else if let Some(badge) = badge.filter(|badge| badge.is_changed()) {
            Some(badge.accessible_name())
        } else {
            hint.filter(|hint| hint.is_changed())
                .map(|hint| hint.display())
        };
        if let Some(updated) = updated
            && name.0 != updated
        {
            name.0 = updated;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IndicatorTone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagAppearance {
    #[default]
    Filled,
    Outline,
}

/// A theme-aware palette for an indicator's rounded fill. `phase` is measured in turns.
#[derive(Debug, Clone, PartialEq)]
pub struct IndicatorGradient {
    pub colors: Vec<UiEffectColor>,
    pub phase: f32,
}

impl IndicatorGradient {
    pub fn new(colors: impl IntoIterator<Item = impl Into<UiEffectColor>>) -> Self {
        Self {
            colors: colors.into_iter().map(Into::into).collect(),
            phase: 0.0,
        }
    }

    pub fn with_phase(mut self, phase: f32) -> Self {
        self.phase = phase;
        self
    }
}

/// A compact label for a category or state. Inline styles can override its colors.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct Tag {
    pub text: String,
    pub tone: IndicatorTone,
    pub appearance: TagAppearance,
    pub color: Option<Rgba>,
    pub fill_gradient: Option<IndicatorGradient>,
}

impl Tag {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone: IndicatorTone::Neutral,
            appearance: TagAppearance::Filled,
            color: None,
            fill_gradient: None,
        }
    }

    pub fn tone(mut self, tone: IndicatorTone) -> Self {
        self.tone = tone;
        self
    }
    pub fn outline(mut self) -> Self {
        self.appearance = TagAppearance::Outline;
        self
    }
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }
    pub fn with_fill_gradient(
        mut self,
        colors: impl IntoIterator<Item = impl Into<UiEffectColor>>,
    ) -> Self {
        self.fill_gradient = Some(IndicatorGradient::new(colors));
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BadgeContent {
    Dot,
    Count(u32),
    Icon(String),
}

/// A dot, bounded count, or icon marker. Place it beside an icon or in an overlay.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct Badge {
    pub content: BadgeContent,
    pub tone: IndicatorTone,
    pub color: Option<Rgba>,
    pub fill_gradient: Option<IndicatorGradient>,
    pub max_count: u32,
}

impl Badge {
    pub fn dot() -> Self {
        Self {
            content: BadgeContent::Dot,
            tone: IndicatorTone::Accent,
            color: None,
            fill_gradient: None,
            max_count: 99,
        }
    }
    pub fn count(count: u32) -> Self {
        Self {
            content: BadgeContent::Count(count),
            ..Self::dot()
        }
    }
    pub fn icon(icon: impl Into<String>) -> Self {
        Self {
            content: BadgeContent::Icon(icon.into()),
            ..Self::dot()
        }
    }
    pub fn tone(mut self, tone: IndicatorTone) -> Self {
        self.tone = tone;
        self
    }
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }
    pub fn with_fill_gradient(
        mut self,
        colors: impl IntoIterator<Item = impl Into<UiEffectColor>>,
    ) -> Self {
        self.fill_gradient = Some(IndicatorGradient::new(colors));
        self
    }
    pub fn max_count(mut self, max: u32) -> Self {
        self.max_count = max.max(1);
        self
    }

    pub fn label(&self) -> String {
        match &self.content {
            BadgeContent::Dot => String::new(),
            BadgeContent::Count(count) if *count > self.max_count => format!("{}+", self.max_count),
            BadgeContent::Count(count) => count.to_string(),
            BadgeContent::Icon(icon) => icon.clone(),
        }
    }

    pub fn accessible_name(&self) -> String {
        match &self.content {
            BadgeContent::Dot => "Status indicator".to_owned(),
            BadgeContent::Count(count) => format!("Count: {count}"),
            BadgeContent::Icon(icon) => icon.clone(),
        }
    }
}

/// A visible shortcut hint. `Mod` uses the host platform's primary modifier.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct KeyboardHint {
    pub shortcut: String,
    pub fill_gradient: Option<IndicatorGradient>,
}

impl KeyboardHint {
    pub fn new(shortcut: impl Into<String>) -> Self {
        Self {
            shortcut: shortcut.into(),
            fill_gradient: None,
        }
    }

    pub fn with_fill_gradient(
        mut self,
        colors: impl IntoIterator<Item = impl Into<UiEffectColor>>,
    ) -> Self {
        self.fill_gradient = Some(IndicatorGradient::new(colors));
        self
    }

    pub fn display(&self) -> String {
        let mac_shortcuts = uses_mac_shortcuts();
        self.shortcut
            .split('+')
            .map(|part| {
                let part = part.trim();
                if mac_shortcuts {
                    if part.eq_ignore_ascii_case("mod") {
                        "⌘"
                    } else if part.eq_ignore_ascii_case("shift") {
                        "⇧"
                    } else if part.eq_ignore_ascii_case("alt") {
                        "⌥"
                    } else if part.eq_ignore_ascii_case("ctrl") {
                        "⌃"
                    } else {
                        part
                    }
                } else if part.eq_ignore_ascii_case("mod") {
                    "Ctrl"
                } else {
                    part
                }
            })
            .collect::<Vec<_>>()
            .join(if mac_shortcuts { "" } else { "+" })
    }
}

fn uses_mac_shortcuts() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        return web_sys::window()
            .and_then(|window| {
                let navigator = window.navigator();
                navigator
                    .platform()
                    .ok()
                    .filter(|platform| !platform.is_empty())
                    .or_else(|| navigator.user_agent().ok())
            })
            .is_some_and(|platform| platform_uses_mac_shortcuts(&platform));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        cfg!(target_os = "macos")
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
fn platform_uses_mac_shortcuts(platform: &str) -> bool {
    let platform = platform.to_ascii_lowercase();
    platform.contains("mac") || platform.contains("iphone") || platform.contains("ipad")
}

/// Bind a `MotionClip` to the fill palette on a tag, badge, or keyboard hint.
pub fn indicator_fill_phase_binding() -> MotionBinding<f32> {
    MotionBinding::with_id(
        0x4242_5549_000D,
        |world, entity| {
            world
                .get::<Tag>(entity)
                .and_then(|tag| tag.fill_gradient.as_ref())
                .or_else(|| {
                    world
                        .get::<Badge>(entity)
                        .and_then(|badge| badge.fill_gradient.as_ref())
                })
                .or_else(|| {
                    world
                        .get::<KeyboardHint>(entity)
                        .and_then(|hint| hint.fill_gradient.as_ref())
                })
                .map(|gradient| gradient.phase)
        },
        |world, entity, phase| {
            if !phase.is_finite() {
                return;
            }
            if let Some(mut tag) = world.get_mut::<Tag>(entity) {
                if let Some(gradient) = &mut tag.fill_gradient {
                    gradient.phase = phase;
                }
            } else if let Some(mut badge) = world.get_mut::<Badge>(entity) {
                if let Some(gradient) = &mut badge.fill_gradient {
                    gradient.phase = phase;
                }
            } else if let Some(mut hint) = world.get_mut::<KeyboardHint>(entity)
                && let Some(gradient) = &mut hint.fill_gradient
            {
                gradient.phase = phase;
            }
        },
    )
    .dirty_domains([UiDirtyDomain::Paint])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_uses_host_primary_modifier() {
        let hint = KeyboardHint::new("Mod+Shift+P");
        let expected = if cfg!(target_os = "macos") {
            "⌘⇧P"
        } else {
            "Ctrl+Shift+P"
        };
        assert_eq!(hint.display(), expected);
    }

    #[test]
    fn large_count_uses_configured_limit() {
        assert_eq!(Badge::count(128).label(), "99+");
        assert_eq!(Badge::count(128).max_count(999).label(), "128");
    }

    #[test]
    fn browser_platforms_choose_the_primary_modifier() {
        assert!(platform_uses_mac_shortcuts("MacIntel"));
        assert!(platform_uses_mac_shortcuts("iPad"));
        assert!(!platform_uses_mac_shortcuts("Win32"));
    }
}
