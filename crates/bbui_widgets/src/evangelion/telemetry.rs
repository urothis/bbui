//! Host-fed telemetry readouts. Values change only when the host supplies a new snapshot.

use super::{EvangelionTheme, EvangelionTone, EvangelionVisuals, plate};
use crate::{ProgressCorners, ProgressFill, ProgressStyle, WidgetNode};
use bbui_core::UiLiveRegion;
use bbui_layout::{UiEdges, UiLength};
use bbui_render::{ClipRect, Primitive};
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy_ecs::prelude::Component;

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

/// Power source controls the countdown chassis and digit palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountdownPower {
    Internal,
    External,
    Off,
}

/// A caller-owned countdown snapshot. Centiseconds allow a visible 60 Hz cycle
/// without running a timer inside BBUI. The one-minute-digit display caps
/// readings above 9:59.99 at that visible maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountdownReading {
    pub remaining_centiseconds: u64,
    pub power: CountdownPower,
}

impl CountdownReading {
    /// Advance a host snapshot by elapsed milliseconds at the chosen tempo.
    /// Call this only when the host clock advances; off pauses the reading.
    pub fn advanced(self, elapsed_millis: u64, tempo: f32) -> Self {
        if self.power == CountdownPower::Off || !tempo.is_finite() || tempo <= 0.0 {
            return self;
        }
        let consumed = ((elapsed_millis as f64 * f64::from(tempo)) / 10.0)
            .floor()
            .min(u64::MAX as f64) as u64;
        Self {
            remaining_centiseconds: self.remaining_centiseconds.saturating_sub(consumed),
            ..self
        }
    }
}

pub(crate) fn seven_segment_mask(digit: u8) -> u8 {
    // Bits: top, upper-right, lower-right, bottom, lower-left,
    // upper-left, middle. This is the same mapping as the source SVG.
    match digit {
        0 => 0b0111111,
        1 => 0b0000110,
        2 => 0b1011011,
        3 => 0b1001111,
        4 => 0b1100110,
        5 => 0b1101101,
        6 => 0b1111101,
        7 => 0b0000111,
        8 => 0b1111111,
        9 => 0b1101111,
        10 => 0b1000000,
        _ => 0,
    }
}

/// Five fixed digit masks and colors painted into one retained BBUI fragment.
/// Only a changed host reading invalidates its fragment; idle frames do no
/// digit layout or segment reconstruction.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SevenSegmentReadout {
    pub masks: [u8; 5],
    pub on: Rgba,
    pub off: Rgba,
}

/// Native seven-segment countdown with host-owned centiseconds and power.
pub fn countdown_reading(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    reading: CountdownReading,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let label = label.into();
    let visible_centiseconds = reading.remaining_centiseconds.min(59_999);
    let centis = visible_centiseconds % 100;
    let secs = visible_centiseconds / 100 % 60;
    let mins = visible_centiseconds / 6_000;
    let value = format!("{mins}:{secs:02}.{centis:02}");
    let tone = match reading.power {
        CountdownPower::Internal => EvangelionTone::Danger,
        CountdownPower::External => EvangelionTone::Nominal,
        CountdownPower::Off => EvangelionTone::Neutral,
    };
    let source_color = match reading.power {
        CountdownPower::Internal => theme.palette.danger,
        CountdownPower::External => theme.palette.nominal,
        CountdownPower::Off => theme.palette.muted,
    };
    let on = visuals.accent.unwrap_or(source_color);
    // Keep dormant bars opaque. Transparent UI primitives darken on some
    // renderer backends, which made the light preset resemble solid eights.
    let off = visuals
        .background
        .unwrap_or(theme.palette.surface)
        .mix(on, 0.09);
    let digits = if reading.power == CountdownPower::Off {
        [10; 5]
    } else {
        [
            mins as u8,
            (secs / 10) as u8,
            (secs % 10) as u8,
            (centis / 10) as u8,
            (centis % 10) as u8,
        ]
    };
    let mut row = WidgetNode::row([])
        .with_key("seven-segment-digits")
        .with_width(UiLength::Px(205.0 * theme.density))
        .with_height(UiLength::Px(60.0 * theme.density));
    row.seven_segment = Some(SevenSegmentReadout {
        masks: digits.map(seven_segment_mask),
        on,
        off,
    });
    plate(
        theme,
        tone,
        [
            WidgetNode::row([
                WidgetNode::label(label.clone())
                    .with_style(text(theme.palette.muted, 11.0 * theme.font_scale)),
                WidgetNode::label(
                    if reading.power != CountdownPower::Off
                        && reading.remaining_centiseconds < 1_000
                    {
                        "FINAL SECONDS"
                    } else {
                        match reading.power {
                            CountdownPower::Internal => "INTERNAL",
                            CountdownPower::External => "EXTERNAL",
                            CountdownPower::Off => "POWER OFF",
                        }
                    },
                )
                .with_style(text(on, 10.0 * theme.font_scale)),
            ])
            .with_gap(12.0),
            row,
        ],
        visuals,
    )
    .with_accessible_name(format!(
        "{label}: {}",
        if reading.power == CountdownPower::Off {
            "powered off".to_owned()
        } else {
            value
        }
    ))
}

/// A host-clock countdown. `remaining_seconds` is a snapshot; BBUI does not run a timer.
pub fn countdown(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    remaining_seconds: u64,
    powered: bool,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    countdown_reading(
        theme,
        label,
        CountdownReading {
            remaining_centiseconds: remaining_seconds.saturating_mul(100),
            power: if powered {
                CountdownPower::Internal
            } else {
                CountdownPower::Off
            },
        },
        visuals,
    )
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
mod countdown_tests {
    use super::*;

    #[test]
    fn host_clock_tempo_and_power_are_bounded() {
        let reading = CountdownReading {
            remaining_centiseconds: 150,
            power: CountdownPower::Internal,
        };
        assert_eq!(reading.advanced(500, 1.0).remaining_centiseconds, 100);
        assert_eq!(reading.advanced(500, 2.0).remaining_centiseconds, 50);
        assert_eq!(reading.advanced(5_000, 1.0).remaining_centiseconds, 0);
        assert_eq!(reading.advanced(500, f32::NAN), reading);
        assert_eq!(
            CountdownReading {
                power: CountdownPower::Off,
                ..reading
            }
            .advanced(500, 2.0)
            .remaining_centiseconds,
            150
        );
    }

    #[test]
    fn countdown_distinguishes_power_and_final_seconds() {
        let theme = EvangelionTheme::default();
        let visuals = EvangelionVisuals::default();
        let internal = countdown_reading(
            &theme,
            "LIMIT",
            CountdownReading {
                remaining_centiseconds: 9_500,
                power: CountdownPower::Internal,
            },
            &visuals,
        );
        let external = countdown_reading(
            &theme,
            "LIMIT",
            CountdownReading {
                remaining_centiseconds: 9_500,
                power: CountdownPower::External,
            },
            &visuals,
        );
        let final_seconds = countdown_reading(
            &theme,
            "LIMIT",
            CountdownReading {
                remaining_centiseconds: 900,
                power: CountdownPower::Internal,
            },
            &visuals,
        );
        assert_ne!(internal, external);
        assert_ne!(internal, final_seconds);
    }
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
