use super::*;
use crate::solenoid::{EvaSolenoidGraph, SolenoidOrientation};

pub(crate) fn paint_eva_solenoid(paint: &mut PaintEntityContext<'_>) {
    let Some(source_graph) = paint.world.get::<EvaSolenoidGraph>(paint.entity) else {
        return;
    };
    let themed = crate::themed_for_entity(paint.world, paint.entity, source_graph);
    let graph = themed.as_ref().unwrap_or(source_graph);
    if graph.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width < 120.0
        || rect.height < 160.0
    {
        return;
    }
    let clip = paint.clip;
    let z = paint.z;
    let output = &mut *paint.output;
    let colors = graph.colors;
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect,
            radius: 0.0,
            color: colors.background,
        },
    ));
    if graph.frame {
        output.push(item(
            clip,
            z + 1,
            Primitive::RoundedBorder {
                rect,
                radius: 0.0,
                width: 1.0,
                color: colors.frame,
            },
        ));
    }
    let inset = if graph.frame { 10.0 } else { 0.0 };
    let plot = ClipRect {
        x: rect.x + inset,
        y: rect.y + inset,
        width: rect.width - inset * 2.0,
        height: rect.height - inset * 2.0,
    };
    let mut tube = |layer: i32,
                    phase: f32,
                    strands: u8,
                    rib_spacing: u8,
                    rib_strength: f32,
                    width: f32,
                    inks: [Rgba; 3]| {
        output.push(item(
            clip,
            z + layer,
            crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::SolenoidGraph {
                rect: plot,
                phase: phase.rem_euclid(1.0),
                cycles: graph.cycles,
                amplitude: graph.amplitude,
                strands,
                strand_span: graph.strand_span,
                phase_bias: graph.phase_bias,
                fold_center: graph.fold_center,
                fold_width: graph.fold_width,
                fold_shift: graph.fold_shift,
                fold_scale: graph.fold_scale,
                rib_spacing,
                rib_strength,
                width,
                mirrored: graph.mirrored,
                vertical: graph.orientation == SolenoidOrientation::Vertical,
                front: inks[0],
                rear: inks[1],
                accent: inks[2],
            }),
        ));
    };
    if graph.carrier {
        tube(2, graph.phase + 0.31, 12, 1, 0.0, 1.8, [colors.carrier; 3]);
    }
    tube(
        3,
        graph.phase,
        graph.strands,
        graph.rib_spacing,
        graph.rib_strength,
        graph.width,
        [colors.front, colors.rear, colors.accent],
    );
    if graph.offset {
        tube(4, graph.phase + 0.66, 24, 1, 0.0, 2.0, [colors.offset; 3]);
    }
    if graph.markers {
        for column in 1..=4 {
            for row in 1..=3 {
                let x = plot.x + plot.width * column as f32 / 5.0;
                let y = plot.y + plot.height * row as f32 / 4.0;
                for (from, to) in [([x - 6.0, y], [x + 6.0, y]), ([x, y - 6.0], [x, y + 6.0])] {
                    output.push(item(
                        clip,
                        z + 5,
                        Primitive::Line {
                            from,
                            to,
                            color: colors.marker,
                            width: 1.0,
                        },
                    ));
                }
            }
        }
    }
    for callout in &graph.callouts {
        let width = callout.width.min(plot.width);
        let plate = ClipRect {
            x: plot.x + callout.position[0] * (plot.width - width),
            y: plot.y + callout.position[1] * (plot.height - 28.0),
            width,
            height: 28.0,
        };
        output.push(item(
            clip,
            z + 6,
            Primitive::RoundedRect {
                rect: plate,
                radius: 0.0,
                color: colors.callout_background,
            },
        ));
        output.push(item(
            clip,
            z + 7,
            Primitive::RoundedBorder {
                rect: plate,
                radius: 0.0,
                width: 1.0,
                color: colors.front,
            },
        ));
        output.push(item(
            clip,
            z + 8,
            Primitive::Text {
                origin: [plate.x + 6.0, plate.y + 6.0],
                text: callout.label.clone(),
                color: colors.front,
            },
        ));
    }
    if graph.crt_strength > 0.0 {
        output.push(item(
            clip,
            z + 9,
            crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::CrtOverlay {
                rect: plot,
                scanline_alpha: 0.10 * graph.crt_strength,
                vignette_alpha: 0.22 * graph.crt_strength,
                inner_radius: 0.68,
                center: [0.5, 0.5],
                radii: [0.58, 0.54],
            }),
        ));
    }
}
