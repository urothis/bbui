use super::*;
use crate::evangelion::signals::{EvangelionSyncView, SyncState, SyncViewKind};

fn sync_line(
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
            color,
            width,
        },
    ));
}

fn sync_text(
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

fn sync_curve(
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

fn channel_color(view: &EvangelionSyncView, index: usize) -> Rgba {
    let channel = &view.model.channels[index];
    channel.color.unwrap_or_else(|| {
        if channel.offset_degrees.abs() > view.model.threshold_degrees {
            view.theme.palette.danger
        } else if channel.offset_degrees.abs() > view.model.threshold_degrees * 0.5 {
            view.theme.palette.caution
        } else {
            view.theme.palette.tone(channel.tone)
        }
    })
}

pub(super) fn paint_evangelion_sync_view(paint: &mut PaintEntityContext<'_>) {
    let Some(view) = paint.world.get::<EvangelionSyncView>(paint.entity) else {
        return;
    };
    if view.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width < 160.0
        || rect.height < 110.0
    {
        return;
    }
    let clip = paint.clip;
    let z = paint.z;
    let output = &mut *paint.output;
    let palette = view.theme.palette;
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect,
            radius: view.theme.corner_radius,
            color: palette.surface,
        },
    ));
    output.push(item(
        clip,
        z + 1,
        Primitive::RoundedBorder {
            rect,
            radius: view.theme.corner_radius,
            width: view.theme.border_width,
            color: palette.border,
        },
    ));
    if let Some(caption) = &view.caption {
        sync_text(
            output,
            clip,
            z + 3,
            [rect.x + 10.0, rect.y + 7.0],
            caption.clone(),
            palette.muted,
        );
    }
    if let Some(caption_jp) = &view.caption_jp {
        sync_text(
            output,
            clip,
            z + 3,
            [rect.x + 145.0, rect.y + 7.0],
            caption_jp.clone(),
            palette.muted,
        );
    }
    if let Some(unit) = &view.unit {
        let estimated_width = unit.chars().count() as f32 * 8.0;
        sync_text(
            output,
            clip,
            z + 3,
            [rect.x + rect.width - estimated_width - 9.0, rect.y + 7.0],
            unit.clone(),
            palette.muted,
        );
    }
    let heading_height =
        if view.caption.is_some() || view.caption_jp.is_some() || view.unit.is_some() {
            29.0
        } else {
            10.0
        };
    let plot = ClipRect {
        x: rect.x + if view.show_labels { 78.0 } else { 12.0 },
        y: rect.y + heading_height,
        width: (rect.width - if view.show_labels { 98.0 } else { 24.0 }).max(1.0),
        height: (rect.height
            - heading_height
            - if view.show_scale || view.show_time_axis {
                24.0
            } else {
                12.0
            })
        .max(1.0),
    };
    match view.kind {
        SyncViewKind::PhasePlot => paint_phase_plot(output, clip, z, view, plot),
        SyncViewKind::OffsetStrips => paint_offset_strips(output, clip, z, view, plot),
        SyncViewKind::Scope => paint_scope(output, clip, z, view, plot),
    }
}

