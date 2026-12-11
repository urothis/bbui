use super::*;
use crate::evangelion::charts::{ChartCurve, ChartKind, EvangelionChart};

fn line(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    from: [f32; 2],
    to: [f32; 2],
    color: Rgba,
    width: f32,
) {
    output.push(item(
        clip,
        z,
        Primitive::Line {
            from,
            to,
            width,
            color,
        },
    ));
}

fn label(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    origin: [f32; 2],
    text: impl Into<String>,
    color: Rgba,
) {
    output.push(item(
        clip,
        z,
        Primitive::Text {
            origin,
            text: text.into(),
            color,
        },
    ));
}

fn stroke(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    points: [[f32; 2]; 4],
    color: Rgba,
    gradient: Option<[Rgba; 2]>,
) {
    output.push(item(
        clip,
        z,
        if let Some([start_color, end_color]) = gradient {
            Primitive::BezierGradient {
                points,
                width: 2.0,
                start_color,
                end_color,
            }
        } else {
            Primitive::Bezier {
                points,
                width: 2.0,
                color,
            }
        },
    ));
}

fn cubic_linear(a: [f32; 2], b: [f32; 2]) -> [[f32; 2]; 4] {
    let dx = (b[0] - a[0]) / 3.0;
    let dy = (b[1] - a[1]) / 3.0;
    [a, [a[0] + dx, a[1] + dy], [b[0] - dx, b[1] - dy], b]
}

fn tangent(values: &[f32], index: usize) -> f32 {
    if index == 0 {
        return values[1] - values[0];
    }
    if index + 1 == values.len() {
        return values[index] - values[index - 1];
    }
    let left = values[index] - values[index - 1];
    let right = values[index + 1] - values[index];
    if left * right <= 0.0 {
        0.0
    } else {
        2.0 * left * right / (left + right)
    }
}

