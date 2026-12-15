use super::*;
use crate::EvaPreset;
use crate::connectors::{
    CONNECTORS_WALL_HEIGHT, CONNECTORS_WALL_WIDTH, ConnectorBar, ConnectorFrame,
    ConnectorLabelAlign, ConnectorLabelKind, ConnectorLabels, ConnectorVariant,
    ConnectorWiringPaint, EvaConnectors, connector_frame_with_padding, connector_order,
    connector_wiring,
};
use bbui_core::UiFocus;
use bbui_layout::UiLayoutResult;
use bbui_render::TextRenderStyle;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bbui_text::ui_default_text_font;
use bbui_widgets::actions::measured_text_width_with_font;
use bevy_text::{FontSource, FontWeight, Justify, LetterSpacing, LineBreak, LineHeight, TextFont};

fn wall_point(bar: &ConnectorBar, t: f32) -> [f32; 2] {
    let rise = if bar.slope < 0.0 {
        -bar.slope * (1.0 - t)
    } else {
        bar.slope * t
    };
    [bar.x + 78.0 * t, bar.band + 13.0 + rise]
}

struct WallPaint<'a> {
    output: &'a mut Vec<DrawItem>,
    clip: ClipRect,
    frame: ConnectorFrame,
    square_bars: bool,
}

impl WallPaint<'_> {
    fn point(&self, point: [f32; 2]) -> [f32; 2] {
        [
            self.frame.origin[0] + point[0] * self.frame.scale,
            self.frame.origin[1] + point[1] * self.frame.scale,
        ]
    }

    fn line(&mut self, z: i32, from: [f32; 2], to: [f32; 2], width: f32, color: Rgba) {
        self.output.push(item(
            self.clip,
            z,
            Primitive::Line {
                from: self.point(from),
                to: self.point(to),
                width: width * self.frame.scale,
                color,
            },
        ));
    }

    fn trace_line(&mut self, z: i32, from: [f32; 2], to: [f32; 2], width: f32, color: Rgba) {
        let start = self.point(from);
        let end = self.point(to);
        let third = [(end[0] - start[0]) / 3.0, (end[1] - start[1]) / 3.0];
        self.output.push(item(
            self.clip,
            z,
            Primitive::Bezier {
                points: [
                    start,
                    [start[0] + third[0], start[1] + third[1]],
                    [end[0] - third[0], end[1] - third[1]],
                    end,
                ],
                width: width * self.frame.scale,
                color,
            },
        ));
    }

    fn text(&mut self, z: i32, at: [f32; 2], text: &str, color: Rgba, size: f32) {
        self.output.push(item(
            self.clip,
            z,
            Primitive::TextWrapped {
                origin: self.point(at),
                text: text.to_owned(),
                color,
                max_width: 100.0 * self.frame.scale,
                wrap: false,
                style: Some(TextRenderStyle {
                    font: Some(ui_default_text_font(size * self.frame.scale)),
                    line_height: Some(LineHeight::RelativeToFont(1.0)),
                    letter_spacing: LetterSpacing::default(),
                    justify: Justify::Left,
                    line_break: LineBreak::NoWrap,
                    effect: None,
                    horizontal_scale: 1.0,
                    transform: None,
                }),
            },
        ));
    }

    fn segment(
        &mut self,
        z: i32,
        bar: &ConnectorBar,
        start: f32,
        end: f32,
        colors: [Rgba; 2],
        height: f32,
    ) {
        let p0 = wall_point(bar, start);
        let p1 = wall_point(bar, end);
        if self.square_bars {
            self.output.push(item(
                self.clip,
                z,
                Primitive::SlantedBar {
                    start: self.point(p0),
                    end: self.point(p1),
                    height: height * self.frame.scale,
                    start_color: colors[0],
                    end_color: colors[1],
                },
            ));
            return;
        }
        let interpolate = |t: f32| [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t];
        self.output.push(item(
            self.clip,
            z,
            Primitive::BezierGradient {
                points: [
                    self.point(p0),
                    self.point(interpolate(1.0 / 3.0)),
                    self.point(interpolate(2.0 / 3.0)),
                    self.point(p1),
                ],
                width: height * self.frame.scale,
                start_color: colors[0],
                end_color: colors[1],
            },
        ));
    }
}

