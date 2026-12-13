use super::*;
use crate::eva::waveform::{EvaWaveform, WaveformOrientation, WaveformShape};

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
    solenoid: bool,
    vertical: bool,
    mirrored: bool,
    cycles: f32,
    scroll: f32,
    phase: f32,
    amplitude: f32,
    colors: [Rgba; 3],
    width: f32,
    strands: u8,
    ring_every: u8,
}

fn wave_tube(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    plot: ClipRect,
    spec: WaveTubeSpec,
) {
    output.push(item(
        clip,
        z,
        Primitive::WaveformTube {
            rect: plot,
            solenoid: spec.solenoid,
            vertical: spec.vertical,
            mirrored: spec.mirrored,
            cycles: spec.cycles,
            scroll_cycles: spec.scroll,
            phase_radians: spec.phase,
            amplitude: spec.amplitude,
            strands: spec.strands,
            ring_every: spec.ring_every,
            colors: spec.colors,
            width: spec.width,
        },
    ));
}

pub(super) fn paint_eva_waveform(paint: &mut PaintEntityContext<'_>) {
    let Some(wave) = paint.world.get::<EvaWaveform>(paint.entity) else {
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
            || wave.readout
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
                colors.header,
            );
        }
        if let Some(subtitle) = &wave.subtitle {
            wave_text(
                output,
                clip,
                z + 5,
                [rect.x + 12.0, rect.y + 31.0],
                subtitle.clone(),
                colors.subhead,
            );
        }
        if wave.readout || wave.readout_label.is_some() || wave.readout_value.is_some() {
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
        for column in 1..=4 {
            let x = plot.x + plot.width * column as f32 / 5.0;
            for y in [
                plot.y + 20.0,
                plot.y + plot.height * 0.5,
                plot.y + plot.height - 20.0,
            ] {
                wave_line(
                    output,
                    clip,
                    z + 2,
                    [x - 6.0, y],
                    [x + 6.0, y],
                    colors.grid,
                    1.0,
                );
                wave_line(
                    output,
                    clip,
                    z + 2,
                    [x, y - 6.0],
                    [x, y + 6.0],
                    colors.grid,
                    1.0,
                );
            }
        }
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
    let drift = if wave.reference {
        0.0
    } else {
        wave.phase / 50.0 * 1.15
    };
    let solenoid = wave.shape == WaveformShape::Solenoid;
    let vertical = wave.orientation == WaveformOrientation::Vertical;
    let mirrored = wave.mirrored;
    if wave.show_carrier {
        wave_tube(
            output,
            clip,
            z + 4,
            plot,
            WaveTubeSpec {
                solenoid,
                vertical,
                mirrored,
                cycles: wave.cycles,
                scroll: wave.scroll_cycles,
                phase: 1.9 + drift * 0.7,
                amplitude: wave.amplitude,
                colors: [colors.carrier; 3],
                width: 1.6,
                strands: 5,
                ring_every: 0,
            },
        );
    }
    if wave.reference {
        wave_tube(
            output,
            clip,
            z + 4,
            plot,
            WaveTubeSpec {
                solenoid,
                vertical,
                mirrored,
                cycles: wave.cycles,
                scroll: wave.scroll_cycles,
                phase: 0.0,
                amplitude: wave.amplitude,
                colors: [
                    colors.reference[0],
                    colors.reference[1],
                    colors.reference[1],
                ],
                width: 1.5,
                strands: 10,
                ring_every: 6,
            },
        );
    } else {
        wave_tube(
            output,
            clip,
            z + 5,
            plot,
            WaveTubeSpec {
                solenoid,
                vertical,
                mirrored,
                cycles: wave.cycles,
                scroll: wave.scroll_cycles,
                phase: 0.0,
                amplitude: wave.amplitude,
                colors: colors.signal,
                width: 1.5,
                strands: if solenoid { 40 } else { 11 },
                ring_every: 5,
            },
        );
        if wave.show_offset {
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
                    solenoid,
                    vertical,
                    mirrored,
                    cycles: wave.cycles,
                    scroll: wave.scroll_cycles,
                    phase: drift + 0.35,
                    amplitude: wave.amplitude,
                    colors: [offset; 3],
                    width: 1.3,
                    strands: 6,
                    ring_every: 0,
                },
            );
        }
    }
    if wave.axis {
        for index in 0..wave.ticks.count() {
            let tick = wave.ticks.min + (index * wave.ticks.step) as i32;
            let x = plot.x
                + plot.width
                    * (0.06
                        + 0.88 * (tick - wave.ticks.min) as f32
                            / (wave.ticks.max - wave.ticks.min) as f32);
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
            let mut index = 0;
            for &(label, color) in entries {
                if (label == "CARRIER" && !wave.show_carrier)
                    || (label == "OFFSET" && !wave.show_offset)
                {
                    continue;
                }
                draw_entry(index, label, color);
                index += 1;
            }
        } else {
            for (index, entry) in wave.legend_items.iter().enumerate() {
                draw_entry(index, &entry.label, entry.color);
            }
        }
    }
}
