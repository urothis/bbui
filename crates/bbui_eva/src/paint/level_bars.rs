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
    for column in first.min(bars.count)..end.min(bars.count) {
        let x = rect.x + (column as f32 * 42.0 + 3.0) * scale;
        for segment in 0..bars.segments {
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
                        y: rect.y + f32::from(bars.segments - segment - 1) * 9.0 * scale,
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