pub(crate) fn paint_eva_connector_wiring(paint: &mut PaintEntityContext<'_>) {
    let Some(layer) = paint
        .world
        .get::<ConnectorWiringPaint>(paint.entity)
        .cloned()
    else {
        return;
    };
    let rect = ClipRect::from(paint.rect);
    let Some(frame) = connector_frame_with_padding(
        [rect.x, rect.y, rect.width, rect.height],
        layer.style.viewport_padding,
    ) else {
        return;
    };
    let clip = paint.clip;
    let z = paint.z;
    let scale = frame.scale;
    let colors = layer.colors;
    let fui = layer.preset != EvaPreset::Original;
    let mut space = WallPaint {
        output: &mut *paint.output,
        clip,
        frame,
        square_bars: false,
    };
    let wiring = connector_wiring();
    if layer.traces && layer.style.trace_width > 0.0 {
        let trace = Rgba(
            colors.traces.0,
            colors.traces.1,
            colors.traces.2,
            colors.traces.3 * if fui { 0.45 } else { 1.0 },
        );
        for path in &wiring.traces {
            for segment in path.windows(2) {
                space.trace_line(
                    z + 1,
                    segment[0],
                    segment[1],
                    if fui { 1.0 } else { 1.4 } * layer.style.trace_width / scale,
                    trace,
                );
            }
        }
        let node_color = if fui {
            colors.severed_core.with_alpha(0.7)
        } else {
            colors.traces
        };
        for node in &wiring.nodes {
            let position = space.point(*node);
            space.output.push(item(
                clip,
                z + 2,
                Primitive::RoundedRect {
                    rect: ClipRect {
                        x: position[0] - 2.5 * scale,
                        y: position[1] - 2.5 * scale,
                        width: 5.0 * scale,
                        height: 5.0 * scale,
                    },
                    radius: 0.0,
                    color: node_color,
                },
            ));
        }
    }
    if layer.absolute_lines && layer.style.trace_width > 0.0 {
        let red_trace = if fui {
            colors.severed_edge
        } else {
            colors.severed[0]
        };
        let color = red_trace.with_alpha(red_trace.3 * if fui { 0.8 } else { 1.0 });
        for path in &wiring.absolute_traces {
            for segment in path.windows(2) {
                space.trace_line(
                    z + 2,
                    segment[0],
                    segment[1],
                    if fui { 1.0 } else { 4.0 } * layer.style.trace_width / scale,
                    color,
                );
            }
        }
    }
    for label in &wiring.labels {
        if layer.labels == ConnectorLabels::None
            || (label.absolute && (!layer.absolute_lines || layer.labels != ConnectorLabels::All))
            || (layer.labels == ConnectorLabels::Codes
                && !matches!(
                    label.kind,
                    ConnectorLabelKind::Code | ConnectorLabelKind::Number
                ))
        {
            continue;
        }
        let size = if fui {
            match label.kind {
                ConnectorLabelKind::Number => 11.5,
                ConnectorLabelKind::Note => 6.0,
                _ => 7.2,
            }
        } else {
            match label.kind {
                ConnectorLabelKind::Number => 25.0,
                ConnectorLabelKind::Note => 9.5,
                ConnectorLabelKind::Caption => 13.5,
                _ => 13.0,
            }
        } * scale
            * layer.style.label_scale
            * layer.font_scale;
        let spacing = if fui {
            0.03
        } else {
            match label.kind {
                ConnectorLabelKind::Number => -0.02,
                ConnectorLabelKind::Note => 0.02,
                ConnectorLabelKind::Caption => 0.03,
                _ => 0.01,
            }
        } * size;
        let font = TextFont {
            font: FontSource::list([
                FontSource::Family(layer.font.family.clone().into()),
                FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
            ]),
            weight: FontWeight(if label.kind == ConnectorLabelKind::Number {
                500
            } else {
                layer.font.weight
            }),
            ..TextFont::from_font_size(size)
        };
        let letter_spacing = LetterSpacing::Px(spacing);
        let measured = measured_text_width_with_font(
            paint.world,
            None,
            &label.text,
            &font,
            letter_spacing,
            size,
        );
        let mut origin = space.point(label.at);
        origin[0] -= measured
            * match label.align {
                ConnectorLabelAlign::Left => 0.0,
                ConnectorLabelAlign::Right => 1.0,
                ConnectorLabelAlign::Center => 0.5,
            };
        let vertical = label.kind == ConnectorLabelKind::Vertical;
        if !vertical {
            origin[1] -= size * 0.5;
        }
        let max_width = if vertical {
            measured.max(1.0)
        } else {
            220.0 * scale
        };
        let style = TextRenderStyle {
            font: Some(font),
            line_height: Some(LineHeight::RelativeToFont(1.0)),
            letter_spacing,
            justify: Justify::Left,
            line_break: LineBreak::NoWrap,
            effect: None,
            horizontal_scale: 1.0,
            transform: None,
        };
        let style = if vertical {
            style.rotated_from_top_left(std::f32::consts::FRAC_PI_2, max_width, size)
        } else {
            style
        };
        space.output.push(item(
            clip,
            z + 5,
            Primitive::TextWrapped {
                origin,
                text: label.text.clone(),
                color: if fui && label.kind == ConnectorLabelKind::Number {
                    layer.number_color
                } else {
                    colors.text
                },
                max_width,
                wrap: false,
                style: Some(style),
            },
        ));
    }
}

