use super::*;
use crate::telemetry::LevelBarsPaint;

/// Paint a bounded set of vertical columns in one fragment. Neither the
/// per-cell geometry nor the threshold marker exists as layout entities.
pub(crate) fn paint_eva_level_bars(paint: &mut PaintEntityContext<'_>) {
    let Some(bars) = paint.world.get::<LevelBarsPaint>(paint.entity) else {
        return;
    };
    if bars.count == 0 || bars.segments == 0 {
        return;
    }
    let rect = paint.rect;
    let width = f32::from(bars.count) * 30.0 + f32::from(bars.count - 1) * 12.0;
    let height = f32::from(bars.segments) * 9.0 - 2.0;
    let scale = (rect.width / width).min(rect.height / height);
    if !scale.is_finite() || scale <= 0.0 {
        return;
    }
    for column in 0..usize::from(bars.count) {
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
                        x: rect.x + (column as f32 * 42.0 + 3.0) * scale,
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
