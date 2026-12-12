use super::*;

/// One retained GPU node paints the five source-shaped digits and separators.
/// Changing centiseconds updates one material; idle frames reuse it unchanged.
pub(super) fn paint_evangelion_seven_segment(paint: &mut PaintEntityContext<'_>) {
    let Some(readout) = paint.world.get::<SevenSegmentReadout>(paint.entity) else {
        return;
    };
    if paint.rect.width <= 0.0 || paint.rect.height <= 0.0 {
        return;
    }
    paint.output.push(item(
        paint.clip,
        paint.z,
        Primitive::SevenSegmentDisplay {
            rect: ClipRect::from(paint.rect),
            masks: readout.masks,
            on: readout.on,
            off: readout.off,
            glow_strength: readout.glow_strength,
        },
    ));
}