pub(crate) fn paint_eva_connectors(paint: &mut PaintEntityContext<'_>) {
    let Some(wall) = paint.world.get::<EvaConnectors>(paint.entity) else {
        return;
    };
    if wall.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if rect.width < 300.0 || rect.height < 160.0 {
        return;
    }
    let clip = paint.clip;
    let z = paint.z;
    let colors = wall.colors;
    let focused = paint
        .world
        .get_resource::<UiFocus>()
        .and_then(|focus| {
            paint
                .world
                .get::<UiLayoutResult>(paint.entity)
                .and_then(|layout| focus.state(layout.window))
        })
        .is_some_and(|state| state.focused == Some(paint.entity));
    let Some(frame) = connector_frame_with_padding(
        [rect.x, rect.y, rect.width, rect.height],
        wall.style.viewport_padding,
    ) else {
        return;
    };
    let scale = frame.scale;
    let origin = frame.origin;
    let reduced_motion = paint
        .world
        .get_resource::<bbui_style::UiReducedMotion>()
        .is_some_and(|state| state.0);
    let mut space = WallPaint {
        output: &mut *paint.output,
        clip,
        frame,
        square_bars: wall.theme.preset == EvaPreset::Original,
    };
    space.output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect,
            radius: wall.theme.corner_radius,
            color: colors.background,
        },
    ));
    for (index, bar) in connector_order().iter().enumerate() {
        let sample = wall.link_sample(index, bar, reduced_motion);
        let gradient = if sample.seated_color {
            colors.seated
        } else {
            colors.severed
        };
        let height = (if space.square_bars { 26.0 } else { 8.3 }) * wall.style.bar_thickness;
        let edge = if sample.seated_color {
            colors.seated_edge
        } else {
            colors.severed_edge
        };
        let glow = wall
            .style
            .seated_glow
            .max(wall.theme.glow_strength)
            .clamp(0.0, 1.0);
        if sample.seated_color && glow > 0.0 {
            space.segment(
                z + 1,
                bar,
                0.0,
                1.0,
                [
                    colors.seated[0].with_alpha(0.16 * glow),
                    colors.seated[1].with_alpha(0.16 * glow),
                ],
                height + 10.0 * glow,
            );
        }
        if focused && index == wall.focused_index {
            space.segment(z + 5, bar, 0.0, 1.0, [colors.text; 2], height + 4.0);
        }
        match wall.variant {
            ConnectorVariant::Slab => {
                if edge.3 > 0.0 && wall.theme.border_width > 0.0 {
                    space.segment(
                        z + 2,
                        bar,
                        0.0,
                        1.0,
                        [edge; 2],
                        height + 2.0 * wall.theme.border_width,
                    );
                }
                space.segment(z + 3, bar, 0.0, 1.0, gradient, height);
                if !sample.seated_color && colors.severed_core.3 > 0.0 {
                    space.segment(
                        z + 4,
                        bar,
                        0.24,
                        0.76,
                        [colors.severed_core; 2],
                        height * 0.31,
                    );
                }
            }
            ConnectorVariant::Coupling => {
                let gap = 0.07 * (1.0 - sample.join);
                let plug_end = 0.51 - gap;
                let socket_start = 0.53 + gap;
                if edge.3 > 0.0 && wall.theme.border_width > 0.0 {
                    space.segment(
                        z + 2,
                        bar,
                        0.0,
                        plug_end,
                        [edge; 2],
                        height + 2.0 * wall.theme.border_width,
                    );
                    space.segment(
                        z + 3,
                        bar,
                        socket_start,
                        1.0,
                        [edge; 2],
                        height + 2.0 * wall.theme.border_width,
                    );
                }
                space.segment(z + 3, bar, 0.0, plug_end, gradient, height);
                space.segment(
                    z + 3,
                    bar,
                    plug_end,
                    plug_end + 0.09,
                    gradient,
                    height * 0.32,
                );
                space.segment(z + 4, bar, socket_start, 1.0, gradient, height);
                if !sample.seated_color && colors.severed_core.3 > 0.0 {
                    space.segment(
                        z + 5,
                        bar,
                        0.24,
                        plug_end.min(0.5),
                        [colors.severed_core; 2],
                        height * 0.31,
                    );
                    space.segment(
                        z + 5,
                        bar,
                        socket_start.max(0.53),
                        0.76,
                        [colors.severed_core; 2],
                        height * 0.31,
                    );
                }
                if sample.latch_opacity > 0.001 {
                    let joint = wall_point(bar, 0.515);
                    space.line(
                        z + 6,
                        [joint[0], joint[1] - height * 0.68],
                        [joint[0], joint[1] + height * 0.68],
                        2.8,
                        Rgba(1.0, 1.0, 1.0, sample.latch_opacity),
                    );
                }
            }
        }
        let pad = wall_point(bar, if space.square_bars { 0.0 } else { 0.5 });
        let pad_size = if space.square_bars {
            [14.5, 12.5]
        } else {
            [11.0, 11.0]
        };
        let pad_offset = if space.square_bars {
            [-1.0, -20.2]
        } else {
            [-5.5, -5.5]
        };
        space.output.push(item(
            clip,
            z + 4,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: origin[0] + (pad[0] + pad_offset[0]) * scale,
                    y: origin[1] + (pad[1] + pad_offset[1]) * scale,
                    width: pad_size[0] * scale,
                    height: pad_size[1] * scale,
                },
                radius: if space.square_bars { 0.0 } else { 5.5 * scale },
                color: if space.square_bars {
                    colors.contact
                } else {
                    edge
                },
            },
        ));
    }
    if wall.border_line {
        let plate = ClipRect {
            x: origin[0] + 238.0 * scale,
            y: origin[1] + 240.0 * scale,
            width: 112.0 * scale,
            height: 31.0 * scale,
        };
        space.output.push(item(
            clip,
            z + 6,
            Primitive::RoundedRect {
                rect: plate,
                radius: 0.0,
                color: colors.plate,
            },
        ));
        if wall.labels == ConnectorLabels::All {
            space.text(
                z + 7,
                [246.0, 250.0],
                "BORDER-LINE",
                colors.background,
                11.0 * wall.theme.font_scale * wall.style.label_scale,
            );
        }
    }
    if wall.labels == ConnectorLabels::All {
        space.text(
            z + 6,
            [12.0, 492.0],
            &format!("SEATED  {:02} / 95", wall.seating.count()),
            colors.text,
            14.0 * wall.theme.font_scale * wall.style.label_scale,
        );
    }
    if let Some(progress) = wall.sweep_front {
        let x = progress * CONNECTORS_WALL_WIDTH;
        let color = Rgba(colors.contact.0, colors.contact.1, colors.contact.2, 0.45);
        space.line(z + 8, [x, 0.0], [x, CONNECTORS_WALL_HEIGHT], 1.5, color);
    }
}