pub(super) fn paint_evangelion_chart(paint: &mut PaintEntityContext<'_>) {
    let Some(chart) = paint.world.get::<EvangelionChart>(paint.entity) else {
        return;
    };
    if chart.validate().is_err() {
        return;
    }
    let palette = chart.theme.palette;
    let rect = ClipRect::from(paint.rect);
    if !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width < 120.0
        || rect.height < 90.0
    {
        return;
    }
    let clip = paint.clip;
    let z = paint.z;
    let output = &mut *paint.output;
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect,
            radius: chart.theme.corner_radius,
            color: palette.surface,
        },
    ));
    output.push(item(
        clip,
        z + 1,
        Primitive::RoundedBorder {
            rect,
            radius: chart.theme.corner_radius,
            width: chart.theme.border_width,
            color: palette.border,
        },
    ));
    let plot = ClipRect {
        x: rect.x + if chart.axes { 42.0 } else { 14.0 },
        y: rect.y + 16.0,
        width: (rect.width - if chart.axes { 56.0 } else { 28.0 }).max(1.0),
        height: (rect.height - if chart.legend { 68.0 } else { 46.0 }).max(1.0),
    };
    let start = chart.visible_start();
    let count = chart.labels.len() - start;
    let max = chart.y_max(start);
    let y = |value: f32| plot.y + plot.height * (1.0 - (value / max).clamp(0.0, 1.0));
    for index in 0..=4 {
        let yy = plot.y + plot.height * index as f32 / 4.0;
        line(
            output,
            clip,
            z + 2,
            [plot.x, yy],
            [plot.x + plot.width, yy],
            palette.grid,
            1.0,
        );
        if chart.axes {
            label(
                output,
                clip,
                z + 3,
                [rect.x + 5.0, yy - 7.0],
                format!("{:.0}", max * (4 - index) as f32 / 4.0),
                palette.muted,
            );
        }
    }
    if let Some(limit) = chart.limit.filter(|value| value.is_finite()) {
        let yy = y(limit);
        for section in 0..((plot.width / 12.0) as usize) {
            let x = plot.x + section as f32 * 12.0;
            line(
                output,
                clip,
                z + 4,
                [x, yy],
                [(x + 6.0).min(plot.x + plot.width), yy],
                palette.danger,
                1.0,
            );
        }
        if chart
            .series
            .iter()
            .any(|series| series.values[start..].iter().any(|value| *value >= limit))
        {
            label(
                output,
                clip,
                z + 5,
                [plot.x + plot.width - 95.0, plot.y + 3.0],
                "NEAR LIMIT",
                palette.danger,
            );
        }
    }
    match chart.kind {
        ChartKind::Line => {
            for series in &chart.series {
                let color = series.color.unwrap_or(palette.tone(series.tone));
                let values = &series.values[start..];
                for index in 0..count - 1 {
                    let gradient = series.gradient.map(|[first, last]| {
                        [
                            first.mix(last, index as f32 / (count - 1) as f32),
                            first.mix(last, (index + 1) as f32 / (count - 1) as f32),
                        ]
                    });
                    let x0 = plot.x + plot.width * index as f32 / (count - 1) as f32;
                    let x1 = plot.x + plot.width * (index + 1) as f32 / (count - 1) as f32;
                    let a = [x0, y(values[index])];
                    let b = [x1, y(values[index + 1])];
                    match chart.curve {
                        ChartCurve::Linear => {
                            stroke(output, clip, z + 7, cubic_linear(a, b), color, gradient)
                        }
                        ChartCurve::Step => {
                            let mid = [x1, a[1]];
                            stroke(output, clip, z + 7, cubic_linear(a, mid), color, gradient);
                            stroke(
                                output,
                                clip,
                                z + 7,
                                cubic_linear(mid, b),
                                color,
                                gradient.map(|[_, end]| [end, end]),
                            );
                        }
                        ChartCurve::Natural => {
                            let dx = (x1 - x0) / 3.0;
                            let scale = -plot.height / max;
                            let left = tangent(values, index) * scale;
                            let right = tangent(values, index + 1) * scale;
                            stroke(
                                output,
                                clip,
                                z + 7,
                                [
                                    a,
                                    [x0 + dx, a[1] + left * dx / (x1 - x0)],
                                    [x1 - dx, b[1] - right * dx / (x1 - x0)],
                                    b,
                                ],
                                color,
                                gradient,
                            );
                        }
                    }
                }
            }
        }
        ChartKind::Bar => {
            let cell = plot.width / count as f32;
            let group_width = (cell * 0.72).max(2.0);
            for index in 0..count {
                let mut bottom = 0.0;
                let total = chart
                    .series
                    .iter()
                    .map(|series| series.values[start + index])
                    .sum::<f32>();
                for (series_index, series) in chart.series.iter().enumerate() {
                    let value = series.values[start + index];
                    let from = if chart.stacked { bottom } else { 0.0 };
                    let to = from + value;
                    let x = plot.x
                        + cell * index as f32
                        + (cell - group_width) * 0.5
                        + if chart.stacked {
                            0.0
                        } else {
                            group_width * series_index as f32 / chart.series.len() as f32
                        };
                    let width = if chart.stacked {
                        group_width
                    } else {
                        group_width / chart.series.len() as f32 - 1.0
                    };
                    let top = y(to);
                    let height = (y(from) - top).max(0.0);
                    let highlighted = chart.alert.is_some_and(|threshold| total >= threshold)
                        || chart.warn.is_some_and(|threshold| total >= threshold)
                        || chart.highlight.contains(&(start + index));
                    let color = if chart.alert.is_some_and(|threshold| total >= threshold) {
                        palette.danger
                    } else if chart.warn.is_some_and(|threshold| total >= threshold)
                        || chart.highlight.contains(&(start + index))
                    {
                        palette.caution
                    } else {
                        series.color.unwrap_or(palette.tone(series.tone))
                    };
                    let bar_rect = ClipRect {
                        x,
                        y: top,
                        width: width.max(1.0),
                        height,
                    };
                    let radius = chart.theme.corner_radius.min(3.0);
                    let primitive = if !highlighted {
                        if let Some([first, last]) = series.gradient {
                            Primitive::RoundedLinearGradient {
                                rect: bar_rect,
                                radius,
                                stops: vec![(0.0, first), (1.0, last)],
                            }
                        } else {
                            Primitive::RoundedRect {
                                rect: bar_rect,
                                radius,
                                color,
                            }
                        }
                    } else {
                        Primitive::RoundedRect {
                            rect: bar_rect,
                            radius,
                            color,
                        }
                    };
                    output.push(item(clip, z + 7, primitive));
                    if chart.stacked {
                        bottom = to;
                    }
                }
            }
        }
    }
    for index in [0, (count - 1) / 2, count - 1] {
        let x = plot.x + plot.width * index as f32 / (count - 1) as f32;
        label(
            output,
            clip,
            z + 8,
            [x - 12.0, plot.y + plot.height + 4.0],
            chart.labels[start + index].clone(),
            palette.muted,
        );
    }
    if chart.legend {
        for (index, series) in chart.series.iter().enumerate() {
            let x = plot.x + index as f32 * 105.0;
            let yy = rect.y + rect.height - 22.0;
            output.push(item(
                clip,
                z + 8,
                Primitive::RoundedRect {
                    rect: ClipRect {
                        x,
                        y: yy + 3.0,
                        width: 9.0,
                        height: 9.0,
                    },
                    radius: 1.0,
                    color: series.color.unwrap_or(palette.tone(series.tone)),
                },
            ));
            label(
                output,
                clip,
                z + 8,
                [x + 14.0, yy],
                series.label.clone(),
                palette.muted,
            );
        }
    }
}
