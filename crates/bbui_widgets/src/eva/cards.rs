//! Host-owned data for the three published Eva card archetypes.

use super::{EvaTheme, EvaVisuals};
use crate::WidgetNode;
use bevy_ecs::prelude::Component;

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
