//! Host-owned data for the three published Eva card archetypes.

use super::{EvaTheme, EvaVisuals};
use bbui_core::{UiFocusable, UiTabIndex};
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_widgets::{Button, WidgetDefinition, WidgetNode};
use bevy_ecs::prelude::Component;
use bevy_ecs::prelude::{Entity, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChamberVote {
    #[default]
    Approved,
    Rejected,
    Deliberating,
}

impl ChamberVote {
    /// The reference showcase cycles this state on activation; callers own the transition.
    pub fn next(self) -> Self {
        match self {
            Self::Approved => Self::Rejected,
            Self::Rejected => Self::Deliberating,
            Self::Deliberating => Self::Approved,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Approved => "APPROVED // 可決",
            Self::Rejected => "REJECTED // 否決",
            Self::Deliberating => "DELIBERATING // 審議中",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShowCardContent {
    Episode {
        kicker: String,
        japanese: String,
        subtitle: String,
    },
    Monolith {
        council: String,
        number: String,
        label: String,
    },
    Chamber {
        code: String,
        name: String,
        vote: ChamberVote,
    },
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvaShowCard {
    pub theme: EvaTheme,
    pub visuals: EvaVisuals,
    pub content: ShowCardContent,
    /// Host-clocked gradient phase. Static by default.
    pub gradient_phase: f32,
}

impl EvaShowCard {
    pub fn episode(
        theme: &EvaTheme,
        kicker: impl Into<String>,
        japanese: impl Into<String>,
        subtitle: impl Into<String>,
        visuals: &EvaVisuals,
    ) -> Self {
        Self {
            theme: theme.clone(),
            visuals: visuals.clone(),
            content: ShowCardContent::Episode {
                kicker: kicker.into(),
                japanese: japanese.into(),
                subtitle: subtitle.into(),
            },
            gradient_phase: 0.0,
        }
    }

    pub fn monolith(
        theme: &EvaTheme,
        council: impl Into<String>,
        number: impl Into<String>,
        label: impl Into<String>,
        visuals: &EvaVisuals,
    ) -> Self {
        Self {
            theme: theme.clone(),
            visuals: visuals.clone(),
            content: ShowCardContent::Monolith {
                council: council.into(),
                number: number.into(),
                label: label.into(),
            },
            gradient_phase: 0.0,
        }
    }

    pub fn chamber(
        theme: &EvaTheme,
        code: impl Into<String>,
        name: impl Into<String>,
        vote: ChamberVote,
        visuals: &EvaVisuals,
    ) -> Self {
        Self {
            theme: theme.clone(),
            visuals: visuals.clone(),
            content: ShowCardContent::Chamber {
                code: code.into(),
                name: name.into(),
                vote,
            },
            gradient_phase: 0.0,
        }
    }

    pub fn interactive(&self) -> bool {
        matches!(self.content, ShowCardContent::Chamber { .. })
    }

    pub fn with_gradient_phase(mut self, phase: f32) -> Self {
        if phase.is_finite() {
            self.gradient_phase = phase.rem_euclid(1.0);
        }
        self
    }

    pub fn accessible_label(&self) -> String {
        match &self.content {
            ShowCardContent::Episode {
                kicker, japanese, ..
            } => {
                format!("{kicker}, {japanese}")
            }
            ShowCardContent::Monolith {
                council,
                number,
                label,
            } => format!("{council}, {number}, {label}"),
            ShowCardContent::Chamber {
                code, name, vote, ..
            } => format!("{code}, {name}, {}", vote.label()),
        }
    }

    pub fn view(self) -> WidgetNode {
        let interactive = self.interactive();
        let name = self.accessible_label();
        WidgetNode::widget(self)
            .with_role(if interactive { "button" } else { "group" })
            .with_accessible_name(name)
    }
}

impl WidgetDefinition for EvaShowCard {
    fn owns_paint() -> bool {
        true
    }

    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(230.0), UiLength::Px(196.0))
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        for face in [
            &self.theme.typography.action,
            &self.theme.typography.display,
            &self.theme.typography.mincho,
            &self.theme.typography.mono,
            &self.theme.typography.serif,
        ] {
            bbui_text::register_ui_font_face_if_used(world, face);
        }
        if self.interactive() {
            world.entity_mut(entity).insert((
                Button::new(self.accessible_label()),
                UiFocusable,
                UiTabIndex(0),
            ));
        } else {
            world.entity_mut(entity).remove::<Button>();
            world.entity_mut(entity).remove::<UiFocusable>();
            world.entity_mut(entity).remove::<UiTabIndex>();
        }
        world.entity_mut(entity).insert(self.clone());
    }
}
