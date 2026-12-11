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

fn area_points(
    values: &[f32],
    index: usize,
    plot: ClipRect,
    max: f32,
    curve: ChartCurve,
) -> [[f32; 2]; 4] {
    let last = (values.len() - 1) as f32;
    let x0 = plot.x + plot.width * index as f32 / last;
    let x1 = plot.x + plot.width * (index + 1) as f32 / last;
    let y = |value: f32| plot.y + plot.height * (1.0 - (value / max).clamp(0.0, 1.0));
    let a = [x0, y(values[index])];
    let b = [x1, y(values[index + 1])];
    match curve {
        ChartCurve::Linear => cubic_linear(a, b),
        ChartCurve::Step => cubic_linear(a, [x1, a[1]]),
        ChartCurve::Natural => {
            let dx = (x1 - x0) / 3.0;
            let scale = -plot.height / max;
            let left = tangent(values, index) * scale;
            let right = tangent(values, index + 1) * scale;
            [
                a,
                [x0 + dx, a[1] + left / 3.0],
                [x1 - dx, b[1] - right / 3.0],
                b,
            ]
        }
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
    let focused = paint
        .world
        .get_resource::<UiFocus>()
        .and_then(|focus| focus.state(paint.layout.window))
        .is_some_and(|state| state.focused == Some(paint.entity));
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
            width: chart.theme.border_width + if focused { 1.0 } else { 0.0 },
            color: if focused {
                palette.live
            } else {
                palette.border
            },
        },
    ));
    for (index, option) in chart.range_options.iter().enumerate() {
        let [x, y, width, height] =
            chart.range_button_bounds([rect.x, rect.y], [rect.width, rect.height], index);
        let bounds = ClipRect {
            x,
            y,
            width,
            height,
        };
        let selected = chart.range_points.unwrap_or(chart.labels.len()) == option.points;
        output.push(item(
            clip,
            z + 2,
            Primitive::RoundedRect {
                rect: bounds,
                radius: chart.theme.corner_radius.min(3.0),
                color: if selected {
                    palette.live.with_alpha(0.18)
                } else {
                    palette.surface
                },
            },
        ));
        output.push(item(
            clip,
            z + 3,
            Primitive::RoundedBorder {
                rect: bounds,
                radius: chart.theme.corner_radius.min(3.0),
                width: 1.0,
                color: if selected {
                    palette.live
                } else {
                    palette.border
                },
            },
        ));
        let visible_chars = ((width - 8.0) / 8.0).floor().max(1.0) as usize;
        let text = option.label.chars().take(visible_chars).collect::<String>();
        label(
            output,
            clip,
            z + 4,
            [
                x + (width - text.chars().count() as f32 * 8.0) * 0.5,
                y + 1.0,
            ],
            text,
            if selected {
                palette.live
            } else {
                palette.muted
            },
        );
    }
    for (index, status) in chart.status.iter().enumerate() {
        let top = rect.y
            + if chart.range_options.is_empty() {
                5.0
            } else {
                27.0
            }
            + index as f32 * 15.0;
        label(
            output,
            clip,
            z + 4,
            [rect.x + 8.0, top],
            format!("{}  {}", status.label, status.value),
            palette.tone(status.tone),
        );
    }
    let [x, y, width, height] = chart.plot_bounds([rect.x, rect.y], [rect.width, rect.height]);
    let plot = ClipRect {
        x,
        y,
        width,
        height,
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
            let widths = chart
                .alarm_labels
                .iter()
                .map(|text| {
                    (text.chars().count() as f32 * 8.0 + 12.0)
                        .max(54.0)
                        .min((plot.width - 10.0).max(30.0))
                })
                .collect::<Vec<_>>();
            let total_width = widths.iter().sum::<f32>()
                + chart.alarm_labels.len().saturating_sub(1) as f32 * 4.0;
            let horizontal = total_width <= plot.width - 10.0;
            let mut next_x = plot.x + plot.width - total_width - 5.0;
            for (index, text) in chart.alarm_labels.iter().enumerate() {
                let box_width = widths[index];
                let box_x = if horizontal {
                    let x = next_x;
                    next_x += box_width + 4.0;
                    x
                } else {
                    plot.x + plot.width - box_width - 5.0
                };
                let box_y = plot.y + 3.0 + if horizontal { 0.0 } else { index as f32 * 20.0 };
                let bounds = ClipRect {
                    x: box_x,
                    y: box_y,
                    width: box_width,
                    height: 17.0,
                };
                output.push(item(
                    clip,
                    z + 8,
                    Primitive::RoundedRect {
                        rect: bounds,
                        radius: chart.theme.corner_radius.min(2.0),
                        color: palette.surface.mix(palette.danger, 0.14),
                    },
                ));
                output.push(item(
                    clip,
                    z + 9,
                    Primitive::RoundedBorder {
                        rect: bounds,
                        radius: chart.theme.corner_radius.min(2.0),
                        width: 1.0,
                        color: palette.danger,
                    },
                ));
                let visible_chars = ((box_width - 12.0) / 8.0).floor().max(1.0) as usize;
                label(
                    output,
                    clip,
                    z + 10,
                    [box_x + 6.0, box_y + 1.0],
                    text.chars().take(visible_chars).collect::<String>(),
                    palette.danger,
                );
            }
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
                if chart.dots {
                    for (index, value) in values.iter().enumerate() {
                        let x = plot.x + plot.width * index as f32 / (count - 1) as f32;
                        let yy = y(*value);
                        let marker_color = series.gradient.map_or(color, |[first, last]| {
                            first.mix(last, index as f32 / (count - 1) as f32)
                        });
                        output.push(item(
                            clip,
                            z + 8,
                            Primitive::Ellipse {
                                rect: ClipRect {
                                    x: x - 2.5,
                                    y: yy - 2.5,
                                    width: 5.0,
                                    height: 5.0,
                                },
                                color: marker_color,
                            },
                        ));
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
        ChartKind::Area => {
            let totals = (start..chart.labels.len())
                .map(|sample| {
                    chart
                        .series
                        .iter()
                        .map(|series| series.values[sample])
                        .sum::<f32>()
                })
                .collect::<Vec<_>>();
            for series_index in (0..chart.series.len()).rev() {
                let series = &chart.series[series_index];
                let values = (0..count)
                    .map(|sample| {
                        let raw = if chart.stacked {
                            chart.series[..=series_index]
                                .iter()
                                .map(|layer| layer.values[start + sample])
                                .sum::<f32>()
                        } else {
                            series.values[start + sample]
                        };
                        if chart.expanded && totals[sample] > 0.0 {
                            raw / totals[sample] * 100.0
                        } else {
                            raw
                        }
                    })
                    .collect::<Vec<_>>();
                let color = series.color.unwrap_or(palette.tone(series.tone));
                let [fill_top, fill_bottom] = series.gradient.unwrap_or([color, color]);
                let top_color = if chart.stacked {
                    fill_top
                } else {
                    fill_top.with_alpha(fill_top.3 * 0.7)
                };
                let bottom_color = if chart.stacked {
                    fill_bottom
                } else {
                    fill_bottom.with_alpha(fill_bottom.3 * 0.08)
                };
                for index in 0..count - 1 {
                    let points = area_points(&values, index, plot, max, chart.curve);
                    let gradient = series.gradient.map(|[first, last]| {
                        [
                            first.mix(last, index as f32 / (count - 1) as f32),
                            first.mix(last, (index + 1) as f32 / (count - 1) as f32),
                        ]
                    });
                    output.push(item(
                        clip,
                        z + 6,
                        Primitive::BezierArea {
                            points,
                            baseline_y: plot.y + plot.height,
                            top_color,
                            bottom_color,
                        },
                    ));
                    stroke(output, clip, z + 7, points, color, gradient);
                    if chart.curve == ChartCurve::Step {
                        let x = points[3][0];
                        line(
                            output,
                            clip,
                            z + 7,
                            [x, points[3][1]],
                            [x, y(values[index + 1])],
                            color,
                            2.0,
                        );
                    }
                }
            }
        }
    }
    if let Some(sample) = chart.hovered_sample.filter(|sample| *sample >= start) {
        let index = sample - start;
        let x = plot.x + plot.width * index as f32 / (count - 1) as f32;
        line(
            output,
            clip,
            z + 9,
            [x, plot.y],
            [x, plot.y + plot.height],
            palette.muted.with_alpha(0.65),
            1.0,
        );
        let tooltip_width = 138.0;
        let tooltip_height = 28.0 + chart.series.len() as f32 * 17.0;
        let tooltip_x = (x + 9.0)
            .min(rect.x + rect.width - tooltip_width - 6.0)
            .max(rect.x + 6.0);
        let tooltip_y = (plot.y + 8.0).min(rect.y + rect.height - tooltip_height - 6.0);
        let tooltip = ClipRect {
            x: tooltip_x,
            y: tooltip_y,
            width: tooltip_width,
            height: tooltip_height,
        };
        output.push(item(
            clip,
            z + 10,
            Primitive::RoundedRect {
                rect: tooltip,
                radius: chart.theme.corner_radius.min(4.0),
                color: palette.surface,
            },
        ));
        output.push(item(
            clip,
            z + 11,
            Primitive::RoundedBorder {
                rect: tooltip,
                radius: chart.theme.corner_radius.min(4.0),
                width: chart.theme.border_width.max(1.0),
                color: palette.border,
            },
        ));
        label(
            output,
            clip,
            z + 12,
            [tooltip_x + 8.0, tooltip_y + 5.0],
            chart.labels[sample].clone(),
            palette.muted,
        );
        for (series_index, series) in chart.series.iter().enumerate() {
            label(
                output,
                clip,
                z + 12,
                [
                    tooltip_x + 8.0,
                    tooltip_y + 22.0 + series_index as f32 * 17.0,
                ],
                format!("{} {:.1}", series.label, series.values[sample]),
                series.color.unwrap_or(palette.tone(series.tone)),
            );
        }
    }
    for index in [0, (count - 1) / 2, count - 1] {
        let x = plot.x + plot.width * index as f32 / (count - 1) as f32;
        let tick = &chart.labels[start + index];
        let estimated_width = tick.chars().count() as f32 * 8.5;
        let label_x = (x - estimated_width * 0.5)
            .max(rect.x + 6.0)
            .min(rect.x + rect.width - estimated_width - 6.0);
        label(
            output,
            clip,
            z + 8,
            [label_x, plot.y + plot.height + 4.0],
            tick.clone(),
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
