use super::*;
use crate::{EvaFontRole, intrusion::EvaPartitionDisplay};
use bbui_render::{Primitive, TextRenderStyle};
use bbui_widgets::actions::{FittedText, paint_fitted_text, widget_paint_theme};
use bevy_text::{FontSource, FontWeight, Justify, LetterSpacing, LineBreak, LineHeight, TextFont};

fn block(out: &mut Vec<DrawItem>, clip: ClipRect, z: i32, rect: ClipRect, color: Rgba) {
    out.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect,
            radius: 0.0,
            color,
        },
    ));
}

fn outline(
    out: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    rect: ClipRect,
    color: Rgba,
    width: f32,
) {
    let x = rect.x;
    let y = rect.y;
    let r = rect.x + rect.width;
    let b = rect.y + rect.height;
    for (from, to) in [
        ([x, y], [r, y]),
        ([r, y], [r, b]),
        ([r, b], [x, b]),
        ([x, b], [x, y]),
    ] {
        out.push(item(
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
}

pub(crate) fn paint_eva_partition_display(paint: &mut PaintEntityContext<'_>) {
    let Some(view) = paint
        .world
        .get::<EvaPartitionDisplay>(paint.entity)
        .cloned()
    else {
        return;
    };
    let theme = widget_paint_theme(paint.world, paint.entity);
    let rect = ClipRect {
        x: paint.rect.x,
        y: paint.rect.y,
        width: paint.rect.width,
        height: paint.rect.height,
    };
    let clip = paint.clip;
    let z = paint.z;
    let c = &view.colors;
    let out = &mut *paint.output;
    block(out, clip, z, rect, c.field);

    let base_x = rect.x + rect.width * 0.225;
    let span = rect.width * 0.775;
    let gap = rect.width * 0.017;
    let band = (span - 4.0 * gap) / 5.0;
    for index in 0..5 {
        let x = base_x + index as f32 * (band + gap);
        let band_rect = ClipRect {
            x,
            y: rect.y,
            width: band,
            height: rect.height,
        };
        out.push(item(
            clip,
            z + 1,
            Primitive::LinearGradient {
                rect: band_rect,
                stops: vec![(0.0, c.strips[index][0]), (1.0, c.strips[index][1])],
            },
        ));
        if index < 4 {
            block(
                out,
                clip,
                z + 2,
                ClipRect {
                    x: x + band,
                    y: rect.y,
                    width: gap,
                    height: rect.height,
                },
                c.gutter,
            );
        }
        let label = ClipRect {
            x: x + band * 0.07,
            y: rect.y + rect.height * 0.12,
            width: band * 0.86,
            height: rect.height * 0.09,
        };
        outline(out, clip, z + 5, label, c.warning, 2.0);
        paint_fitted_text(
            paint.world,
            clip,
            z + 6,
            FittedText {
                text: &format!("PARTITION #{}", index + 1),
                origin: [label.x + 3.0, label.y + label.height * 0.23],
                width: label.width - 6.0,
                size: (rect.height * 0.036).min(28.0),
                color: c.warning,
                face: view.theme.typography.face(EvaFontRole::Action),
                centered: true,
                scale_x: 0.9,
                spacing: 0.0,
                outline: 0.0,
                wrap: false,
            },
            &theme,
            out,
        );
    }

    // A clipped stepped front makes the breach advance inside the partitions
    // without moving their geometry or labels.
    let travel = span * view.breach_progress;
    for (step, (start, end, y, height)) in [
        (0.0, 0.27, 0.46, 0.14),
        (0.13, 0.52, 0.52, 0.10),
        (0.39, 0.76, 0.48, 0.09),
        (0.67, 1.0, 0.54, 0.11),
    ]
    .into_iter()
    .enumerate()
    {
        let left = start * span;
        let right = (end * span).min(travel);
        if right <= left {
            continue;
        }
        block(
            out,
            clip,
            z + 3 + step as i32,
            ClipRect {
                x: base_x + left,
                y: rect.y + y * rect.height,
                width: right - left,
                height: height * rect.height,
            },
            c.breach,
        );
    }

    let box_x = rect.x + rect.width * 0.055;
    let label_rect = ClipRect {
        x: box_x,
        y: rect.y + rect.height * 0.24,
        width: rect.width * 0.08,
        height: rect.height * 0.64,
    };
    outline(out, clip, z + 5, label_rect, c.warning, 3.0);
    let face = view.theme.typography.face(EvaFontRole::Action);
    let size = rect.height * 0.043;
    let style = TextRenderStyle {
        font: Some(TextFont {
            font: FontSource::Family(face.family.clone().into()),
            weight: FontWeight(face.weight),
            ..TextFont::from_font_size(size)
        }),
        line_height: Some(LineHeight::RelativeToFont(1.0)),
        letter_spacing: LetterSpacing::Px(0.0),
        justify: Justify::Left,
        line_break: LineBreak::NoWrap,
        effect: None,
        horizontal_scale: 1.0,
        transform: None,
    }
    .rotated_from_top_left(std::f32::consts::FRAC_PI_2, label_rect.height - 12.0, size);
    out.push(item(
        clip,
        z + 6,
        Primitive::TextWrapped {
            origin: [label_rect.x + label_rect.width * 0.68, label_rect.y + 8.0],
            text: "UNIDENTIFIED INTRUDER".into(),
            color: c.warning,
            max_width: label_rect.height - 12.0,
            wrap: false,
            style: Some(style),
        },
    ));
    let headline = ClipRect {
        x: base_x + span * 0.19,
        y: rect.y + rect.height * 0.74,
        width: span * 0.77,
        height: rect.height * 0.16,
    };
    paint_fitted_text(
        paint.world,
        clip,
        z + 7,
        FittedText {
            text: &format!("SUBCOMPUTER #{}", view.subcomputer),
            origin: [headline.x, headline.y],
            width: headline.width,
            size: headline.height * 0.47,
            color: c.warning,
            face: view.theme.typography.face(EvaFontRole::Action),
            centered: false,
            scale_x: 0.9,
            spacing: 0.0,
            outline: 0.0,
            wrap: false,
        },
        &theme,
        out,
    );
    let alarm = ClipRect {
        x: headline.x,
        y: headline.y + headline.height * 0.44,
        width: headline.width,
        height: headline.height * 0.65,
    };
    outline(out, clip, z + 7, alarm, c.warning, 3.0);
    paint_fitted_text(
        paint.world,
        clip,
        z + 8,
        FittedText {
            text: "INTRUDER ALERT",
            origin: [alarm.x + 7.0, alarm.y + alarm.height * 0.08],
            width: alarm.width - 14.0,
            size: alarm.height * 0.9,
            color: c.warning,
            face: view.theme.typography.face(EvaFontRole::Action),
            centered: true,
            scale_x: 0.9,
            spacing: 0.0,
            outline: 0.0,
            wrap: false,
        },
        &theme,
        out,
    );
}