fn paint_scope(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    view: &EvangelionSyncView,
    plot: ClipRect,
) {
    let palette = view.theme.palette;
    let screen = ClipRect {
        x: plot.x,
        y: plot.y,
        width: plot.width,
        height: plot.height - 12.0,
    };
    if view.show_grid {
        for division in 0..=8 {
            let x = screen.x + screen.width * division as f32 / 8.0;
            sync_line(
                output,
                clip,
                z + 2,
                [x, screen.y],
                [x, screen.y + screen.height],
                palette.grid,
                1.0,
            );
        }
        for division in 0..=4 {
            let y = screen.y + screen.height * division as f32 / 4.0;
            sync_line(
                output,
                clip,
                z + 2,
                [screen.x, y],
                [screen.x + screen.width, y],
                palette.grid,
                1.0,
            );
        }
    }
    let trace = |output: &mut Vec<DrawItem>,
                 offset: f32,
                 frequency: f32,
                 amplitude: f32,
                 color: Rgba,
                 gradient: Option<[Rgba; 2]>| {
        let steps = 48;
        let center_y = screen.y + screen.height * 0.5;
        let wave_height = screen.height * 0.31 * amplitude;
        for step in 0..steps {
            let x0 = step as f32 / steps as f32;
            let x1 = (step + 1) as f32 / steps as f32;
            let angle = |x: f32| std::f32::consts::TAU * (x * 2.0 * frequency + offset / 360.0);
            let y0 = center_y - angle(x0).sin() * wave_height;
            let y1 = center_y - angle(x1).sin() * wave_height;
            let dx = screen.width / steps as f32 / 3.0;
            let dy = (y1 - y0) / 3.0;
            let px0 = screen.x + screen.width * x0;
            let px1 = screen.x + screen.width * x1;
            let segment_gradient =
                gradient.map(|[first, last]| [first.mix(last, x0), first.mix(last, x1)]);
            sync_curve(
                output,
                clip,
                z + 4,
                [
                    [px0, y0],
                    [px0 + dx, y0 + dy],
                    [px1 - dx, y1 - dy],
                    [px1, y1],
                ],
                color,
                segment_gradient,
            );
        }
    };
    if view.show_reference {
        trace(output, 0.0, 1.0, 1.0, palette.muted.with_alpha(0.65), None);
    }
    for (index, channel) in view.model.channels.iter().enumerate() {
        trace(
            output,
            channel.offset_degrees,
            channel.frequency_hz.unwrap_or(view.model.reference_hz) / view.model.reference_hz,
            channel.amplitude,
            channel_color(view, index),
            channel.gradient,
        );
    }
    if view.show_scale {
        for (division, label) in [
            (0, "−360"),
            (2, "−180"),
            (4, "±0"),
            (6, "+180"),
            (8, "+360"),
        ] {
            let x = screen.x + screen.width * division as f32 / 8.0;
            let offset = match division {
                0 => 0.0,
                8 => 36.0,
                _ => 15.0,
            };
            sync_text(
                output,
                clip,
                z + 5,
                [x - offset, screen.y + screen.height + 4.0],
                label,
                palette.muted,
            );
        }
    }
    if let Some(alarm) = &view.alarm
        && view
            .model
            .channels
            .iter()
            .any(|channel| channel.offset_degrees.abs() > view.model.threshold_degrees)
    {
        let plate = ClipRect {
            x: screen.x + 8.0,
            y: screen.y + 8.0,
            width: 156.0_f32.min(screen.width - 16.0),
            height: if view.alarm_jp.is_some() { 46.0 } else { 32.0 },
        };
        output.push(item(
            clip,
            z + 6,
            Primitive::RoundedRect {
                rect: plate,
                radius: 0.0,
                color: palette.danger,
            },
        ));
        sync_text(
            output,
            clip,
            z + 7,
            [plate.x + 8.0, plate.y + 8.0],
            alarm.clone(),
            palette.surface,
        );
        if let Some(alarm_jp) = &view.alarm_jp {
            sync_text(
                output,
                clip,
                z + 7,
                [plate.x + 8.0, plate.y + 27.0],
                alarm_jp.clone(),
                palette.surface,
            );
        }
    }
}

fn paint_phase_plot(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    view: &EvangelionSyncView,
    plot: ClipRect,
) {
    let palette = view.theme.palette;
    let center = plot.x + plot.width * 0.5;
    let axis_y = plot.y + plot.height - 12.0;
    if view.show_limit {
        let half = plot.width * 0.5 * view.model.threshold_degrees / view.model.range_degrees;
        output.push(item(
            clip,
            z + 2,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: center - half,
                    y: plot.y,
                    width: half * 2.0,
                    height: axis_y - plot.y,
                },
                radius: 0.0,
                color: palette.live.with_alpha(0.075),
            },
        ));
        for x in [center - half, center + half] {
            sync_line(
                output,
                clip,
                z + 3,
                [x, plot.y],
                [x, axis_y],
                palette.caution.with_alpha(0.6),
                1.0,
            );
        }
    }
    sync_line(
        output,
        clip,
        z + 4,
        [plot.x, axis_y],
        [plot.x + plot.width, axis_y],
        palette.muted,
        1.0,
    );
    sync_line(
        output,
        clip,
        z + 4,
        [center, plot.y],
        [center, axis_y],
        palette.grid,
        1.0,
    );
    let count = view.model.channels.len();
    let row_height = (axis_y - plot.y - 12.0) / count as f32;
    for (index, channel) in view.model.channels.iter().enumerate() {
        let start_y = plot.y + 8.0 + index as f32 * row_height;
        let end_x = center
            + (channel.offset_degrees / view.model.range_degrees).clamp(-1.0, 1.0)
                * plot.width
                * 0.5;
        let color = channel_color(view, index);
        if view.show_labels {
            sync_text(
                output,
                clip,
                z + 6,
                [plot.x - 68.0, start_y - 6.0],
                channel.label.clone(),
                color,
            );
        }
        let dx = end_x - plot.x;
        sync_curve(
            output,
            clip,
            z + 5,
            [
                [plot.x, start_y],
                [plot.x + dx * 0.35, start_y + row_height * 0.25],
                [end_x - dx * 0.2, axis_y - row_height * 0.65],
                [end_x, axis_y],
            ],
            color,
            channel.gradient,
        );
        output.push(item(
            clip,
            z + 6,
            Primitive::Ellipse {
                rect: ClipRect {
                    x: end_x - 2.5,
                    y: axis_y - 2.5,
                    width: 5.0,
                    height: 5.0,
                },
                color,
            },
        ));
    }
    if view.show_scale {
        for (fraction, sign) in [(0.0, -1.0), (0.5, 0.0), (1.0, 1.0)] {
            let x = plot.x + plot.width * fraction;
            sync_text(
                output,
                clip,
                z + 6,
                [x - 16.0, axis_y + 4.0],
                format!("{:+.0}", sign * view.model.range_degrees),
                palette.muted,
            );
        }
    }
}

