//! Source disclosure metadata layered over BBUI's native Panel state and reveal path.

use super::{EvangelionTheme, EvangelionVisuals};
use bevy_ecs::prelude::Component;

#[derive(Debug, Clone, PartialEq)]
pub enum DisclosureKind {
    Accordion {
        number: String,
        japanese: String,
        last: bool,
    },
    Collapsible {
        japanese: String,
        reveal_label: String,
        conceal_label: String,
    },
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvangelionDisclosure {
    pub theme: EvangelionTheme,
    pub visuals: EvangelionVisuals,
    pub kind: DisclosureKind,
    /// A regular activation closes sibling sections when true.
    pub exclusive: bool,
}

impl EvangelionDisclosure {
    pub fn header_height(&self) -> f32 {
        match self.kind {
            DisclosureKind::Accordion { .. } => 42.0 * self.theme.density,
            DisclosureKind::Collapsible { .. } => 64.0 * self.theme.density,
        }
    }
}
