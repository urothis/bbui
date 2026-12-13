use super::*;
use crate::eva::solenoid::EvaSolenoidGraph;

pub(super) fn paint_eva_solenoid(paint: &mut PaintEntityContext<'_>) {
    let Some(graph) = paint.world.get::<EvaSolenoidGraph>(paint.entity) else {
        return;
    };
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
    output.push(item(
        clip,
        z + 2,
        Primitive::SolenoidGraph {
            rect: plot,
            phase: graph.phase,
            turns: graph.turns,
            strands: graph.strands,
            radius: graph.radius,
            bend_center: graph.bend_center,
            bend_width: graph.bend_width,
            bend_strength: graph.bend_strength,
            bend_radius: graph.bend_radius,
            end_taper: graph.end_taper,
            end_offset: graph.end_offset,
            body_opacity: graph.body_opacity,
            mirrored: graph.mirrored,
            vertical: graph.orientation == crate::eva::solenoid::SolenoidOrientation::Vertical,
            handedness: graph.handedness.sign(),
            front: colors.front,
            rear: colors.rear,
            accent: colors.accent,
        },
    ));
    if graph.markers {
        for column in 1..=4 {
            for row in 1..=3 {
                let x = plot.x + plot.width * column as f32 / 5.0;
                let y = plot.y + plot.height * row as f32 / 4.0;
                for (from, to) in [([x - 6.0, y], [x + 6.0, y]), ([x, y - 6.0], [x, y + 6.0])] {
                    output.push(item(
                        clip,
                        z + 3,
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
            z + 4,
            Primitive::RoundedRect {
                rect: plate,
                radius: 0.0,
                color: colors.callout_background,
            },
        ));
        output.push(item(
            clip,
            z + 5,
            Primitive::RoundedBorder {
                rect: plate,
                radius: 0.0,
                width: 1.0,
                color: colors.front,
            },
        ));
        output.push(item(
            clip,
            z + 6,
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
            z + 7,
            Primitive::CrtOverlay {
                rect: plot,
                scanline_alpha: 0.10 * graph.crt_strength,
                vignette_alpha: 0.22 * graph.crt_strength,
                inner_radius: 0.68,
                center: [0.5, 0.5],
                radii: [0.58, 0.54],
            },
        ));
    }
}
