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
        || bars.gradient_allowed.len() < bars.count
    {
        return;
    }
    let rect = paint.rect;
    let width = bars.count as f32 * 30.0 + (bars.count - 1) as f32 * 12.0;
    let height = f32::from(bars.segments) * 9.0 - 2.0;
    let scale = (rect.width / width).min(rect.height / height);
    if !scale.is_finite() || scale <= 0.0 {
        return;
    }
    let stride = 42.0 * scale;
    let first_x = rect.x + 3.0 * scale;
    let first = ((paint.clip.x - first_x - 24.0 * scale) / stride)
        .floor()
        .max(0.0) as usize;
    let end = ((paint.clip.x + paint.clip.width - first_x) / stride)
        .ceil()
        .max(0.0) as usize;
    let pitch = 9.0 * scale;
    let cell_height = 7.0 * scale;
    let first_row = ((paint.clip.y - rect.y - cell_height) / pitch)
        .floor()
        .max(0.0) as u16;
    let end_row = ((paint.clip.y + paint.clip.height - rect.y) / pitch)
        .ceil()
        .max(0.0) as u16;
    for column in first.min(bars.count)..end.min(bars.count) {
        let x = rect.x + (column as f32 * 42.0 + 3.0) * scale;
        if pitch < 1.0 {
            // More than one cell per physical pixel is visually continuous.
            // Emit a bounded number of bands instead of thousands of
            // subpixel primitives when a tall source group is compressed.
            let column_rect = ClipRect {
                x,
                y: rect.y,
                width: 24.0 * scale,
                height: height * scale,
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
                let gradient = bars.gradient.filter(|_| bars.gradient_allowed[column]);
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
            let color = if active && bars.gradient_allowed[column] {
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
                    rect: ClipRect {
                        x,
                        y: rect.y + f32::from(row) * pitch,
                        width: 24.0 * scale,
                        height: 7.0 * scale,
                    },
                    radius: 1.5 * scale,
                    color,
                },
            ));
        }
    }
    if let Some(threshold) = bars.threshold {
        let y = rect.y + (1.0 - threshold.clamp(0.0, 1.0)) * height * scale;
        paint.output.push(item(
            paint.clip,
            paint.z + 1,
            Primitive::Line {
                from: [rect.x, y],
                to: [rect.x + width * scale, y],
                width: 1.25 * scale,
                color: bars.threshold_color,
            },
        ));
    }
}
