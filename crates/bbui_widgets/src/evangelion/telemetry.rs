//! Host-fed telemetry readouts. Values change only when the host supplies a new snapshot.

use super::{EvangelionTheme, EvangelionTone, EvangelionVisuals, plate};
use crate::{ProgressCorners, ProgressFill, ProgressStyle, WidgetNode};
use bbui_core::UiLiveRegion;
use bbui_layout::{UiEdges, UiLength};
use bbui_render::{ClipRect, Primitive};
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty, UiStyleValue};

fn text(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn segment(color: Rgba, width: f32, height: f32, radius: f32) -> WidgetNode {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Background, UiStyleValue::Color(color));
    style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(radius));
    WidgetNode::boxed([])
        .with_paint(Primitive::RoundedRect {
            rect: ClipRect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            radius,
            color,
        })
        .with_style(style)
        .with_width(UiLength::Px(width))
        .with_height(UiLength::Px(height))
}

/// A host-clock countdown. `remaining_seconds` is a snapshot; BBUI does not run a timer.
pub fn countdown(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    remaining_seconds: u64,
    powered: bool,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let label = label.into();
    let hours = remaining_seconds / 3600;
    let minutes = remaining_seconds / 60 % 60;
    let seconds = remaining_seconds % 60;
    let value = format!("{hours:02}:{minutes:02}:{seconds:02}");
    let accent = if powered {
        visuals.accent.unwrap_or(theme.palette.live)
    } else {
        theme.palette.muted
    };
    plate(
        theme,
        EvangelionTone::Live,
        [
            WidgetNode::label(label.clone())
                .with_style(text(theme.palette.muted, 11.0 * theme.font_scale)),
            WidgetNode::label(if powered {
                value.clone()
            } else {
                "--:--:--".into()
            })
            .with_style(text(accent, 30.0 * theme.font_scale)),
        ],
        visuals,
    )
    .with_accessible_name(format!(
        "{label}: {}",
        if powered { value } else { "powered off".into() }
    ))
    .with_live_region(UiLiveRegion::polite().atomic())
}

/// Meter thresholds follow the native HTML meter meaning: a value outside the
/// optimum interval is caution, and a value outside the low/high interval is danger.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterReading {
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub low: f32,
    pub high: f32,
    pub optimum_low: f32,
    pub optimum_high: f32,
}

impl MeterReading {
    pub fn normalized(self) -> f32 {
        if !self.value.is_finite()
            || !self.min.is_finite()
            || !self.max.is_finite()
            || self.max <= self.min
        {
            return 0.0;
        }
        ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    pub fn tone(self) -> EvangelionTone {
        if !self.value.is_finite() || self.value < self.low || self.value > self.high {
            EvangelionTone::Danger
        } else if self.value < self.optimum_low || self.value > self.optimum_high {
            EvangelionTone::Caution
        } else {
            EvangelionTone::Nominal
        }
    }
}

/// Segmented meter with visible numeric and status labels. BBUI paints all 16
/// active segments in one retained progress fragment.
pub fn meter(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    reading: MeterReading,
    unit: &str,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let label = label.into();
    let tone = reading.tone();
    let color = visuals.accent.unwrap_or(theme.palette.tone(tone));
    let track = theme.palette.surface.with_alpha(0.0);
    let style = ProgressStyle {
        fill: ProgressFill::Solid(color.into()),
        track: Some(track.into()),
        corners: ProgressCorners::Radius(theme.corner_radius.min(2.0)),
        segments: Some(16),
        fill_border: None,
        fill_glow: None,
    };
    let value = if reading.value.is_finite() {
        format!("{:.1} {unit}", reading.value)
    } else {
        "INVALID".into()
    };
    plate(
        theme,
        tone,
        [
            WidgetNode::row([
                WidgetNode::label(label.clone())
                    .with_style(text(theme.palette.muted, 11.0 * theme.font_scale)),
                WidgetNode::label(value.clone()).with_style(text(color, 14.0 * theme.font_scale)),
            ])
            .with_gap(12.0 * theme.density),
            WidgetNode::overlay([
                WidgetNode::progress(1.0)
                    .with_progress_style(ProgressStyle {
                        fill: ProgressFill::Solid(theme.palette.raised.into()),
                        ..style.clone()
                    })
                    .with_key("meter-track")
                    .with_width(UiLength::Px(270.0 * theme.density))
                    .with_height(UiLength::Px(13.0 * theme.density)),
                WidgetNode::progress(reading.normalized())
                    .with_progress_style(style)
                    .with_key("meter-fill")
                    .with_width(UiLength::Px(270.0 * theme.density))
                    .with_height(UiLength::Px(13.0 * theme.density)),
            ])
            .with_width(UiLength::Px(270.0 * theme.density))
            .with_height(UiLength::Px(13.0 * theme.density)),
        ],
        visuals,
    )
    .with_accessible_name(format!("{label}: {value}, {tone:?}"))
    .with_live_region(UiLiveRegion::polite().atomic())
}

/// One channel of a bounded, host-fed level display.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelChannel {
    pub id: String,
    pub label: String,
    pub level: f32,
}

