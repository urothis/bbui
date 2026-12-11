//! Host-owned synchronization readings shared by retained signal views.

use std::sync::Arc;

use super::{EvangelionTheme, EvangelionTone};
use crate::{WidgetNode, WidgetSpec};
use bbui_layout::UiLength;
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty, UiStyleValue};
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
    pub frequency_hz: Option<f32>,
    pub amplitude: f32,
    pub tone: EvangelionTone,
    pub color: Option<Rgba>,
    pub gradient: Option<[Rgba; 2]>,
    /// Host-classified stepped status, when available.
    pub status: Option<SyncState>,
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
            frequency_hz: None,
            amplitude: 1.0,
            tone,
            color: None,
            gradient: None,
            status: None,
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncReadout {
    pub ratio_percent: f32,
    pub worst_degrees: f32,
    pub worst_milliseconds: f32,
    pub drift_degrees_per_second: f32,
    pub out_of_phase: usize,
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
            || self.range_degrees > 360.0
            || !(0.001..=1000.0).contains(&self.reference_hz)
            || !(0.05..=3600.0).contains(&self.history_seconds)
        {
            return Err(SyncError::InvalidLimits);
        }
        for (index, channel) in self.channels.iter().enumerate() {
            if channel.id.is_empty()
                || channel.id.chars().count() > 64
                || channel.label.is_empty()
                || channel.label.chars().count() > 24
                || !channel.offset_degrees.is_finite()
                || channel.offset_degrees.abs() > 180.0
                || channel
                    .frequency_hz
                    .is_some_and(|value| !value.is_finite() || !(0.001..=1000.0).contains(&value))
                || !channel.amplitude.is_finite()
                || !(0.0..=1.0).contains(&channel.amplitude)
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
                    .any(|value| !value.is_finite() || value.abs() > 180.0)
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
        if self.channels.iter().all(|channel| channel.status.is_some()) {
            if self
                .channels
                .iter()
                .any(|channel| channel.status == Some(SyncState::Lost))
            {
                return SyncState::Lost;
            }
            if self
                .channels
                .iter()
                .any(|channel| channel.status == Some(SyncState::Drifting))
            {
                return SyncState::Drifting;
            }
            return SyncState::Locked;
        }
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

    pub fn readout(&self) -> SyncReadout {
        let ratio_percent = self
            .channels
            .iter()
            .map(|channel| channel.offset_degrees.to_radians().cos().max(0.0))
            .sum::<f32>()
            / self.channels.len() as f32
            * 100.0;
        let worst_degrees = self
            .worst_channel()
            .map_or(0.0, |channel| channel.offset_degrees);
        let drift_degrees_per_second = self.channels.iter().fold(0.0_f32, |worst, channel| {
            let samples = channel.history_degrees.len();
            if samples < 2 {
                return worst;
            }
            let interval = self.history_seconds / (samples - 1) as f32;
            let lag = ((1.0 / interval).round() as usize).min(samples - 1);
            let rate = (channel.history_degrees[samples - 1]
                - channel.history_degrees[samples - 1 - lag])
                / (interval * lag as f32);
            worst.max(rate.abs())
        });
        SyncReadout {
            ratio_percent,
            worst_degrees,
            worst_milliseconds: worst_degrees / 360.0 / self.reference_hz * 1000.0,
            drift_degrees_per_second,
            out_of_phase: self
                .channels
                .iter()
                .filter(|channel| {
                    channel.status.map_or_else(
                        || channel.offset_degrees.abs() > self.threshold_degrees,
                        |status| status == SyncState::Lost,
                    )
                })
                .count(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct EvangelionSyncBlock {
    pub theme: EvangelionTheme,
    pub model: Arc<SyncModel>,
    pub previous_state: SyncState,
    pub title: Option<String>,
    pub source: Option<String>,
    pub show_header: bool,
    pub show_status: bool,
    pub show_readouts: bool,
    pub show_plot: bool,
    pub show_scope: bool,
    pub show_strips: bool,
    pub scope_alarm: Option<String>,
}

impl EvangelionSyncBlock {
    pub fn new(theme: EvangelionTheme, model: Arc<SyncModel>) -> Result<Self, SyncError> {
        model.validate()?;
        Ok(Self {
            theme,
            model,
            previous_state: SyncState::Locked,
            title: Some("SYNCHRONIZATION".into()),
            source: Some("PHASE MONITOR".into()),
            show_header: true,
            show_status: true,
            show_readouts: true,
            show_plot: true,
            show_scope: true,
            show_strips: true,
            scope_alarm: Some("OUT OF PHASE".into()),
        })
    }

    /// Compose all visible sections from one immutable host snapshot.
    pub fn view(&self) -> Result<WidgetNode, SyncError> {
        self.model.validate()?;
        let mut rows = Vec::new();
        let readout = self.model.readout();
        let state = self.model.state(self.previous_state);
        let (state_label, tone) = match state {
            SyncState::Locked => ("IN PHASE", EvangelionTone::Nominal),
            SyncState::Drifting => ("PHASE DRIFT", EvangelionTone::Caution),
            SyncState::Lost => ("OUT OF PHASE", EvangelionTone::Danger),
        };
        let visuals = super::EvangelionVisuals::default();
        if self.show_header {
            let mut heading = Vec::new();
            if let Some(title) = &self.title {
                heading.push(
                    sync_label(title.clone(), self.theme.palette.text, 21.0)
                        .with_height(UiLength::Px(28.0)),
                );
            }
            if let Some(source) = &self.source {
                heading.push(
                    sync_label(source.clone(), self.theme.palette.muted, 12.0)
                        .with_height(UiLength::Px(20.0)),
                );
            }
            heading.push(
                sync_label(
                    format!(
                        "{} CH · REF {:.2} Hz · LIMIT ±{:.0}°",
                        self.model.channels.len(),
                        self.model.reference_hz,
                        self.model.threshold_degrees
                    ),
                    self.theme.palette.muted,
                    11.0,
                )
                .with_height(UiLength::Px(18.0)),
            );
            if self.show_status {
                heading.push(
                    super::status_plate(&self.theme, "STATE", state_label, tone, &visuals)
                        .with_width(UiLength::Px(180.0))
                        .with_height(UiLength::Px(74.0)),
                );
            }
            rows.push(WidgetNode::column(heading).with_gap(4.0));
        }
        if self.show_readouts {
            let worst_caption = self
                .model
                .worst_channel()
                .map(|channel| channel.label.as_str());
            rows.push(
                WidgetNode::row([
                    super::display::stat_tile(
                        &self.theme,
                        "SYNC RATIO",
                        format!("{:.1}", readout.ratio_percent),
                        Some("%"),
                        Some("MEAN COS Δφ"),
                        EvangelionTone::Live,
                        &visuals,
                    ),
                    super::display::stat_tile(
                        &self.theme,
                        "WORST OFFSET",
                        format!("{:+.1}", readout.worst_degrees),
                        Some("°"),
                        worst_caption,
                        tone,
                        &visuals,
                    ),
                    super::display::stat_tile(
                        &self.theme,
                        "DRIFT RATE",
                        format!("{:.1}", readout.drift_degrees_per_second),
                        Some("°/s"),
                        None,
                        EvangelionTone::Caution,
                        &visuals,
                    ),
                    super::display::stat_tile(
                        &self.theme,
                        "OUT OF PHASE",
                        format!("{}/{}", readout.out_of_phase, self.model.channels.len()),
                        None,
                        Some("LIMIT STATUS"),
                        tone,
                        &visuals,
                    ),
                ])
                .with_gap(8.0)
                .with_height(UiLength::Px(98.0)),
            );
        }
        let mut scopes = Vec::new();
        if self.show_plot {
            scopes.push(
                EvangelionSyncView::new(
                    SyncViewKind::PhasePlot,
                    self.theme.clone(),
                    Arc::clone(&self.model),
                )?
                .view()
                .with_key("sync-plot")
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Px(244.0)),
            );
        }
        if self.show_scope {
            let mut scope = EvangelionSyncView::new(
                SyncViewKind::Scope,
                self.theme.clone(),
                Arc::clone(&self.model),
            )?;
            scope.alarm = self.scope_alarm.clone();
            scopes.push(
                scope
                    .view()
                    .with_key("sync-scope")
                    .with_width(UiLength::Fill(1.0))
                    .with_height(UiLength::Px(244.0)),
            );
        }
        if !scopes.is_empty() {
            rows.push(
                WidgetNode::row(scopes)
                    .with_gap(8.0)
                    .with_height(UiLength::Px(244.0)),
            );
        }
        if self.show_strips {
            rows.push(
                EvangelionSyncView::new(
                    SyncViewKind::OffsetStrips,
                    self.theme.clone(),
                    Arc::clone(&self.model),
                )?
                .view()
                .with_key("sync-strips")
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Px(290.0)),
            );
        }
        Ok(WidgetNode::column(rows)
            .with_role("group")
            .with_accessible_name("Synchronization dashboard")
            .with_gap(10.0))
    }
}

fn sync_label(text: String, color: Rgba, size: f32) -> WidgetNode {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    WidgetNode::label(text).with_style(style)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncViewKind {
    PhasePlot,
    OffsetStrips,
    Scope,
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvangelionSyncView {
    pub kind: SyncViewKind,
    pub theme: EvangelionTheme,
    pub model: Arc<SyncModel>,
    pub caption: Option<String>,
    pub caption_jp: Option<String>,
    pub unit: Option<String>,
    pub show_labels: bool,
    pub show_scale: bool,
    pub show_limit: bool,
    pub show_values: bool,
    pub show_tags: bool,
    pub show_time_axis: bool,
    pub show_reference: bool,
    pub show_grid: bool,
    pub alarm: Option<String>,
    pub alarm_jp: Option<String>,
}

impl EvangelionSyncView {
    pub fn new(
        kind: SyncViewKind,
        theme: EvangelionTheme,
        model: Arc<SyncModel>,
    ) -> Result<Self, SyncError> {
        model.validate()?;
        let phase = kind == SyncViewKind::PhasePlot;
        let scope = kind == SyncViewKind::Scope;
        Ok(Self {
            kind,
            theme,
            model,
            caption: Some(
                match kind {
                    SyncViewKind::PhasePlot => "PHASE CONVERGENCE",
                    SyncViewKind::OffsetStrips => "OFFSET HISTORY",
                    SyncViewKind::Scope => "REFERENCE SCOPE",
                }
                .into(),
            ),
            caption_jp: None,
            unit: Some(
                if phase {
                    "OFFSET Δφ °"
                } else if scope {
                    "REF PHASE °"
                } else {
                    "OFFSET °"
                }
                .into(),
            ),
            show_labels: !scope,
            show_scale: true,
            show_limit: true,
            show_values: true,
            show_tags: true,
            show_time_axis: true,
            show_reference: true,
            show_grid: true,
            alarm: Some("OUT OF PHASE".into()),
            alarm_jp: None,
        })
    }

    pub fn validate(&self) -> Result<(), SyncError> {
        self.model.validate()?;
        if self
            .caption
            .as_ref()
            .is_some_and(|text| text.chars().count() > 40)
            || self
                .caption_jp
                .as_ref()
                .is_some_and(|text| text.chars().count() > 20)
            || self
                .unit
                .as_ref()
                .is_some_and(|text| text.chars().count() > 30)
            || self
                .alarm
                .as_ref()
                .is_some_and(|text| text.chars().count() > 32)
            || self
                .alarm_jp
                .as_ref()
                .is_some_and(|text| text.chars().count() > 20)
        {
            return Err(SyncError::InvalidAppearance);
        }
        Ok(())
    }

    pub fn view(self) -> WidgetNode {
        let label = match self.kind {
            SyncViewKind::PhasePlot => "Phase convergence plot",
            SyncViewKind::OffsetStrips => "Offset history strips",
            SyncViewKind::Scope => "Reference scope",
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
    #[allow(clippy::expect_used)]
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

    #[test]
    #[allow(clippy::expect_used)]
    fn sync_block_uses_one_snapshot_and_allows_minimal_layout() {
        let mut channel = SyncChannel::new(
            "replica-a",
            "REPLICA A",
            36.0,
            vec![0.0, 12.0, 24.0, 36.0],
            EvangelionTone::Live,
        );
        channel.frequency_hz = Some(0.25);
        let model =
            Arc::new(SyncModel::new(vec![channel], 30.0, 90.0, 0.25, 3.0).expect("valid model"));
        let reading = model.readout();
        assert_eq!(reading.out_of_phase, 1);
        assert!((reading.worst_milliseconds - 400.0).abs() < 0.001);
        assert!((reading.drift_degrees_per_second - 12.0).abs() < 0.001);
        assert!((reading.ratio_percent - 80.9017).abs() < 0.01);
        let mut overridden = (*model).clone();
        overridden.channels[0].offset_degrees = 0.0;
        overridden.channels[0].status = Some(SyncState::Lost);
        assert_eq!(overridden.state(SyncState::Locked), SyncState::Lost);
        assert_eq!(overridden.readout().out_of_phase, 1);
        overridden.reference_hz = 0.0;
        assert_eq!(overridden.validate(), Err(SyncError::InvalidLimits));
        let theme = EvangelionTheme::new(
            super::super::EvangelionPreset::Original,
            bbui_style::ThemeKind::Dark,
        );
        let mut block = EvangelionSyncBlock::new(theme, model).expect("valid block");
        block.show_plot = false;
        block.show_scope = false;
        block.show_readouts = false;
        assert!(block.view().is_ok());
    }
}
