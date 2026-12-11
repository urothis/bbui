use super::*;
use crate::evangelion::waveform::EvangelionWaveform;

fn wave_line(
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

fn wave_text(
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

struct WaveTubeSpec {
    cycles: f32,
    scroll: f32,
    phase: f32,
    amplitude: f32,
    colors: [Rgba; 3],
    width: f32,
}

fn wave_tube(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    plot: ClipRect,
    spec: WaveTubeSpec,
) {
    let steps = (plot.width / 12.0).ceil().clamp(16.0, 64.0) as usize;
    let height = plot.height * spec.amplitude;
    let center = plot.y + plot.height * 0.5;
    let value = |x: f32| {
        let angle = std::f32::consts::TAU * (x * spec.cycles - spec.scroll + spec.phase);
        let (sine, cosine) = angle.sin_cos();
        (
            center - sine * height,
            -std::f32::consts::TAU * spec.cycles * cosine * height,
        )
    };
    for step in 0..steps {
        let x0 = step as f32 / steps as f32;
        let x1 = (step + 1) as f32 / steps as f32;
        let px0 = plot.x + x0 * plot.width;
        let px1 = plot.x + x1 * plot.width;
        let (y0, slope0) = value(x0);
        let (y1, slope1) = value(x1);
        let dx = (px1 - px0) / 3.0;
        let dt = (x1 - x0) / 3.0;
        let color_at = |t: f32| {
            if t <= 0.5 {
                spec.colors[0].mix(spec.colors[1], t * 2.0)
            } else {
                spec.colors[1].mix(spec.colors[2], (t - 0.5) * 2.0)
            }
        };
        output.push(item(
            clip,
            z,
            Primitive::BezierGradient {
                points: [
                    [px0, y0],
                    [px0 + dx, y0 + slope0 * dt],
                    [px1 - dx, y1 - slope1 * dt],
                    [px1, y1],
                ],
                width: spec.width,
                start_color: color_at(x0),
                end_color: color_at(x1),
            },
        ));
    }
}

pub(super) fn paint_evangelion_waveform(paint: &mut PaintEntityContext<'_>) {
    let Some(wave) = paint.world.get::<EvangelionWaveform>(paint.entity) else {
        return;
    };
    if wave.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width < 160.0
        || rect.height < 100.0
    {
        return;
    }
    let clip = paint.clip;
    let z = paint.z;
    let output = &mut *paint.output;
    let colors = wave.colors;
    let palette = wave.theme.palette;
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect,
            radius: wave.theme.corner_radius,
            color: colors.background,
        },
    ));
    output.push(item(
        clip,
        z + 1,
        Primitive::RoundedBorder {
            rect,
            radius: wave.theme.corner_radius,
            width: wave.theme.border_width,
            color: palette.border,
        },
    ));
    let has_header = wave.header
        && (wave.title.is_some()
            || wave.subtitle.is_some()
            || wave.readout_label.is_some()
            || wave.readout_value.is_some());
    if has_header {
        if let Some(title) = &wave.title {
            wave_text(
                output,
                clip,
                z + 5,
                [rect.x + 12.0, rect.y + 10.0],
                title.clone(),
                palette.text,
            );
        }
        if let Some(subtitle) = &wave.subtitle {
            wave_text(
                output,
                clip,
                z + 5,
                [rect.x + 12.0, rect.y + 31.0],
                subtitle.clone(),
                palette.muted,
            );
        }
        if wave.readout_label.is_some() || wave.readout_value.is_some() {
            let x = rect.x + rect.width - 112.0;
            wave_text(
                output,
                clip,
                z + 5,
                [x, rect.y + 7.0],
                wave.readout_label.as_deref().unwrap_or("PHASE"),
                palette.muted,
            );
            wave_text(
                output,
                clip,
                z + 5,
                [x, rect.y + 27.0],
                format!(
                    "{}{}",
                    wave.readout_value
                        .clone()
                        .unwrap_or_else(|| format!("{:+.0}", wave.phase)),
                    wave.readout_unit.as_deref().unwrap_or("")
                ),
                if wave.phase.abs() > wave.tolerance {
                    colors.offset_alert
                } else {
                    colors.signal[0]
                },
            );
        }
    }
    let top = rect.y + if has_header { 61.0 } else { 12.0 };
    let bottom = if wave.axis { 27.0 } else { 12.0 } + if wave.legend { 22.0 } else { 0.0 };
    let plot = ClipRect {
        x: rect.x + 12.0,
        y: top,
        width: rect.width - 24.0,
        height: (rect.y + rect.height - bottom - top).max(1.0),
    };
    if wave.grid {
        for division in 1..4 {
            let x = plot.x + plot.width * division as f32 / 4.0;
            wave_line(
                output,
                clip,
                z + 2,
                [x, plot.y],
                [x, plot.y + plot.height],
                colors.grid,
                1.0,
            );
        }
        wave_line(
            output,
            clip,
            z + 2,
            [plot.x, plot.y + plot.height * 0.5],
            [plot.x + plot.width, plot.y + plot.height * 0.5],
            colors.grid,
            1.0,
        );
    }
    if wave.rails {
        for y in [plot.y, plot.y + plot.height] {
            wave_line(
                output,
                clip,
                z + 3,
                [plot.x, y],
                [plot.x + plot.width, y],
                colors.rail,
                1.0,
            );
        }
    }
    if wave.reference {
        wave_tube(
            output,
            clip,
            z + 4,
            plot,
            WaveTubeSpec {
                cycles: wave.cycles,
                scroll: 0.0,
                phase: 0.0,
                amplitude: wave.amplitude,
                colors: [
                    colors.reference[0],
                    colors.reference[1],
                    colors.reference[0],
                ],
                width: 2.0,
            },
        );
    } else {
        wave_tube(
            output,
            clip,
            z + 4,
            plot,
            WaveTubeSpec {
                cycles: wave.cycles,
                scroll: wave.scroll_cycles,
                phase: 0.0,
                amplitude: wave.amplitude * 0.91,
                colors: [colors.carrier; 3],
                width: 1.0,
            },
        );
        wave_tube(
            output,
            clip,
            z + 5,
            plot,
            WaveTubeSpec {
                cycles: wave.cycles,
                scroll: wave.scroll_cycles,
                phase: 0.0,
                amplitude: wave.amplitude,
                colors: colors.signal,
                width: 2.0,
            },
        );
        let offset = if wave.phase.abs() > wave.tolerance {
            colors.offset_alert
        } else {
            colors.offset_ok
        };
        wave_tube(
            output,
            clip,
            z + 6,
            plot,
            WaveTubeSpec {
                cycles: wave.cycles,
                scroll: wave.scroll_cycles,
                phase: wave.phase / 100.0,
                amplitude: wave.amplitude,
                colors: [offset; 3],
                width: 1.5,
            },
        );
    }
    if wave.axis {
        for index in 0..wave.ticks.count() {
            let tick = wave.ticks.min + (index * wave.ticks.step) as i32;
            let x = plot.x
                + plot.width * (tick - wave.ticks.min) as f32
                    / (wave.ticks.max - wave.ticks.min) as f32;
            wave_line(
                output,
                clip,
                z + 3,
                [x, plot.y + plot.height],
                [x, plot.y + plot.height + 4.0],
                colors.scale,
                1.0,
            );
            wave_text(
                output,
                clip,
                z + 4,
                [x - 9.0, plot.y + plot.height + 7.0],
                wave.ticks
                    .labels
                    .as_ref()
                    .and_then(|labels| labels.get(index))
                    .cloned()
                    .unwrap_or_else(|| format!("{tick:+}")),
                colors.scale,
            );
        }
    }
    if wave.legend {
        let y = rect.y + rect.height - 17.0;
        let reference = [("REFERENCE", colors.reference[0])];
        let signal = [
            ("SIGNAL", colors.signal[0]),
            ("OFFSET", colors.offset_ok),
            ("CARRIER", colors.carrier),
        ];
        let entries: &[(&str, Rgba)] = if wave.reference { &reference } else { &signal };
        let mut draw_entry = |index: usize, label: &str, color: Rgba| {
            let x = rect.x + 12.0 + index as f32 * 95.0;
            wave_line(
                output,
                clip,
                z + 5,
                [x, y + 6.0],
                [x + 12.0, y + 6.0],
                color,
                2.0,
            );
            wave_text(output, clip, z + 5, [x + 16.0, y], label, palette.muted);
        };
        if wave.legend_items.is_empty() {
            for (index, &(label, color)) in entries.iter().enumerate() {
                draw_entry(index, label, color);
            }
        } else {
            for (index, entry) in wave.legend_items.iter().enumerate() {
                draw_entry(index, &entry.label, entry.color);
            }
        }
    }
}
