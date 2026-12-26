//! Host-owned synchronization readings shared by retained signal views.

pub mod scenario;

use std::sync::Arc;

use super::{EvaFontRole, EvaPreset, EvaTheme, EvaTone};
use bbui_layout::UiLayoutNode;
use bbui_layout::{UiAlign, UiEdges, UiFlexDirection, UiFlexItem, UiLength};
use bbui_render::{ClipRect, UiPaint};
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bbui_widgets::{UiBorderEffect, UiFillEffect, UiVisualEffects, WidgetDefinition, WidgetNode};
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
    /// Source Scope trace jitter in degrees; zero keeps a clean trace.
    pub noise_degrees: f32,
    pub tone: EvaTone,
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
        tone: EvaTone,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            offset_degrees,
            history_degrees,
            frequency_hz: None,
            amplitude: 1.0,
            noise_degrees: 0.0,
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
    /// Source lost-scenario trace distortion, from zero to one.
    pub scope_loss: f32,
    /// Host clock used for the lost-scenario trace phase.
    pub scope_time_seconds: f64,
    /// Controlled offsets disable the source's per-trace jitter.
    pub scope_controlled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncReadout {
    pub ratio_percent: f32,
    pub worst_degrees: f32,
    pub worst_milliseconds: f32,
    pub drift_degrees_per_second: f32,
    pub fastest_channel_index: usize,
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
            scope_loss: 0.0,
            scope_time_seconds: 0.0,
            scope_controlled: false,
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
            || !self.scope_loss.is_finite()
            || !(0.0..=1.0).contains(&self.scope_loss)
            || !self.scope_time_seconds.is_finite()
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
                || !channel.noise_degrees.is_finite()
                || channel.noise_degrees < 0.0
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
        let worst = self.worst_channel();
        let worst_degrees = worst.map_or(0.0, |channel| channel.offset_degrees);
        let (fastest_channel_index, drift_degrees_per_second) = self
            .channels
            .iter()
            .enumerate()
            .map(|(index, channel)| {
                let samples = channel.history_degrees.len();
                if samples < 2 {
                    return (index, 0.0);
                }
                let interval = self.history_seconds / (samples - 1) as f32;
                let lag = ((1.0 / interval).round() as usize).min(samples - 1);
                let delta = (channel.history_degrees[samples - 1]
                    - channel.history_degrees[samples - 1 - lag]
                    + 180.0)
                    .rem_euclid(360.0)
                    - 180.0;
                let rate = delta / (interval * lag as f32);
                (index, rate)
            })
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap_or((0, 0.0));
        SyncReadout {
            ratio_percent,
            worst_degrees,
            worst_milliseconds: worst_degrees
                / 360.0
                / worst
                    .and_then(|channel| channel.frequency_hz)
                    .unwrap_or(self.reference_hz)
                * 1000.0,
            drift_degrees_per_second,
            fastest_channel_index,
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
pub struct EvaSyncBlock {
    pub theme: EvaTheme,
    pub model: Arc<SyncModel>,
    pub previous_state: SyncState,
    pub title: Option<String>,
    pub title_jp: Option<String>,
    pub source: Option<String>,
    pub meta: SyncMeta,
    pub show_header: bool,
    pub show_status: bool,
    pub show_readouts: bool,
    pub show_plot: bool,
    pub show_scope: bool,
    pub show_strips: bool,
    pub scope_alarm: Option<String>,
    pub scope_alarm_jp: Option<String>,
}

/// Source distinguishes an omitted meta line from its generated default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncMeta {
    Default,
    Hidden,
    Custom(String),
}

impl EvaSyncBlock {
    pub fn new(theme: EvaTheme, model: Arc<SyncModel>) -> Result<Self, SyncError> {
        model.validate()?;
        Ok(Self {
            theme,
            model,
            previous_state: SyncState::Locked,
            title: Some("SYNCHRONIZATION".into()),
            title_jp: Some("同期".into()),
            source: Some("KESTREL-04 · PHASE MONITOR".into()),
            meta: SyncMeta::Default,
            show_header: true,
            show_status: true,
            show_readouts: true,
            show_plot: true,
            show_scope: true,
            show_strips: true,
            scope_alarm: Some("OUT OF PHASE".into()),
            scope_alarm_jp: Some("位相逸脱".into()),
        })
    }

    /// Compose all visible sections from one immutable host snapshot.
    pub fn view(&self) -> Result<WidgetNode, SyncError> {
        self.model.validate()?;
        let mut rows = Vec::new();
        let readout = self.model.readout();
        let state = self.model.state(self.previous_state);
        let (state_label, tone) = match state {
            SyncState::Locked => ("IN PHASE", EvaTone::Nominal),
            SyncState::Drifting => ("PHASE DRIFT", EvaTone::Caution),
            SyncState::Lost => ("OUT OF PHASE", EvaTone::Danger),
        };
        let visuals = super::EvaVisuals::default();
        if self.show_header {
            let original = self.theme.preset == EvaPreset::Original;
            let label_face = self.theme.typography.face(if original {
                EvaFontRole::Action
            } else {
                EvaFontRole::Wide
            });
            let mut title_node = None;
            let mut source_lines = Vec::new();
            if self.title.is_some() || self.title_jp.is_some() {
                let mut title = Vec::new();
                if let Some(text) = &self.title {
                    title.push(
                        sync_label(
                            text.clone(),
                            if original {
                                self.theme.palette.live
                            } else {
                                self.theme.palette.text
                            },
                            if original { 18.0 } else { 13.0 } * self.theme.font_scale,
                            1.0,
                        )
                        .with_font_face(label_face.clone())
                        .with_letter_spacing(
                            if original { 18.0 * 0.06 } else { 13.0 * 0.12 }
                                * self.theme.font_scale,
                        ),
                    );
                }
                if let Some(text) = &self.title_jp {
                    title.push(
                        sync_label(
                            text.clone(),
                            if original {
                                self.theme.palette.live
                            } else {
                                self.theme.palette.muted
                            },
                            if original { 15.0 } else { 12.0 } * self.theme.font_scale,
                            1.0,
                        )
                        .with_font_face(self.theme.typography.face(EvaFontRole::Mincho).clone())
                        .with_letter_spacing(
                            if original { 15.0 * 0.04 } else { 12.0 * 0.04 }
                                * self.theme.font_scale,
                        ),
                    );
                }
                let mut title = WidgetNode::inline(title)
                    .with_gap(8.0 * self.theme.density)
                    .with_align_items(UiAlign::Baseline)
                    .with_height(UiLength::Px(
                        if original { 27.0 } else { 18.0 } * self.theme.density,
                    ));
                if original {
                    title = title
                        .with_padding(UiEdges {
                            left: 10.0 * self.theme.density,
                            top: 3.0 * self.theme.density,
                            right: 10.0 * self.theme.density,
                            bottom: 2.0 * self.theme.density,
                        })
                        .with_visual_effects(UiVisualEffects {
                            border: Some(UiBorderEffect::solid(
                                self.theme.palette.live,
                                2.0 * self.theme.border_width,
                                6.0 * self.theme.density,
                            )),
                            ..Default::default()
                        });
                }
                title_node = Some(title);
            }
            if let Some(source) = &self.source {
                source_lines.push(
                    sync_label(
                        source.clone(),
                        if original {
                            self.theme.palette.live
                        } else {
                            self.theme.palette.muted
                        },
                        if original { 13.0 } else { 10.0 } * self.theme.font_scale,
                        if original { 1.05 } else { 1.2 },
                    )
                    .with_font_face(label_face.clone())
                    .with_letter_spacing(
                        if original { 13.0 * 0.06 } else { 10.0 * 0.1 } * self.theme.font_scale,
                    )
                    .with_height(UiLength::Px(20.0 * self.theme.density)),
                );
            }
            let meta = match &self.meta {
                SyncMeta::Default => Some(format!(
                    "{} CH · REF {:.2} Hz · LIMIT ±{:.0}°",
                    self.model.channels.len(),
                    self.model.reference_hz,
                    self.model.threshold_degrees
                )),
                SyncMeta::Hidden => None,
                SyncMeta::Custom(text) => Some(text.clone()),
            };
            if let Some(meta) = meta {
                source_lines.push(
                    sync_label(
                        meta,
                        self.theme.palette.muted,
                        if original { 11.0 } else { 10.0 } * self.theme.font_scale,
                        1.0,
                    )
                    .with_font_face(self.theme.typography.face(EvaFontRole::Mono).clone())
                    .with_letter_spacing(
                        if original { 11.0 * 0.04 } else { 0.0 } * self.theme.font_scale,
                    )
                    .with_height(UiLength::Px(18.0 * self.theme.density)),
                );
            }
            let mut header_children = Vec::with_capacity(3);
            if let Some(title) = title_node {
                header_children.push(title);
            }
            if !source_lines.is_empty() {
                header_children.push(
                    WidgetNode::column(source_lines)
                        .with_gap(3.0 * self.theme.density)
                        .with_align_items(UiAlign::Start)
                        .with_component(UiFlexItem {
                            grow: 1.0,
                            ..Default::default()
                        }),
                );
            } else if self.show_status {
                header_children.push(WidgetNode::row([]).with_component(UiFlexItem {
                    grow: 1.0,
                    ..Default::default()
                }));
            }
            let header_padding = if original {
                UiEdges::horizontal_vertical(12.0, 10.0)
            } else {
                UiEdges::horizontal_vertical(16.0, 14.0)
            };
            if self.show_status {
                let state_jp = match state {
                    SyncState::Locked => "同期",
                    SyncState::Drifting => "位相偏差",
                    SyncState::Lost => "位相逸脱",
                };
                header_children.push(
                    super::display::status_plate_with(
                        &self.theme,
                        &super::display::StatusPlateOptions {
                            tone,
                            label: Some(state_label.into()),
                            label_jp: Some(state_jp.into()),
                            live: true,
                            ..Default::default()
                        },
                        &visuals,
                    )
                    .with_width(UiLength::Px(180.0))
                    .with_height(UiLength::Px(32.0)),
                );
            }
            rows.push(
                WidgetNode::flex(UiFlexDirection::Row, true, header_children)
                    .with_gap(14.0 * self.theme.density)
                    .with_align_items(UiAlign::Center)
                    .with_padding(header_padding),
            );
        }
        if self.show_readouts {
            let worst_caption = self.model.worst_channel().map(|channel| {
                format!("{:+.1} ms · {}", readout.worst_milliseconds, channel.label)
            });
            let fastest = &self.model.channels[readout.fastest_channel_index].label;
            let readouts = [
                super::display::stat_tile_with(
                    &self.theme,
                    &super::display::StatTileOptions {
                        label: Some("SYNC RATIO".into()),
                        label_jp: Some("同期率".into()),
                        value: Some(format!("{:.1}", readout.ratio_percent).into()),
                        unit: Some("%".into()),
                        caption: Some("MEAN COS Δφ".into()),
                        ..Default::default()
                    },
                    &visuals,
                ),
                super::display::stat_tile_with(
                    &self.theme,
                    &super::display::StatTileOptions {
                        label: Some("WORST OFFSET".into()),
                        label_jp: Some("最大偏差".into()),
                        value: Some(format!("{:+.1}", readout.worst_degrees).into()),
                        unit: Some("°".into()),
                        caption: worst_caption.map(Into::into),
                        tone: if state == SyncState::Locked {
                            EvaTone::Neutral
                        } else {
                            tone
                        },
                        ..Default::default()
                    },
                    &visuals,
                ),
                super::display::stat_tile_with(
                    &self.theme,
                    &super::display::StatTileOptions {
                        label: Some("DRIFT RATE".into()),
                        label_jp: Some("偏差速度".into()),
                        value: Some(format!("{:+.1}", readout.drift_degrees_per_second).into()),
                        unit: Some("°/s".into()),
                        caption: Some(fastest.clone().into()),
                        ..Default::default()
                    },
                    &visuals,
                ),
                super::display::stat_tile_with(
                    &self.theme,
                    &super::display::StatTileOptions {
                        label: Some("OUT OF PHASE".into()),
                        label_jp: Some("逸脱".into()),
                        value: Some(
                            format!("{}/{}", readout.out_of_phase, self.model.channels.len())
                                .into(),
                        ),
                        caption: Some(
                            format!("LIMIT ±{:.0}°", self.model.threshold_degrees).into(),
                        ),
                        tone: if state == SyncState::Lost {
                            EvaTone::Danger
                        } else {
                            EvaTone::Neutral
                        },
                        ..Default::default()
                    },
                    &visuals,
                ),
            ];
            let divider = if self.theme.preset == EvaPreset::Original {
                self.theme.palette.live.with_alpha(0.35)
            } else {
                self.theme.palette.border
            };
            let bottom_color = if self.theme.preset == EvaPreset::Original {
                self.theme.palette.live
            } else {
                divider
            };
            rows.push(
                WidgetNode::breakpoint_grid(
                    720,
                    2,
                    4,
                    readouts.into_iter().enumerate().map(|(index, tile)| {
                        tile.with_width(UiLength::Fill(1.0))
                            // These four source readouts have the same three
                            // fixed line boxes. Give the grid their exact
                            // height so changing a signal does not remeasure
                            // every nested glyph row.
                            .with_height(UiLength::Px(
                                if self.theme.preset == EvaPreset::Original {
                                    89.0
                                } else {
                                    94.0
                                } * self.theme.density,
                            ))
                            .with_key(format!("sync-readout-{index}"))
                    }),
                )
                .with_gap(0.0)
                .with_width(UiLength::Fill(1.0))
                .with_component(UiPaint(crate::gpu_paint::primitive(
                    crate::gpu_paint::EvaGpuPaint::SyncFrame {
                        rect: ClipRect {
                            x: 0.0,
                            y: 0.0,
                            width: 1.0,
                            height: 1.0,
                        },
                        divider,
                        bottom: bottom_color,
                        bottom_width: if self.theme.preset == EvaPreset::Original {
                            2.0
                        } else {
                            1.0
                        },
                    },
                )))
                .with_component(crate::gpu_paint::EvaDirectPaint),
            );
        }
        let mut scopes = Vec::new();
        if self.show_plot {
            scopes.push(
                EvaSyncView::new(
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
            let mut scope = EvaSyncView::new(
                SyncViewKind::Scope,
                self.theme.clone(),
                Arc::clone(&self.model),
            )?;
            scope.alarm = self.scope_alarm.clone();
            scope.alarm_jp = self.scope_alarm_jp.clone();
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
                EvaSyncView::new(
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
        let original = self.theme.preset == EvaPreset::Original;
        let background = if original {
            self.theme.palette.background
        } else {
            self.theme.palette.surface
        };
        let mut root_style = UiInlineStyle::default();
        root_style.set(UiStyleProperty::Background, UiStyleValue::Color(background));
        root_style.set(
            UiStyleProperty::Foreground,
            UiStyleValue::Color(self.theme.palette.text),
        );
        let mut effects = UiVisualEffects::default().with_fill(UiFillEffect::solid(
            background,
            if original {
                0.0
            } else {
                self.theme.corner_radius
            },
        ));
        if original {
            effects.border = Some(UiBorderEffect::solid(
                self.theme.palette.live,
                2.0 * self.theme.border_width,
                0.0,
            ));
        }
        Ok(WidgetNode::column(rows)
            .with_role("group")
            .with_accessible_name("Synchronization dashboard")
            .with_gap(10.0)
            .with_style(root_style)
            .with_visual_effects(effects))
    }
}

fn sync_label(text: String, color: Rgba, size: f32, line_height: f32) -> WidgetNode {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style.set(
        UiStyleProperty::LineHeight,
        UiStyleValue::Scalar(line_height),
    );
    WidgetNode::label(text)
        .with_style(style)
        .with_height(UiLength::Px(size * line_height))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncViewKind {
    PhasePlot,
    OffsetStrips,
    Scope,
    /// Episode 13 five-channel vertical diagnostic with a shared scan line.
    Diagnostic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OffsetStripTag {
    pub label: String,
    pub japanese: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncUnit {
    Default,
    Hidden,
    Custom(String),
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvaSyncView {
    pub kind: SyncViewKind,
    pub theme: EvaTheme,
    pub model: Arc<SyncModel>,
    pub caption: Option<String>,
    pub caption_jp: Option<String>,
    pub unit: SyncUnit,
    pub show_labels: bool,
    pub show_scale: bool,
    pub show_limit: bool,
    pub show_values: bool,
    pub show_tags: bool,
    pub show_time_axis: bool,
    pub show_reference: bool,
    pub show_grid: bool,
    /// Per-state wording for Offset Strips: locked, drifting, lost.
    pub tags: [Option<OffsetStripTag>; 3],
    pub alarm: Option<String>,
    pub alarm_jp: Option<String>,
}

impl EvaSyncView {
    pub fn unit_text(&self) -> Option<String> {
        match &self.unit {
            SyncUnit::Default => Some(match self.kind {
                SyncViewKind::PhasePlot => "OFFSET Δφ °".into(),
                SyncViewKind::Scope => "REF PHASE °".into(),
                SyncViewKind::Diagnostic => "NEURAL LINK / 01–05".into(),
                SyncViewKind::OffsetStrips => format!(
                    "±{:.0}° · LAST {:.0}s",
                    self.model.range_degrees, self.model.history_seconds
                ),
            }),
            SyncUnit::Hidden => None,
            SyncUnit::Custom(text) => Some(text.clone()),
        }
    }

    pub fn new(
        kind: SyncViewKind,
        theme: EvaTheme,
        model: Arc<SyncModel>,
    ) -> Result<Self, SyncError> {
        model.validate()?;
        let scope = matches!(kind, SyncViewKind::Scope | SyncViewKind::Diagnostic);
        Ok(Self {
            kind,
            theme,
            model,
            caption: Some(
                match kind {
                    SyncViewKind::PhasePlot => "PHASE CONVERGENCE",
                    SyncViewKind::OffsetStrips => "OFFSET HISTORY",
                    SyncViewKind::Scope => "REFERENCE SCOPE",
                    SyncViewKind::Diagnostic => "PILOT NEURAL DIAGNOSTIC",
                }
                .into(),
            ),
            caption_jp: Some(
                match kind {
                    SyncViewKind::PhasePlot => "位相収束",
                    SyncViewKind::OffsetStrips => "位相偏差履歴",
                    SyncViewKind::Scope => "基準波形",
                    SyncViewKind::Diagnostic => "神経波形",
                }
                .into(),
            ),
            unit: SyncUnit::Default,
            show_labels: !scope,
            show_scale: true,
            show_limit: true,
            show_values: true,
            show_tags: true,
            show_time_axis: true,
            show_reference: true,
            show_grid: true,
            tags: [None, None, None],
            alarm: Some("OUT OF PHASE".into()),
            alarm_jp: Some("位相逸脱".into()),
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
            || matches!(&self.unit, SyncUnit::Custom(text) if text.chars().count() > 30)
            || self
                .alarm
                .as_ref()
                .is_some_and(|text| text.chars().count() > 32)
            || self
                .alarm_jp
                .as_ref()
                .is_some_and(|text| text.chars().count() > 20)
            || self.tags.iter().flatten().any(|tag| {
                tag.label.is_empty()
                    || tag.label.chars().count() > 24
                    || tag
                        .japanese
                        .as_ref()
                        .is_some_and(|text| text.chars().count() > 12)
            })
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
            SyncViewKind::Diagnostic => "Five-channel neural diagnostic",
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
        WidgetNode::widget(self)
            .with_role("img")
            .with_accessible_name(name)
    }
}

impl WidgetDefinition for EvaSyncView {
    fn owns_paint() -> bool {
        true
    }

    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(360.0), UiLength::Px(240.0))
    }

    fn validate(&self) -> Result<(), String> {
        EvaSyncView::validate(self).map_err(|error| format!("{error:?}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::expect_used)]
    fn sync_model_bounds_input_and_hysteresis() {
        let channel = SyncChannel::new("link-1", "LINK 01", 14.0, vec![0.0, 14.0], EvaTone::Live);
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
        model.channels[0].history_degrees.clear();
        model.scope_loss = f32::NAN;
        assert_eq!(model.validate(), Err(SyncError::InvalidLimits));
        model.scope_loss = 0.0;
        model.scope_time_seconds = f64::INFINITY;
        assert_eq!(model.validate(), Err(SyncError::InvalidLimits));
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn readout_wraps_drift_and_uses_the_worst_channels_frequency() {
        let mut channel = SyncChannel::new(
            "link-1",
            "LINK 01",
            -179.0,
            vec![179.0, -179.0],
            EvaTone::Live,
        );
        channel.frequency_hz = Some(0.5);
        let model = SyncModel::new(vec![channel], 30.0, 180.0, 1.0, 1.0).expect("valid model");
        let reading = model.readout();
        assert!((reading.drift_degrees_per_second - 2.0).abs() < 0.001);
        assert!((reading.worst_milliseconds - (-179.0 / 180.0 * 1000.0)).abs() < 0.001);
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn sync_block_uses_one_snapshot_and_allows_minimal_layout() {
        let mut channel = SyncChannel::new(
            "replica-a",
            "REPLICA A",
            36.0,
            vec![0.0, 12.0, 24.0, 36.0],
            EvaTone::Live,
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
        let theme = EvaTheme::new(
            super::super::EvaPreset::Original,
            bbui_style::ThemeKind::Dark,
        );
        let mut block = EvaSyncBlock::new(theme, model).expect("valid block");
        block.show_plot = false;
        block.show_scope = false;
        block.show_readouts = false;
        assert!(block.view().is_ok());
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn sync_block_preserves_source_header_options_and_signed_fastest_drift() {
        let first = SyncChannel::new("a", "ALPHA", 5.0, vec![0.0, 5.0], EvaTone::Live);
        let second = SyncChannel::new("b", "BETA", -8.0, vec![0.0, -8.0], EvaTone::Caution);
        let model = Arc::new(SyncModel::new(vec![first, second], 30.0, 90.0, 1.0, 1.0).unwrap());
        let reading = model.readout();
        assert_eq!(reading.fastest_channel_index, 1);
        assert_eq!(reading.drift_degrees_per_second, -8.0);
        let theme = EvaTheme::new(
            super::super::EvaPreset::Original,
            bbui_style::ThemeKind::Dark,
        );
        let mut block = EvaSyncBlock::new(theme, model).unwrap();
        assert_eq!(block.title_jp.as_deref(), Some("同期"));
        assert_eq!(block.scope_alarm_jp.as_deref(), Some("位相逸脱"));
        assert_eq!(block.meta, SyncMeta::Default);
        block.meta = SyncMeta::Hidden;
        block.show_readouts = false;
        block.show_plot = false;
        block.show_scope = false;
        block.show_strips = false;
        let view = block.view().unwrap();
        assert_eq!(view.children.len(), 1);
        assert_eq!(view.children[0].children.len(), 3);
        assert_eq!(view.children[0].children[0].children.len(), 2);
    }

    #[test]
    fn sync_block_header_uses_published_original_and_fui_metrics() {
        let model = Arc::new(
            SyncModel::new(
                vec![SyncChannel::new(
                    "a",
                    "ALPHA",
                    0.0,
                    vec![0.0],
                    EvaTone::Live,
                )],
                30.0,
                90.0,
                1.0,
                1.0,
            )
            .unwrap(),
        );
        for (preset, title_size, title_tracking, source_size, source_tracking, meta_tracking) in [
            (EvaPreset::Original, 18.0, 1.08, 13.0, 0.78, 0.44),
            (EvaPreset::Modern, 13.0, 1.56, 10.0, 1.0, 0.0),
        ] {
            let theme = EvaTheme::new(preset, bbui_style::ThemeKind::Dark);
            let mut block = EvaSyncBlock::new(theme.clone(), Arc::clone(&model)).unwrap();
            block.show_status = false;
            block.show_readouts = false;
            block.show_plot = false;
            block.show_scope = false;
            block.show_strips = false;
            let view = block.view().unwrap();
            let header = &view.children[0];
            assert_eq!(header.layout.unwrap().align_items, UiAlign::Center);
            let title = &header.children[0];
            let english = &title.children[0];
            let source_group = &header.children[1];
            assert_eq!(source_group.children.len(), 2);
            let source = &source_group.children[0];
            let meta = &source_group.children[1];
            assert_eq!(
                english
                    .style
                    .as_ref()
                    .and_then(|style| style.0.get(&UiStyleProperty::FontSize)),
                Some(&UiStyleValue::Scalar(title_size)),
            );
            assert!((english.letter_spacing.unwrap() - title_tracking).abs() < 0.001);
            assert_eq!(
                source
                    .style
                    .as_ref()
                    .and_then(|style| style.0.get(&UiStyleProperty::FontSize)),
                Some(&UiStyleValue::Scalar(source_size)),
            );
            assert!((source.letter_spacing.unwrap() - source_tracking).abs() < 0.001);
            assert!((meta.letter_spacing.unwrap() - meta_tracking).abs() < 0.001);
            assert_eq!(
                english.font_face.as_ref(),
                Some(theme.typography.face(if preset == EvaPreset::Original {
                    EvaFontRole::Action
                } else {
                    EvaFontRole::Wide
                })),
            );
            assert_eq!(
                meta.font_face.as_ref(),
                Some(theme.typography.face(EvaFontRole::Mono)),
            );
            assert_eq!(
                title.visual_effects.is_some(),
                preset == EvaPreset::Original
            );
        }
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn signal_parts_have_source_bilingual_defaults_and_bounded_tag_overrides() {
        let model = Arc::new(
            SyncModel::new(
                vec![SyncChannel::new(
                    "a",
                    "ALPHA",
                    0.0,
                    vec![0.0, 0.0],
                    EvaTone::Live,
                )],
                30.0,
                90.0,
                1.0,
                12.0,
            )
            .unwrap(),
        );
        let theme = EvaTheme::new(
            super::super::EvaPreset::Original,
            bbui_style::ThemeKind::Dark,
        );
        let phase =
            EvaSyncView::new(SyncViewKind::PhasePlot, theme.clone(), Arc::clone(&model)).unwrap();
        assert_eq!(phase.caption_jp.as_deref(), Some("位相収束"));
        let scope =
            EvaSyncView::new(SyncViewKind::Scope, theme.clone(), Arc::clone(&model)).unwrap();
        assert_eq!(scope.caption_jp.as_deref(), Some("基準波形"));
        assert_eq!(scope.alarm_jp.as_deref(), Some("位相逸脱"));
        let mut strips = EvaSyncView::new(SyncViewKind::OffsetStrips, theme, model).unwrap();
        assert_eq!(strips.caption_jp.as_deref(), Some("位相偏差履歴"));
        assert_eq!(strips.unit, SyncUnit::Default);
        assert_eq!(strips.unit_text().as_deref(), Some("±90° · LAST 12s"));
        let mut updated = (*strips.model).clone();
        updated.range_degrees = 120.0;
        strips.model = Arc::new(updated);
        assert_eq!(strips.unit_text().as_deref(), Some("±120° · LAST 12s"));
        strips.unit = SyncUnit::Hidden;
        assert_eq!(strips.unit_text(), None);
        strips.unit = SyncUnit::Custom("CUSTOM".into());
        assert_eq!(strips.unit_text().as_deref(), Some("CUSTOM"));
        strips.tags[2] = Some(OffsetStripTag {
            label: "LOST LINK".into(),
            japanese: Some("逸脱".into()),
        });
        assert!(strips.validate().is_ok());
        strips.tags[2].as_mut().unwrap().label = "X".repeat(25);
        assert_eq!(strips.validate(), Err(SyncError::InvalidAppearance));
    }
}