/// Up to eight channels, each with twelve vertically stacked cells.
pub fn level_bars(
    theme: &EvangelionTheme,
    channels: &[LevelChannel],
    threshold: f32,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let channels = channels.iter().take(8).map(|channel| {
        let level = if channel.level.is_finite() {
            channel.level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let active = (level * 12.0).round() as usize;
        let tone = if level >= threshold {
            EvangelionTone::Caution
        } else {
            EvangelionTone::Nominal
        };
        let color = visuals.accent.unwrap_or(theme.palette.tone(tone));
        let cells = (0..12).rev().map(|index| {
            segment(
                if index < active {
                    color
                } else {
                    theme.palette.raised
                },
                24.0 * theme.density,
                7.0 * theme.density,
                theme.corner_radius.min(2.0),
            )
            .with_key(format!("{}-{index}", channel.id))
        });
        WidgetNode::column([
            WidgetNode::label(format!("{:02}", (level * 100.0).round() as u32))
                .with_style(text(color, 11.0 * theme.font_scale)),
            WidgetNode::column(cells).with_gap(2.0 * theme.density),
            WidgetNode::label(channel.label.clone())
                .with_style(text(theme.palette.muted, 10.0 * theme.font_scale)),
        ])
        .with_key(channel.id.clone())
        .with_gap(5.0 * theme.density)
        .with_accessible_name(format!(
            "{}: {} percent",
            channel.label,
            (level * 100.0).round() as u32
        ))
    });
    plate(
        theme,
        EvangelionTone::Nominal,
        [
            WidgetNode::label("CHANNEL LEVELS")
                .with_style(text(theme.palette.live, 11.0 * theme.font_scale)),
            WidgetNode::row(channels).with_gap(12.0 * theme.density),
        ],
        visuals,
    )
    .with_padding(UiEdges::all(10.0 * theme.density))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_classifies_thresholds_and_handles_invalid_ranges() {
        let reading = MeterReading {
            value: 50.0,
            min: 0.0,
            max: 100.0,
            low: 20.0,
            high: 90.0,
            optimum_low: 40.0,
            optimum_high: 80.0,
        };
        assert_eq!(reading.normalized(), 0.5);
        assert_eq!(reading.tone(), EvangelionTone::Nominal);
        assert_eq!(
            MeterReading {
                value: 85.0,
                ..reading
            }
            .tone(),
            EvangelionTone::Caution
        );
        assert_eq!(
            MeterReading {
                value: 95.0,
                ..reading
            }
            .tone(),
            EvangelionTone::Danger
        );
        assert_eq!(
            MeterReading {
                value: f32::NAN,
                ..reading
            }
            .normalized(),
            0.0
        );
        assert_eq!(
            MeterReading {
                value: f32::NAN,
                ..reading
            }
            .tone(),
            EvangelionTone::Danger
        );
        assert_eq!(
            MeterReading {
                max: 0.0,
                ..reading
            }
            .normalized(),
            0.0
        );
    }
}
