//! Passive plots share one native fragment per instrument. Regions are real buttons.
use crate::{LcarsTheme, TextRole};
use bbui_layout::{
    UiAlign,
    UiLength::{Fill, Px},
};
use bbui_widgets::{
    NumericGrid, WidgetNode,
    telemetry::{self, LinePlot, SampleError},
};
use std::f32::consts::TAU;

/// North is zero degrees, clockwise. Range is a fraction of the outer ring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    pub bearing: f32,
    pub range: f32,
    pub selected: bool,
}

/// Host-driven sequence position. A complete sweep takes four seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DiagnosticClock(f32);
impl DiagnosticClock {
    pub fn advance(&mut self, seconds: f32, reduced_motion: bool) -> bool {
        if reduced_motion || seconds <= 0. {
            return false;
        }
        let Some(next) = telemetry::advance_cycles(self.0, seconds * 0.25) else {
            return false;
        };
        let changed = self.0 != next;
        self.0 = next;
        changed
    }
    pub fn phase(self) -> f32 {
        self.0
    }
    pub fn frame(self, count: usize) -> usize {
        ((self.0 * count as f32) as usize).min(count.saturating_sub(1))
    }
}

fn plot_view(name: String, plot: LinePlot) -> WidgetNode {
    WidgetNode::column([])
        .with_component(plot)
        .with_accessible_name(name)
        .with_width(Fill(1.))
        .with_height(Fill(1.))
}
fn peak(samples: &[f32], signed: bool) -> Result<f32, SampleError> {
    if samples.len() < 2 {
        return Err(SampleError::Empty);
    }
    if samples.len() > telemetry::MAX_CHART_POINTS {
        return Err(SampleError::TooManyPoints);
    }
    telemetry::validate_values(samples.len(), samples, signed)?;
    Ok(samples.iter().map(|x| x.abs()).fold(0., f32::max))
}
fn polar(angle: f32, radius: f32) -> [f32; 2] {
    [0.5 + radius * angle.sin(), 0.5 - radius * angle.cos()]
}
impl LcarsTheme {
    /// Signed samples, scaled symmetrically about zero.
    pub fn waveform(&self, name: &str, samples: &[f32]) -> Result<WidgetNode, SampleError> {
        let max = peak(samples, true)?;
        let mut plot = LinePlot::default();
        for i in 1..16 {
            let x = i as f32 / 16.;
            plot.line([x, 0.], [x, 1.], 1., self.surface);
        }
        for i in 1..4 {
            let y = i as f32 / 4.;
            plot.line(
                [0., y],
                [1., y],
                1.,
                if i == 2 {
                    self.palette.upper
                } else {
                    self.surface
                },
            );
        }
        let point = |i: usize| {
            [
                i as f32 / (samples.len() - 1) as f32,
                0.5 - 0.47 * (samples[i] / max.max(f32::MIN_POSITIVE)),
            ]
        };
        for i in 1..samples.len() {
            plot.line(point(i - 1), point(i), 2., self.highlight);
        }
        Ok(plot_view(format!("{name}, peak {max:.2}"), plot))
    }

    /// Nonnegative, precomputed frequency magnitudes in ascending frequency order.
    pub fn spectrum(&self, name: &str, bins: &[f32]) -> Result<WidgetNode, SampleError> {
        let max = peak(bins, false)?;
        let mut plot = LinePlot::default();
        for (i, bin) in bins.iter().enumerate() {
            let x = (i as f32 + 0.5) / bins.len() as f32;
            let y = 0.98 - 0.94 * (bin / max.max(f32::MIN_POSITIVE));
            if *bin > 0. {
                plot.line([x, 0.98], [x, y], 3., self.palette.lower);
            }
            plot.line([x, y], [x, (y - 0.025).max(0.)], 3., self.palette.accent);
        }
        Ok(plot_view(format!("{name}, peak {max:.2}"), plot))
    }

