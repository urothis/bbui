use super::*;

/// One retained fragment paints all five digits and both separators. The host
/// may publish centiseconds at 60 Hz without rebuilding a segment widget tree.
pub(super) fn paint_evangelion_seven_segment(paint: &mut PaintEntityContext<'_>) {
    let Some(readout) = paint.world.get::<SevenSegmentReadout>(paint.entity) else {
        return;
    };
    let rect = paint.rect;
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let scale = (rect.width / 215.0).min(rect.height / 68.0);
    let y_origin = rect.y + (rect.height - 64.0 * scale).max(0.0) * 0.5;
    let draw_bar = |output: &mut Vec<DrawItem>, x: f32, y: f32, w: f32, h: f32, color: Rgba| {
        output.push(item(
            paint.clip,
            paint.z,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: rect.x + x * scale,
                    y: y_origin + y * scale,
                    width: w * scale,
                    height: h * scale,
                },
                radius: 1.4 * scale,
                color,
            },
        ));
    };
    // Source order: top, upper right, lower right, bottom, lower left,
    // upper left, middle. These rectangles keep the fixed 7-segment layout
    // while all items share a single retained paint fragment.
    const BARS: [[f32; 4]; 7] = [
        [3.0, 1.0, 31.0, 5.0],
        [32.0, 6.0, 5.0, 23.0],
        [32.0, 34.0, 5.0, 23.0],
        [3.0, 58.0, 31.0, 5.0],
        [0.0, 34.0, 5.0, 23.0],
        [0.0, 6.0, 5.0, 23.0],
        [3.0, 30.0, 31.0, 5.0],
    ];
    const DIGITS: [(f32, f32, f32); 5] = [
        (0.0, 0.0, 1.0),
        (55.0, 0.0, 1.0),
        (95.0, 0.0, 1.0),
        (150.0, 12.0, 0.78),
        (183.0, 12.0, 0.78),
    ];
    for (index, (x, y, size)) in DIGITS.into_iter().enumerate() {
        let mask = readout.masks[index];
        for (bit, [bar_x, bar_y, width, height]) in BARS.into_iter().enumerate() {
            let color = if mask & (1 << bit) != 0 {
                readout.on
            } else {
                readout.off
            };
            draw_bar(
                paint.output,
                x + bar_x * size,
                y + bar_y * size,
                width * size,
                height * size,
                color,
            );
        }
    }
    for (x, y, radius) in [
        (43.0, 22.0, 2.7),
        (43.0, 49.0, 2.7),
        (138.0, 31.0, 2.2),
        (138.0, 53.0, 2.2),
    ] {
        paint.output.push(item(
            paint.clip,
            paint.z,
            Primitive::Ellipse {
                rect: ClipRect {
                    x: rect.x + (x - radius) * scale,
                    y: y_origin + (y - radius) * scale,
                    width: radius * 2.0 * scale,
                    height: radius * 2.0 * scale,
                },
                color: readout.on,
            },
        ));
    }
}
