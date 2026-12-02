//! Small, non-interactive indicators that share BBUI's theme and style cascade.

use bbui_core::UiAccessibleName;
use bbui_style::Rgba;
use bevy_ecs::change_detection::{DetectChanges, Ref};
use bevy_ecs::prelude::{Component, Query, With};

#[derive(Component)]
pub(crate) struct IndicatorAutoName;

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

/// A compact label for a category or state. Inline styles can override its colors.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct Tag {
    pub text: String,
    pub tone: IndicatorTone,
    pub appearance: TagAppearance,
    pub color: Option<Rgba>,
}

impl Tag {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone: IndicatorTone::Neutral,
            appearance: TagAppearance::Filled,
            color: None,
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
    pub max_count: u32,
}

impl Badge {
    pub fn dot() -> Self {
        Self {
            content: BadgeContent::Dot,
            tone: IndicatorTone::Accent,
            color: None,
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
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(summary_tick)]
pub struct KeyboardHint {
    pub shortcut: String,
}

impl KeyboardHint {
    pub fn new(shortcut: impl Into<String>) -> Self {
        Self {
            shortcut: shortcut.into(),
        }
    }

    pub fn display(&self) -> String {
        self.shortcut
            .split('+')
            .map(|part| {
                let part = part.trim();
                if cfg!(target_os = "macos") {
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
            .join(if cfg!(target_os = "macos") { "" } else { "+" })
    }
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
}
