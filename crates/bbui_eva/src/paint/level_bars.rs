use super::*;
use crate::telemetry::LevelBarsPaint;

/// Paint the visible vertical columns in one fragment. Neither the
/// per-cell geometry nor the threshold marker exists as layout entities.
pub(crate) fn paint_eva_level_bars(paint: &mut PaintEntityContext<'_>) {
    let Some(bars) = paint.world.get::<LevelBarsPaint>(paint.entity) else {
        return;
    };
    if bars.count == 0
        || bars.segments == 0
        || bars.active.len() < bars.count
        || bars.colors.len() < bars.count
        || bars.states.len() < bars.count
    {
        return;
    }
    let rect = paint.rect;
    let source_height = f32::from(bars.segments) * 13.0 - 3.0;
    let scale = rect.height / source_height;
    if !scale.is_finite() || scale <= 0.0 || rect.width <= 0.0 {
        return;
    }
    let gap = (10.0 * scale).min(rect.width / bars.count.saturating_sub(1).max(1) as f32 * 0.5);
    let cell_width =
        ((rect.width - gap * bars.count.saturating_sub(1) as f32) / bars.count as f32).max(0.0);
    let stride = cell_width + gap;
    let height = source_height * scale;
    let first = ((paint.clip.x - rect.x - cell_width) / stride)
        .floor()
        .max(0.0) as usize;
    let end = ((paint.clip.x + paint.clip.width - rect.x) / stride)
        .ceil()
        .max(0.0) as usize;
    let pitch = 13.0 * scale;
    let cell_height = 10.0 * scale;
    let first_row = ((paint.clip.y - rect.y - cell_height) / pitch)
        .floor()
        .max(0.0) as u16;
    let end_row = ((paint.clip.y + paint.clip.height - rect.y) / pitch)
        .ceil()
        .max(0.0) as u16;
    for column in first.min(bars.count)..end.min(bars.count) {
        let x = rect.x + column as f32 * stride;
        if pitch < 1.0 {
            // More than one cell per physical pixel is visually continuous.
            // Emit a bounded number of bands instead of thousands of
            // subpixel primitives when a tall source group is compressed.
            let column_rect = ClipRect {
                x,
                y: rect.y,
                width: cell_width,
                height,
            };
            paint.output.push(item(
                paint.clip,
                paint.z,
                Primitive::RoundedRect {
                    rect: column_rect,
                    radius: 1.5 * scale,
                    color: bars.track,
                },
            ));
            let active = bars.active[column].min(bars.segments);
            if active > 0 {
                let fill_height = column_rect.height * f32::from(active) / f32::from(bars.segments);
                let gradient = bars
                    .gradient
                    .filter(|_| bars.states[column].gradient_allowed());
                let band_count = if gradient.is_some() { 16 } else { 1 };
                for band in 0..band_count {
                    let color = gradient.map_or(bars.colors[column], |[start, end]| {
                        let normalized = (band as f32 + 0.5) / band_count as f32;
                        let segment = normalized * f32::from(active.saturating_sub(1));
                        start.mix(end, segment / f32::from(bars.segments.max(2) - 1))
                    });
                    paint.output.push(item(
                        paint.clip,
                        paint.z,
                        Primitive::RoundedRect {
                            rect: ClipRect {
                                x,
                                y: column_rect.y + column_rect.height
                                    - fill_height * (band + 1) as f32 / band_count as f32,
                                width: column_rect.width,
                                height: fill_height / band_count as f32,
                            },
                            radius: 0.0,
                            color,
                        },
                    ));
                }
            }
            continue;
        }
        for row in first_row.min(bars.segments)..end_row.min(bars.segments) {
            let segment = bars.segments - row - 1;
            let active = segment < bars.active[column];
            let cell = ClipRect {
                x,
                y: rect.y + f32::from(row) * pitch,
                width: cell_width,
                height: cell_height,
            };
            if let Some(fui) = bars.fui {
                let state = bars.states[column];
                let gradient = bars.gradient.filter(|_| state.gradient_allowed());
                let alternate = row % 2 == 0 && !state.custom_color() && gradient.is_none();
                let border = if !active {
                    fui.inactive_border
                } else if state.bad() {
                    bars.colors[column]
                } else if alternate {
                    fui.alternate
                } else if let Some([start, end]) = gradient {
                    start.mix(
                        end,
                        f32::from(segment) / f32::from(bars.segments.max(2) - 1),
                    )
                } else {
                    bars.colors[column]
                };
                if active {
                    paint.output.push(item(
                        paint.clip,
                        paint.z,
                        Primitive::RoundedRect {
                            rect: cell,
                            radius: 0.0,
                            color: if state.bad() {
                                fui.alert_fill
                            } else {
                                border.with_alpha(if alternate { 0.38 } else { 0.42 })
                            },
                        },
                    ));
                }
                paint.output.push(item(
                    paint.clip,
                    paint.z + 1,
                    Primitive::RoundedBorder {
                        rect: cell,
                        radius: 0.0,
                        width: 1.0 * scale,
                        color: border,
                    },
                ));
                if active && state.bad() {
                    paint.output.push(item(
                        paint.clip,
                        paint.z + 2,
                        Primitive::Line {
                            from: [cell.x + cell.width * 0.2, cell.y + cell.height * 0.5],
                            to: [cell.x + cell.width * 0.8, cell.y + cell.height * 0.5],
                            width: 1.0 * scale,
                            color: fui.center_mark,
                        },
                    ));
                }
                continue;
            }
            let color = if active && bars.states[column].gradient_allowed() {
                bars.gradient.map_or(bars.colors[column], |[start, end]| {
                    start.mix(
                        end,
                        f32::from(segment) / f32::from(bars.segments.max(2) - 1),
                    )
                })
            } else if active {
                bars.colors[column]
            } else {
                bars.track
            };
            paint.output.push(item(
                paint.clip,
                paint.z,
                Primitive::RoundedRect {
                    rect: cell,
                    radius: 1.5 * scale,
                    color,
                },
            ));
        }
    }
    if let Some(threshold) = bars.threshold {
        let y = rect.y + (1.0 - threshold.clamp(0.0, 1.0)) * height;
        if bars.fui.is_some() {
            let dash = 4.0 * scale.max(0.25);
            let period = dash * 2.0;
            let first = ((paint.clip.x - rect.x) / period).floor().max(0.0) as usize;
            let end = ((paint.clip.x + paint.clip.width - rect.x) / period)
                .ceil()
                .max(0.0) as usize;
            for index in first..end {
                let x = rect.x + index as f32 * period;
                if x >= rect.x + rect.width {
                    break;
                }
                paint.output.push(item(
                    paint.clip,
                    paint.z + 3,
                    Primitive::Line {
                        from: [x, y],
                        to: [(x + dash).min(rect.x + rect.width), y],
                        width: 1.0 * scale,
                        color: bars.threshold_color,
                    },
                ));
            }
        } else {
            paint.output.push(item(
                paint.clip,
                paint.z + 1,
                Primitive::Line {
                    from: [rect.x, y],
                    to: [rect.x + rect.width, y],
                    width: 1.25 * scale,
                    color: bars.threshold_color,
                },
            ));
        }
    }
}