    pub fn scanner(
        &self,
        name: &str,
        contacts: &[Contact],
        clock: DiagnosticClock,
        diameter: f32,
    ) -> WidgetNode {
        let mut plot = LinePlot::default();
        for ring in 1..=4 {
            let r = 0.114 * ring as f32;
            for i in 0..80 {
                let at = |k: usize| polar(TAU * k as f32 / 80., r);
                plot.line(
                    at(i),
                    at(i + 1),
                    if ring == 4 { 2. } else { 1. },
                    self.palette.upper,
                );
            }
        }
        for i in 0..72 {
            let angle = TAU * i as f32 / 72.;
            let start = if i % 18 == 0 {
                0.
            } else if i % 6 == 0 {
                0.43
            } else {
                0.46
            };
            plot.line(polar(angle, start), polar(angle, 0.48), 1., self.readout);
        }
        let sweep = TAU * clock.phase();
        for i in 0..12 {
            plot.line(
                [0.5; 2],
                polar(sweep - i as f32 * 0.018, 0.455),
                2.,
                self.highlight.mix(self.palette.background, i as f32 / 13.),
            );
        }
        let mut summary = name.to_owned();
        for c in contacts
            .iter()
            .filter(|c| c.bearing.is_finite() && (0.0..=1.).contains(&c.range))
        {
            let [x, y] = polar(c.bearing.to_radians(), 0.45 * c.range);
            let color = if c.selected {
                self.selected
            } else {
                self.highlight
            };
            plot.line([x - 0.01, y], [x + 0.01, y], 4., color);
            if c.selected {
                for sign in [-1., 1.] {
                    let sx = x + sign * 0.042;
                    plot.line([sx, y - 0.04], [sx, y + 0.04], 2., color);
                    for dy in [-0.04, 0.04] {
                        plot.line([sx, y + dy], [sx - sign * 0.02, y + dy], 2., color);
                    }
                }
            }
            summary.push_str(&format!(
                ", {}{:.0} degrees at {:.0}%",
                if c.selected { "target " } else { "" },
                c.bearing,
                c.range * 100.
            ));
        }
        plot_view(summary, plot)
            .with_width(Px(diameter))
            .with_height(Px(diameter))
    }

    /// Supply keyed, actionable region nodes. The central bus is decorative.
    pub fn schematic(&self, source: WidgetNode, branches: Vec<WidgetNode>) -> WidgetNode {
        if branches.is_empty() {
            return source;
        }
        let n = branches.len();
        let h = self.geometry.key_height();
        let gap = self.geometry.gap();
        let height = (h + gap) * n as f32 - gap;
        let center = |i: usize| (i as f32 * (h + gap) + h / 2.) / height;
        let mut plot = LinePlot::default();
        let color = self.palette.accent;
        plot.line([0., 0.5], [0.5, 0.5], 2., color);
        if n > 1 {
            plot.line([0.5, center(0)], [0.5, center(n - 1)], 2., color);
        }
        for i in 0..n {
            plot.line([0.5, center(i)], [1., center(i)], 2., color);
        }
        WidgetNode::row([
            source.with_width(Fill(1.)).with_height(Px(h)),
            WidgetNode::column([])
                .with_component(plot)
                .with_width(Px(h * 1.5))
                .with_height(Px(height)),
            WidgetNode::column(branches.into_iter().map(|b| b.with_height(Px(h))))
                .with_gap(gap)
                .with_width(Fill(1.))
                .with_height(Px(height)),
        ])
        .with_gap(0.)
        .with_align_items(UiAlign::Center)
        .with_height(Px(height))
    }

    /// Step through complete matrix snapshots without interpolating identifiers.
    pub fn diagnostic_matrix<const R: usize, const F: usize>(
        &self,
        clock: DiagnosticClock,
        frames: &[NumericGrid<'_, R, F>],
    ) -> WidgetNode {
        frames.get(clock.frame(frames.len())).map_or_else(
            || self.label(TextRole::Readout, "NO DATA"),
            |frame| self.numeric_grid(frame),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_clock_wraps_and_respects_reduced_motion() {
        let mut clock = DiagnosticClock::default();
        assert!(clock.advance(3., false));
        assert_eq!(clock.frame(8), 6);
        for (dt, reduced) in [
            (1., true),
            (-1., false),
            (f32::NAN, false),
            (f32::INFINITY, false),
        ] {
            assert!(!clock.advance(dt, reduced));
        }
        assert!(clock.advance(1., false));
        assert_eq!(clock.phase(), 0.);
        assert_eq!(clock.frame(0), 0);
    }
    #[test]
    fn validate_instrument_samples() {
        let theme = LcarsTheme::default();
        assert!(theme.waveform("W", &[-1., 1.]).is_ok());
        assert!(theme.waveform("W", &[0., 0.]).is_ok());
        assert_eq!(
            theme.spectrum("S", &[-1., 1.]).unwrap_err(),
            SampleError::NegativeSeriesValue
        );
        assert_eq!(
            theme.waveform("W", &[0., f32::NAN]).unwrap_err(),
            SampleError::NonFiniteValue
        );
        assert_eq!(
            theme.waveform("W", &[0.; 257]).unwrap_err(),
            SampleError::TooManyPoints
        );
        assert_eq!(theme.spectrum("S", &[]).unwrap_err(), SampleError::Empty);
    }
}
