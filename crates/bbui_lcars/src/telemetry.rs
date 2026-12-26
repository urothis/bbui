//! Passive telemetry composed from native progress tracks and layout nodes.
use crate::{LcarsTheme, TextRole};
use bbui_layout::UiLength::{Fill, Px};
use bbui_widgets::{
    AlertSeverity, MeterValue, MeterValueText, ProgressCorners, ProgressFill, ProgressStyle,
    WidgetNode,
    telemetry::{self, ChartSeries, LevelBar, LevelChannel, MeterReading, SampleError},
};

impl LcarsTheme {
    fn track(&self, fraction: f32, color: bbui_style::Rgba, segments: usize) -> WidgetNode {
        WidgetNode::progress(fraction)
            .with_progress_style(ProgressStyle {
                fill: ProgressFill::Solid(color.into()),
                track: Some(self.surface.into()),
                corners: ProgressCorners::Radius(0.),
                segments: Some(segments),
                segment_track: true,
                ..Default::default()
            })
            .with_height(Px(self.geometry.rule_thickness()))
            .with_width(Fill(1.))
    }

    pub fn meter(&self, label: &str, reading: MeterReading, unit: &str) -> WidgetNode {
        let color = match reading.severity() {
            AlertSeverity::Error => self.error,
            AlertSeverity::Warning => self.selected,
            _ => self.highlight,
        };
        let value = reading.formatted(unit);
        let name = format!("{label}: {value}, {}", reading.severity().label());
        WidgetNode::column([
            self.label_in(TextRole::Readout, format!("{label}    {value}"), color),
            self.track(reading.normalized(), color, 16)
                .with_accessible_name(name.clone()),
        ])
        .with_gap(self.geometry.gap())
        .with_accessible_name(name)
    }

    /// Normalized channels with a shared minimum, in host order.
    pub fn level_bars(&self, channels: &[LevelChannel], threshold: f32) -> WidgetNode {
        if channels.is_empty() {
            return self.label(TextRole::Readout, "NO CHANNEL LEVELS");
        }
        let threshold = telemetry::normalized_level(threshold);
        WidgetNode::column(channels.iter().enumerate().map(|(i, channel)| {
            let level = LevelBar::resolve(channel.level, 1., Some(threshold), 12);
            let ink = if level.below_threshold {
                self.error
            } else {
                self.palette.lower
            };
            let percent = level.fraction * 100.;
            let text = telemetry::level_meter_text(level.fraction, 1., level.below_threshold);
            WidgetNode::row([
                self.label_in(TextRole::Readout, &channel.label, ink)
                    .with_width(Px(self.geometry.rail_width())),
                self.track(f32::from(level.active) / 12., ink, 12)
                    .with_meter_value(MeterValue {
                        value: percent,
                        min: 0.,
                        max: 100.,
                    })
                    .with_component(MeterValueText(text))
                    .with_accessible_name(&channel.label),
                self.label_in(TextRole::Readout, format!("{percent:03.0}%"), ink)
                    .with_width(Px(48.)),
            ])
            .with_align_items(bbui_layout::UiAlign::Center)
            .with_gap(12.)
            .with_key(format!("{i}:{}", channel.id))
        }))
        .with_gap(self.geometry.gap() * 2.)
    }

    /// Stacked history. Series order runs from bottom to top. Explicit solid
    /// colors override the LCARS palette, independent of the host's tone type.
    pub fn telemetry_chart<T>(
        &self,
        labels: &[String],
        series: &[ChartSeries<T>],
        points: Option<usize>,
    ) -> Result<WidgetNode, SampleError> {
        telemetry::validate_series(labels.len(), series, false)?;
        let start = telemetry::visible_start(labels.len(), points);
        let peak = telemetry::observed_max(series, start, true);
        if !peak.is_finite() {
            return Err(SampleError::NonFiniteValue);
        }
        let scale = telemetry::nice_max(peak.max(1.)).min(f32::MAX);
        let inks = [
            self.palette.upper,
            self.palette.accent,
            self.highlight,
            self.error,
        ];
        let ink = |i: usize| series[i].color.unwrap_or(inks[i]);
        let legend = WidgetNode::row(series.iter().enumerate().map(|(i, s)| {
            self.label_in(
                TextRole::Readout,
                format!("{}    {:.0}", s.label, s.values[labels.len() - 1]),
                ink(i),
            )
        }))
        .with_gap(26.);
        let bars = WidgetNode::row((start..labels.len()).map(|idx| {
            let mut cells = Vec::with_capacity(series.len() + 1);
            let mut name = labels[idx].clone();
            let total = series.iter().map(|s| s.values[idx]).sum::<f32>();
            if total < scale {
                cells.push(WidgetNode::column([]).with_height(Fill((scale - total) / scale)));
            }
            for (i, s) in series.iter().enumerate().rev() {
                let value = s.values[idx];
                name.push_str(&format!(", {}: {value}", s.label));
                if value > 0. {
                    cells.push(
                        WidgetNode::column([])
                            .with_rect_fill(ink(i), 0.)
                            .with_height(Fill(value / scale)),
                    );
                }
            }
            WidgetNode::column(cells)
                .with_gap(0.)
                .with_width(Fill(1.))
                .with_height(Fill(1.))
                .with_accessible_name(name)
        }))
        .with_gap(self.geometry.gap().min(72. / (labels.len() - start) as f32))
        .with_height(Fill(1.));
        let axis = WidgetNode::row([
            self.label(TextRole::Numeric, &labels[start]),
            WidgetNode::column([]).with_width(Fill(1.)),
            self.label(TextRole::Numeric, format!("MAX   {scale}")),
            WidgetNode::column([]).with_width(Fill(1.)),
            self.label(TextRole::Numeric, &labels[labels.len() - 1]),
        ]);
        Ok(WidgetNode::column([legend, bars, axis])
            .with_height(Fill(1.))
            .with_gap(self.geometry.gap()))
    }
}
