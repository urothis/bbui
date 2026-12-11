//! Host-owned synchronization readings shared by retained signal views.

use std::sync::Arc;

use super::{EvangelionTheme, EvangelionTone};
use crate::{WidgetNode, WidgetSpec};
use bbui_style::Rgba;
use bevy_ecs::prelude::Component;

pub const MAX_SYNC_CHANNELS: usize = 6;
pub const MAX_SYNC_HISTORY: usize = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncState {
    Locked,
    Drifting,
    Lost,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncChannel {
    pub id: String,
    pub label: String,
    pub offset_degrees: f32,
    pub history_degrees: Vec<f32>,
    pub tone: EvangelionTone,
    pub color: Option<Rgba>,
    pub gradient: Option<[Rgba; 2]>,
}

impl SyncChannel {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        offset_degrees: f32,
        history_degrees: Vec<f32>,
        tone: EvangelionTone,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            offset_degrees,
            history_degrees,
            tone,
            color: None,
            gradient: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncError {
    EmptyChannels,
    TooManyChannels,
    InvalidChannel,
    DuplicateId,
    InvalidLimits,
    InvalidHistory,
    InvalidAppearance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncModel {
    pub channels: Vec<SyncChannel>,
    pub threshold_degrees: f32,
    pub range_degrees: f32,
    pub reference_hz: f32,
    pub history_seconds: f32,
}

impl SyncModel {
    pub fn new(
        channels: Vec<SyncChannel>,
        threshold_degrees: f32,
        range_degrees: f32,
        reference_hz: f32,
        history_seconds: f32,
    ) -> Result<Self, SyncError> {
        let model = Self {
            channels,
            threshold_degrees,
            range_degrees,
            reference_hz,
            history_seconds,
        };
        model.validate()?;
        Ok(model)
    }

    pub fn validate(&self) -> Result<(), SyncError> {
        if self.channels.is_empty() {
            return Err(SyncError::EmptyChannels);
        }
        if self.channels.len() > MAX_SYNC_CHANNELS {
            return Err(SyncError::TooManyChannels);
        }
        if !self.threshold_degrees.is_finite()
            || !self.range_degrees.is_finite()
            || !self.reference_hz.is_finite()
            || !self.history_seconds.is_finite()
            || self.threshold_degrees <= 0.0
            || self.range_degrees < self.threshold_degrees
            || self.reference_hz <= 0.0
            || self.history_seconds <= 0.0
        {
            return Err(SyncError::InvalidLimits);
        }
        for (index, channel) in self.channels.iter().enumerate() {
            if channel.id.is_empty()
                || channel.label.is_empty()
                || channel.label.chars().count() > 24
                || !channel.offset_degrees.is_finite()
            {
                return Err(SyncError::InvalidChannel);
            }
            if self.channels[..index]
                .iter()
                .any(|previous| previous.id == channel.id)
            {
                return Err(SyncError::DuplicateId);
            }
            if channel.history_degrees.len() > MAX_SYNC_HISTORY
                || channel
                    .history_degrees
                    .iter()
                    .any(|value| !value.is_finite())
            {
                return Err(SyncError::InvalidHistory);
            }
            let colors = channel
                .color
                .into_iter()
                .chain(channel.gradient.into_iter().flatten());
            if colors
                .flat_map(|color| [color.0, color.1, color.2, color.3])
                .any(|value| !value.is_finite())
            {
                return Err(SyncError::InvalidAppearance);
            }
        }
        Ok(())
    }

    /// Classify one host snapshot with a 5% hysteresis band around each edge.
    pub fn state(&self, previous: SyncState) -> SyncState {
        let worst = self
            .channels
            .iter()
            .map(|channel| channel.offset_degrees.abs())
            .fold(0.0_f32, f32::max);
        let margin = self.threshold_degrees * 0.05;
        let lost = self.threshold_degrees;
        let drifting = self.threshold_degrees * 0.5;
        match previous {
            SyncState::Locked if worst < drifting + margin => SyncState::Locked,
            SyncState::Drifting if worst >= lost + margin => SyncState::Lost,
            SyncState::Drifting if worst <= drifting - margin => SyncState::Locked,
            SyncState::Drifting => SyncState::Drifting,
            SyncState::Lost if worst > lost - margin => SyncState::Lost,
            _ if worst >= lost + margin => SyncState::Lost,
            _ if worst >= drifting + margin => SyncState::Drifting,
            _ => SyncState::Locked,
        }
    }

    pub fn worst_channel(&self) -> Option<&SyncChannel> {
        self.channels
            .iter()
            .max_by(|a, b| a.offset_degrees.abs().total_cmp(&b.offset_degrees.abs()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncViewKind {
    PhasePlot,
    OffsetStrips,
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvangelionSyncView {
    pub kind: SyncViewKind,
    pub theme: EvangelionTheme,
    pub model: Arc<SyncModel>,
    pub caption: Option<String>,
    pub unit: Option<String>,
    pub show_labels: bool,
    pub show_scale: bool,
    pub show_limit: bool,
    pub show_values: bool,
    pub show_tags: bool,
    pub show_time_axis: bool,
}

impl EvangelionSyncView {
    pub fn new(
        kind: SyncViewKind,
        theme: EvangelionTheme,
        model: Arc<SyncModel>,
    ) -> Result<Self, SyncError> {
        model.validate()?;
        let phase = kind == SyncViewKind::PhasePlot;
        Ok(Self {
            kind,
            theme,
            model,
            caption: Some(
                if phase {
                    "PHASE CONVERGENCE"
                } else {
                    "OFFSET HISTORY"
                }
                .into(),
            ),
            unit: Some(if phase { "OFFSET Δφ °" } else { "OFFSET °" }.into()),
            show_labels: true,
            show_scale: true,
            show_limit: true,
            show_values: true,
            show_tags: true,
            show_time_axis: true,
        })
    }

    pub fn validate(&self) -> Result<(), SyncError> {
        self.model.validate()?;
        if self
            .caption
            .as_ref()
            .is_some_and(|text| text.chars().count() > 40)
            || self
                .unit
                .as_ref()
                .is_some_and(|text| text.chars().count() > 30)
        {
            return Err(SyncError::InvalidAppearance);
        }
        Ok(())
    }

    pub fn view(self) -> WidgetNode {
        let label = match self.kind {
            SyncViewKind::PhasePlot => "Phase convergence plot",
            SyncViewKind::OffsetStrips => "Offset history strips",
        };
        let name = if let Some(worst) = self.model.worst_channel() {
            format!(
                "{label}: {} channels, worst {} {:+.1} degrees",
                self.model.channels.len(),
                worst.label,
                worst.offset_degrees
            )
        } else {
            label.into()
        };
        WidgetNode::new(WidgetSpec::EvangelionSyncView {
            view: Box::new(self),
        })
        .with_role("img")
        .with_accessible_name(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(clippy::expect_used, reason = "fixed test model must be valid")]
    fn sync_model_bounds_input_and_hysteresis() {
        let channel = SyncChannel::new(
            "link-1",
            "LINK 01",
            14.0,
            vec![0.0, 14.0],
            EvangelionTone::Live,
        );
        let mut model =
            SyncModel::new(vec![channel], 30.0, 90.0, 1.0, 12.0).expect("valid fixed sync model");
        assert_eq!(model.state(SyncState::Locked), SyncState::Locked);
        model.channels[0].offset_degrees = 17.0;
        assert_eq!(model.state(SyncState::Locked), SyncState::Drifting);
        model.channels[0].offset_degrees = 31.0;
        assert_eq!(model.state(SyncState::Drifting), SyncState::Drifting);
        model.channels[0].offset_degrees = 32.0;
        assert_eq!(model.state(SyncState::Drifting), SyncState::Lost);
        model.channels[0].history_degrees = vec![0.0; MAX_SYNC_HISTORY + 1];
        assert_eq!(model.validate(), Err(SyncError::InvalidHistory));
    }
}
