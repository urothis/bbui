use super::*;
use crate::telemetry::SevenSegmentReadout;

/// One retained GPU node paints the five source-shaped digits and separators.
/// Changing centiseconds updates one material; idle frames reuse it unchanged.
pub(crate) fn paint_eva_seven_segment(paint: &mut PaintEntityContext<'_>) {
    let Some(readout) = paint.world.get::<SevenSegmentReadout>(paint.entity) else {
        return;
    };
    if paint.rect.width <= 0.0 || paint.rect.height <= 0.0 {
        return;
    }
    paint.output.push(item(
        paint.clip,
        paint.z,
        crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::SevenSegmentDisplay {
            rect: ClipRect::from(paint.rect),
            masks: readout.masks,
            on: readout.on,
            off: readout.off,
            glow_strength: readout.glow_strength,
        }),
    ));
}