fn paint_offset_strips(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    view: &EvangelionSyncView,
    plot: ClipRect,
) {
    let palette = view.theme.palette;
    let count = view.model.channels.len();
    let row_height = plot.height / count as f32;
    let history_width = (plot.width
        - if view.show_values { 72.0 } else { 0.0 }
        - if view.show_tags { 52.0 } else { 0.0 })
    .max(1.0);
    for (index, channel) in view.model.channels.iter().enumerate() {
        let row_top = plot.y + index as f32 * row_height;
        let baseline = row_top + row_height * 0.5;
        let amplitude = (row_height * 0.43).min(16.0);
        let map_y = |offset: f32| {
            baseline - (offset / view.model.range_degrees).clamp(-1.0, 1.0) * amplitude
        };
        let color = channel_color(view, index);
        sync_line(
            output,
            clip,
            z + 2,
            [plot.x, baseline],
            [plot.x + history_width, baseline],
            palette.grid,
            1.0,
        );
        if view.show_labels {
            sync_text(
                output,
                clip,
                z + 5,
                [plot.x - 68.0, baseline - 7.0],
                channel.label.clone(),
                color,
            );
        }
        let values = &channel.history_degrees;
        if values.len() >= 2 {
            for segment in 0..values.len() - 1 {
                let x0 = plot.x + history_width * segment as f32 / (values.len() - 1) as f32;
                let x1 = plot.x + history_width * (segment + 1) as f32 / (values.len() - 1) as f32;
                let y0 = map_y(values[segment]);
                let y1 = map_y(values[segment + 1]);
                let dx = (x1 - x0) / 3.0;
                let dy = (y1 - y0) / 3.0;
                let gradient = channel.gradient.map(|[first, last]| {
                    [
                        first.mix(last, segment as f32 / (values.len() - 1) as f32),
                        first.mix(last, (segment + 1) as f32 / (values.len() - 1) as f32),
                    ]
                });
                sync_curve(
                    output,
                    clip,
                    z + 4,
                    [[x0, y0], [x0 + dx, y0 + dy], [x1 - dx, y1 - dy], [x1, y1]],
                    color,
                    gradient,
                );
            }
        }
        if view.show_values {
            sync_text(
                output,
                clip,
                z + 5,
                [plot.x + history_width + 6.0, baseline - 7.0],
                format!("{:+.1}°", channel.offset_degrees),
                color,
            );
        }
        if view.show_tags {
            let state = channel.status.unwrap_or_else(|| {
                if channel.offset_degrees.abs() > view.model.threshold_degrees {
                    SyncState::Lost
                } else if channel.offset_degrees.abs() > view.model.threshold_degrees * 0.5 {
                    SyncState::Drifting
                } else {
                    SyncState::Locked
                }
            });
            let (tag, tone) = match state {
                SyncState::Locked => ("LOCK", palette.live),
                SyncState::Drifting => ("DRIFT", palette.caution),
                SyncState::Lost => ("OUT", palette.danger),
            };
            sync_text(
                output,
                clip,
                z + 5,
                [plot.x + plot.width - 39.0, baseline - 7.0],
                tag,
                tone,
            );
        }
    }
    if view.show_time_axis {
        sync_text(
            output,
            clip,
            z + 5,
            [plot.x, plot.y + plot.height + 3.0],
            format!("−{:.0}s", view.model.history_seconds),
            palette.muted,
        );
        sync_text(
            output,
            clip,
            z + 5,
            [plot.x + history_width - 22.0, plot.y + plot.height + 3.0],
            "NOW",
            palette.muted,
        );
    }
}
