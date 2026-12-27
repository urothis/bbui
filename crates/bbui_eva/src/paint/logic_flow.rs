use super::*;
use crate::flow::{EvaLogicFlow, FLOW_LISTING_LINE, FlowBasePaint, FlowEndpoint, FlowNode};
use crate::{EvaFontRole, EvaPreset};
use bbui_render::TextRenderStyle;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bevy_text::{FontSource, FontWeight, Justify, LetterSpacing, LineBreak, LineHeight, TextFont};

#[derive(Clone, Copy)]
pub(crate) struct FlowFrame {
    pub rect: ClipRect,
    pub pan: [f32; 2],
    pub zoom: f32,
}
impl FlowFrame {
    pub fn point(self, point: [f32; 2]) -> [f32; 2] {
        [
            self.rect.x + self.rect.width * 0.5 + self.pan[0] + point[0] * self.zoom,
            self.rect.y + flow_top_inset(self.rect.height) + self.pan[1] + point[1] * self.zoom,
        ]
    }
    pub fn inverse(self, point: [f32; 2]) -> [f32; 2] {
        [
            (point[0] - self.rect.x - self.rect.width * 0.5 - self.pan[0]) / self.zoom,
            (point[1] - self.rect.y - flow_top_inset(self.rect.height) - self.pan[1]) / self.zoom,
        ]
    }
    pub fn box_at(self, position: [f32; 2], size: [f32; 2]) -> ClipRect {
        let p = self.point(position);
        ClipRect {
            x: p[0],
            y: p[1],
            width: size[0] * self.zoom,
            height: size[1] * self.zoom,
        }
    }
}
pub(crate) fn flow_top_inset(height: f32) -> f32 {
    (height * 0.075).min(42.0)
}
pub(crate) fn flow_frame(flow: &EvaLogicFlow, rect: ClipRect) -> FlowFrame {
    let mut frame = FlowFrame {
        rect,
        pan: flow.pan,
        zoom: flow.zoom,
    };
    if !flow.fit_view || flow.pan != [0.0, 0.0] || flow.zoom != 1.0 {
        return frame;
    }
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for node in flow.graph.nodes() {
        let p = flow_node_position(flow, node);
        let size = flow_node_size(flow, node);
        for axis in 0..2 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis] + size[axis]);
        }
    }
    if !min[0].is_finite() {
        return frame;
    }
    if flow.phone_fit && rect.width <= 600.0 {
        frame.pan = [24.0 - rect.width * 0.5 - min[0], 15.0 - min[1]];
    } else {
        let span = [(max[0] - min[0]).max(1.0), (max[1] - min[1]).max(1.0)];
        let top_inset = flow_top_inset(rect.height);
        frame.zoom = ((rect.width - 48.0) / span[0])
            .min((rect.height - 2.0 * top_inset) / span[1])
            .clamp(0.25, 4.0);
        frame.pan = [
            -(min[0] + max[0]) * 0.5 * frame.zoom,
            rect.height * 0.5 - top_inset - (min[1] + max[1]) * 0.5 * frame.zoom,
        ];
    }
    frame
}
pub(crate) fn flow_node_position(flow: &EvaLogicFlow, node: &FlowNode) -> [f32; 2] {
    flow.positions
        .get(node.id())
        .copied()
        .unwrap_or_else(|| node.position())
}

pub(crate) fn flow_node_size(flow: &EvaLogicFlow, node: &FlowNode) -> [f32; 2] {
    let mut size = node.size();
    if let FlowNode::Stack(stack) = node
        && let Some(banner) = &stack.banner
    {
        let banner_height = 16.0
            + banner.text.chars().count() as f32 * 74.0
            + if banner.sub.is_empty() {
                0.0
            } else {
                10.0 + banner.sub.len() as f32 * 15.0
            };
        size[1] += banner_height * (flow.style.banner_scale - 1.0);
    }
    size
}
pub(crate) fn flow_element_rect(
    flow: &EvaLogicFlow,
    frame: FlowFrame,
    id: &str,
) -> Option<ClipRect> {
    let (node_at, row) = flow.graph.element(id)?;
    let node = flow.graph.nodes().get(node_at)?;
    let pos = flow_node_position(flow, node);
    match node {
        FlowNode::Stack(stack) => Some(frame.box_at(
            [
                pos[0] + stack.gutter() + 1.5,
                pos[1] + stack.body_y() + row as f32 * stack.pitch(),
            ],
            [stack.cell_width(), stack.pitch() - stack.gap()],
        )),
        FlowNode::Listing(listing) => Some(frame.box_at(
            [
                pos[0] + listing.side_width,
                pos[1] + listing.body_y() + 4.0 + row as f32 * FLOW_LISTING_LINE,
            ],
            [listing.width, FLOW_LISTING_LINE],
        )),
    }
}
fn endpoint_point(
    flow: &EvaLogicFlow,
    frame: FlowFrame,
    endpoint: &FlowEndpoint,
    left: bool,
) -> Option<[f32; 2]> {
    let rect = flow_element_rect(flow, frame, &endpoint.cell)?;
    Some([
        if left { rect.x } else { rect.x + rect.width },
        rect.y + rect.height * 0.5,
    ])
}

struct FlowPaint<'a> {
    out: &'a mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    frame: FlowFrame,
    style: crate::flow::FlowStyle,
    border_width: f32,
    font_scale: f32,
    font: bbui_text::UiFontFace,
}
impl FlowPaint<'_> {
    fn rect(&mut self, level: i32, rect: ClipRect, color: Rgba, radius: f32) {
        self.out.push(item(
            self.clip,
            self.z + level,
            Primitive::RoundedRect {
                rect,
                radius: radius * self.frame.zoom,
                color,
            },
        ));
    }
    fn fill(&mut self, level: i32, rect: ClipRect, color: Rgba, gradient: Option<[Rgba; 2]>) {
        if let Some(colors) = gradient {
            self.out.push(item(
                self.clip,
                self.z + level,
                Primitive::LinearGradient {
                    rect,
                    stops: vec![(0.0, colors[0]), (1.0, colors[1])],
                },
            ));
        } else {
            self.rect(level, rect, color, 0.0);
        }
    }
    fn line(&mut self, level: i32, from: [f32; 2], to: [f32; 2], width: f32, color: Rgba) {
        let factor = match level {
            2 => self.style.link_width,
            4 | 6 => self.style.frame_width * self.border_width,
            _ => 1.0,
        };
        if factor == 0.0 {
            return;
        }
        self.out.push(item(
            self.clip,
            self.z + level,
            Primitive::Line {
                from,
                to,
                width: if level == 1 {
                    width * factor * self.frame.zoom
                } else {
                    (width * factor * self.frame.zoom).max(0.75)
                },
                color,
            },
        ));
    }
    fn link(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        width: f32,
        color: Rgba,
        gradient: Option<[Rgba; 2]>,
    ) {
        if self.style.link_width == 0.0 {
            return;
        }
        let Some(colors) = gradient else {
            self.line(2, from, to, width, color);
            return;
        };
        let delta = [to[0] - from[0], to[1] - from[1]];
        self.out.push(item(
            self.clip,
            self.z + 2,
            Primitive::BezierGradient {
                points: [
                    from,
                    [from[0] + delta[0] / 3.0, from[1] + delta[1] / 3.0],
                    [to[0] - delta[0] / 3.0, to[1] - delta[1] / 3.0],
                    to,
                ],
                width: (width * self.style.link_width * self.frame.zoom).max(0.75),
                start_color: colors[0],
                end_color: colors[1],
            },
        ));
    }
    fn text(
        &mut self,
        level: i32,
        point: [f32; 2],
        text: &str,
        color: Rgba,
        size: f32,
        max_width: f32,
    ) {
        self.out.push(item(
            self.clip,
            self.z + level,
            Primitive::TextWrapped {
                origin: point,
                text: text.to_owned(),
                color,
                max_width: max_width * self.frame.zoom,
                wrap: false,
                style: Some(TextRenderStyle {
                    font: Some(TextFont {
                        font: FontSource::list([
                            FontSource::Family(self.font.family.clone().into()),
                            FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
                        ]),
                        weight: FontWeight(self.font.weight),
                        ..TextFont::from_font_size(
                            size * self.frame.zoom * self.font_scale * self.style.text_scale,
                        )
                    }),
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
}

pub(crate) fn paint_eva_logic_flow_base(paint: &mut PaintEntityContext<'_>) {
    let Some(base) = paint.world.get::<FlowBasePaint>(paint.entity) else {
        return;
    };
    let flow = &base.0;
    if flow.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if rect.width < 240.0 || rect.height < 180.0 {
        return;
    }
    let frame = flow_frame(flow, rect);
    let colors = flow.colors;
    let reduced_motion = paint
        .world
        .get_resource::<bbui_style::UiReducedMotion>()
        .is_some_and(|setting| setting.0);
    let has_strikes = !reduced_motion && !flow.strike_motion_ms.is_empty();
    let mut ctx = FlowPaint {
        out: &mut *paint.output,
        clip: paint.clip,
        z: paint.z,
        frame,
        style: flow.style,
        border_width: flow.theme.border_width,
        font_scale: flow.theme.font_scale,
        font: flow
            .theme
            .typography
            .face(EvaFontRole::TypewriterBold)
            .clone(),
    };
    ctx.rect(0, rect, colors.background, flow.theme.corner_radius);
    if flow.theme.preset == EvaPreset::Original && flow.style.field_strength > 0.0 {
        ctx.out.push(item(
            ctx.clip,
            ctx.z + 1,
            crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::RadialOverlay {
                rect,
                color: Rgba(
                    colors.cell.0 * 0.35,
                    colors.cell.1 * 0.35,
                    colors.cell.2 * 0.35,
                    (0.07 * flow.style.field_strength).min(1.0),
                ),
                center: [0.45, 0.45],
                radii: [0.8, 0.7],
                fade_at: 0.7,
            }),
        ));
    }
    for link in flow.graph.links() {
        let Some(from) = endpoint_point(flow, frame, &link.from, link.from_left) else {
            continue;
        };
        let Some(to) = endpoint_point(flow, frame, &link.to, !link.to_right) else {
            continue;
        };
        let active = flow.edge_breach.active(
            flow.is_breached(&link.from.cell),
            flow.is_breached(&link.to.cell),
        );
        let color = if active { colors.breached } else { colors.link };
        let gradient = if active {
            colors.breached_link_gradient
        } else {
            colors.link_gradient
        };
        let width = if flow.theme.preset == EvaPreset::Original {
            if active {
                [4.0, 5.0, 6.5]
            } else {
                [1.4, 2.4, 3.6]
            }
        } else if active {
            [1.2, 1.5, 1.8]
        } else {
            [0.8, 1.0, 1.3]
        }[link.weight as usize - 1];
        let glow = flow
            .style
            .link_glow
            .max(flow.theme.glow_strength)
            .clamp(0.0, 1.0);
        if link.double {
            let dx = to[0] - from[0];
            let dy = to[1] - from[1];
            let length = dx.hypot(dy).max(1.0);
            let offset = [
                -dy / length * 3.2 * flow.zoom,
                dx / length * 3.2 * flow.zoom,
            ];
            for sign in [-1.0, 1.0] {
                let start = [from[0] + sign * offset[0], from[1] + sign * offset[1]];
                let end = [to[0] + sign * offset[0], to[1] + sign * offset[1]];
                if glow > 0.0 && flow.style.link_width > 0.0 {
                    ctx.line(
                        1,
                        start,
                        end,
                        width * flow.style.link_width + 6.0 * glow,
                        color.with_alpha(0.13 * glow),
                    );
                }
                ctx.link(start, end, width, color, gradient);
            }
        } else {
            if glow > 0.0 && flow.style.link_width > 0.0 {
                ctx.line(
                    1,
                    from,
                    to,
                    width * flow.style.link_width + 6.0 * glow,
                    color.with_alpha(0.13 * glow),
                );
            }
            ctx.link(from, to, width, color, gradient);
        }
    }
    for node in flow.graph.nodes() {
        let pos = flow_node_position(flow, node);
        let size = flow_node_size(flow, node);
        let bounds = frame.box_at(pos, size);
        if bounds.x + bounds.width < rect.x
            || bounds.x > rect.x + rect.width
            || bounds.y + bounds.height < rect.y
            || bounds.y > rect.y + rect.height
        {
            continue;
        }
        let selected = flow.selected.as_deref() == Some(node.id());
        match node {
            FlowNode::Stack(stack) => {
                let flash_frame = has_strikes
                    && stack.cells.iter().any(|cell| {
                        flow.strike_motion_ms
                            .get(&cell.id)
                            .is_some_and(|elapsed| *elapsed < 100)
                    });
                let strike = Rgba::new(1.0, 1.0, 1.0, 1.0);
                let body_y = pos[1] + stack.body_y();
                let body_height = stack.body_height();
                let gutter = stack.gutter();
                let cell_width = stack.cell_width();
                let gutter_box = frame.box_at([pos[0], body_y - 2.0], [gutter, body_height + 2.0]);
                let column_box = frame.box_at(
                    [pos[0] + gutter - 1.5, body_y - 2.0],
                    [cell_width + 4.5, body_height + 2.0],
                );
                for (index, box_rect) in [gutter_box, column_box].into_iter().enumerate() {
                    let a = [box_rect.x, box_rect.y];
                    let b = [box_rect.x + box_rect.width, box_rect.y + box_rect.height];
                    let width = if selected { 2.0 } else { 1.5 };
                    for (from, to) in [
                        ([a[0], a[1]], [b[0], a[1]]),
                        ([b[0], a[1]], b),
                        (b, [a[0], b[1]]),
                        ([a[0], b[1]], a),
                    ] {
                        ctx.line(
                            4,
                            from,
                            to,
                            width,
                            if index == 1 && flash_frame {
                                strike
                            } else {
                                colors.border
                            },
                        );
                    }
                }
                for (row, cell) in stack.cells.iter().enumerate() {
                    let at = [pos[0] + gutter + 1.5, body_y + row as f32 * stack.pitch()];
                    let cell_rect = frame.box_at(at, [cell_width, stack.pitch() - stack.gap()]);
                    let breached = flow.is_breached(&cell.id);
                    let flash_cell = has_strikes
                        && flow
                            .strike_motion_ms
                            .get(&cell.id)
                            .is_some_and(|elapsed| *elapsed < 50);
                    let color = if flash_cell {
                        strike
                    } else if breached {
                        colors.breached
                    } else {
                        colors.cell
                    };
                    ctx.fill(
                        5,
                        cell_rect,
                        color,
                        if flash_cell {
                            None
                        } else if breached {
                            colors.breached_gradient
                        } else {
                            colors.cell_gradient
                        },
                    );
                    if !cell.label.is_empty() {
                        ctx.text(
                            6,
                            [
                                cell_rect.x + cell_rect.width + 8.0 * flow.zoom,
                                cell_rect.y + 2.0 * flow.zoom,
                            ],
                            &cell.label,
                            color,
                            if stack.large { 10.0 } else { 9.5 },
                            60.0,
                        );
                    }
                    if let Some(tag) = stack.tags.iter().find(|tag| tag.at == row) {
                        let tag_rect = frame.box_at(
                            [pos[0] + 3.0, body_y + row as f32 * stack.pitch()],
                            [gutter - 6.0, stack.pitch() - 2.0],
                        );
                        ctx.rect(5, tag_rect, colors.background, 0.0);
                        for (from, to) in [
                            (
                                [tag_rect.x, tag_rect.y],
                                [tag_rect.x + tag_rect.width, tag_rect.y],
                            ),
                            (
                                [tag_rect.x + tag_rect.width, tag_rect.y],
                                [tag_rect.x + tag_rect.width, tag_rect.y + tag_rect.height],
                            ),
                            (
                                [tag_rect.x + tag_rect.width, tag_rect.y + tag_rect.height],
                                [tag_rect.x, tag_rect.y + tag_rect.height],
                            ),
                            (
                                [tag_rect.x, tag_rect.y + tag_rect.height],
                                [tag_rect.x, tag_rect.y],
                            ),
                        ] {
                            ctx.line(6, from, to, 1.25, colors.border);
                        }
                        ctx.text(
                            7,
                            [tag_rect.x + 3.0 * flow.zoom, tag_rect.y + 1.0 * flow.zoom],
                            &tag.label,
                            colors.cell,
                            9.0,
                            gutter - 8.0,
                        );
                    }
                }
                let name_y = if stack.name_top {
                    pos[1]
                } else {
                    body_y + body_height + 10.0
                };
                if !stack.name.is_empty() {
                    let name_at = frame.point([pos[0] + gutter * 0.5, name_y]);
                    ctx.text(
                        6,
                        name_at,
                        &stack.name,
                        colors.cell,
                        22.0,
                        gutter + cell_width + 40.0,
                    );
                }
                if let Some(banner) = &stack.banner {
                    let banner_y = if stack.name_top {
                        body_y + body_height + 16.0
                    } else {
                        name_y + if stack.name.is_empty() { 16.0 } else { 38.0 }
                    };
                    let banner_scale = flow.style.banner_scale;
                    for (index, ch) in banner.text.chars().enumerate() {
                        let point =
                            frame.point([pos[0], banner_y + index as f32 * 74.0 * banner_scale]);
                        ctx.text(
                            6,
                            point,
                            &ch.to_string(),
                            colors.cell,
                            76.0 * banner_scale,
                            90.0,
                        );
                    }
                    for (row, line) in banner.sub.iter().enumerate() {
                        let sub_at = frame.point([
                            pos[0],
                            banner_y
                                + banner.text.chars().count() as f32 * 74.0 * banner_scale
                                + 10.0 * banner_scale
                                + row as f32 * 15.0 * banner_scale,
                        ]);
                        ctx.text(6, sub_at, line, colors.muted, 11.0 * banner_scale, 130.0);
                    }
                }
            }
            FlowNode::Listing(listing) => {
                let body_y = pos[1] + listing.body_y();
                let box_rect = frame.box_at(
                    [pos[0] + listing.side_width, body_y + 4.0],
                    [
                        listing.width,
                        listing.lines.len() as f32 * FLOW_LISTING_LINE + 10.0,
                    ],
                );
                ctx.rect(3, box_rect, colors.background, 0.0);
                let listing_breached = listing.fixed_breach
                    || listing.ports.iter().any(|port| flow.is_breached(&port.id));
                let frame_flash = !reduced_motion
                    && listing_breached
                    && flow
                        .listing_motion_ms
                        .get(&listing.id)
                        .is_some_and(|elapsed| *elapsed < 100);
                let border = if frame_flash {
                    Rgba::new(1.0, 1.0, 1.0, 1.0)
                } else if selected || listing_breached {
                    colors.breached
                } else {
                    colors.border
                };
                let a = [box_rect.x, box_rect.y];
                let b = [box_rect.x + box_rect.width, box_rect.y + box_rect.height];
                for (from, to) in [
                    ([a[0], a[1]], [b[0], a[1]]),
                    ([b[0], a[1]], b),
                    (b, [a[0], b[1]]),
                    ([a[0], b[1]], a),
                ] {
                    ctx.line(4, from, to, if selected { 2.0 } else { 1.5 }, border);
                }
                if !listing.title.is_empty() {
                    let title = frame.point([pos[0] + listing.side_width + 18.0, pos[1]]);
                    ctx.text(6, title, &listing.title, colors.cell, 22.0, listing.width);
                }
                let motion = if listing_breached {
                    flow.listing_motion_ms
                        .get(&listing.id)
                        .map(|elapsed| listing.motion_sample(*elapsed, reduced_motion))
                } else {
                    None
                };
                let scroll_rows = motion.map_or(0, |motion| motion.scroll_rows);
                let line_clip = Rect::new(
                    box_rect.x + 2.0 * flow.zoom,
                    box_rect.y + 4.0 * flow.zoom,
                    (box_rect.width - 4.0 * flow.zoom).max(0.0),
                    listing.lines.len() as f32 * FLOW_LISTING_LINE * flow.zoom,
                );
                let parent_clip =
                    Rect::new(ctx.clip.x, ctx.clip.y, ctx.clip.width, ctx.clip.height);
                if let Some(clipped) = parent_clip.intersection(line_clip) {
                    let previous_clip = ctx.clip;
                    ctx.clip = ClipRect::from(clipped);
                    let lines = listing.lines.iter().chain(listing.roll_lines.iter().take(
                        if motion.is_some() {
                            listing.roll_lines.len()
                        } else {
                            0
                        },
                    ));
                    for (row, line) in lines.enumerate() {
                        let visible_row = row as isize - scroll_rows as isize;
                        if visible_row < 0 || visible_row >= listing.lines.len() as isize {
                            continue;
                        }
                        let color = if listing_breached
                            && motion.is_none_or(|motion| row < motion.fallen_rows)
                        {
                            colors.breached
                        } else {
                            colors.cell
                        };
                        let line_at = frame.point([
                            pos[0] + listing.side_width + 8.0,
                            body_y + 8.0 + visible_row as f32 * FLOW_LISTING_LINE,
                        ]);
                        ctx.text(6, line_at, line, color, 7.5, listing.width - 16.0);
                    }
                    if let Some(scan_y) = motion.and_then(|motion| motion.scan_y) {
                        let y = line_clip.y + scan_y * flow.zoom;
                        let from = [line_clip.x, y];
                        let to = [line_clip.x + line_clip.width, y];
                        let strike = flow.theme.palette.text;
                        ctx.line(7, from, to, 6.0, strike.with_alpha(0.28));
                        ctx.line(8, from, to, 2.0, strike);
                    }
                    ctx.clip = previous_clip;
                }
                for port in &listing.ports {
                    let port_at = frame.point([
                        pos[0] + listing.side_width - 1.0,
                        body_y + 8.0 + port.at as f32 * FLOW_LISTING_LINE,
                    ]);
                    ctx.rect(
                        7,
                        ClipRect {
                            x: port_at[0],
                            y: port_at[1],
                            width: 2.0 * flow.zoom,
                            height: 2.0 * flow.zoom,
                        },
                        if flow.is_breached(&port.id) {
                            colors.breached
                        } else {
                            colors.cell
                        },
                        0.0,
                    );
                }
                for section in &listing.sections {
                    let section_y = body_y + 4.0 + section.at as f32 * FLOW_LISTING_LINE;
                    let heading = frame.point([pos[0] + 12.0, section_y]);
                    ctx.text(
                        6,
                        heading,
                        &section.label,
                        colors.cell,
                        8.5,
                        listing.side_width - 18.0,
                    );
                    ctx.line(
                        6,
                        [heading[0], heading[1] + 9.0 * flow.zoom],
                        [
                            heading[0]
                                + (section.label.chars().count() as f32 * 4.5)
                                    .min(listing.side_width - 18.0)
                                    * flow.zoom,
                            heading[1] + 9.0 * flow.zoom,
                        ],
                        1.0,
                        colors.cell,
                    );
                    for (index, row) in section.rows.iter().enumerate() {
                        let at = frame.point([
                            pos[0] + 12.0,
                            section_y + (index + 1) as f32 * FLOW_LISTING_LINE,
                        ]);
                        ctx.text(6, at, row, colors.cell, 8.5, listing.side_width - 18.0);
                    }
                }
            }
        }
    }
    if flow.controls && flow.interactive {
        let base = [rect.x + rect.width - 40.0, rect.y + 12.0];
        for (row, label) in ["+", "−", "F"].into_iter().enumerate() {
            let box_rect = ClipRect {
                x: base[0],
                y: base[1] + row as f32 * 31.0,
                width: 28.0,
                height: 28.0,
            };
            ctx.rect(8, box_rect, colors.border, 0.0);
            ctx.text(
                9,
                [box_rect.x + 8.0, box_rect.y + 4.0],
                label,
                colors.background,
                16.0,
                24.0,
            );
        }
    }
}

/// Packet dots use a small overlay fragment, leaving graph text and geometry
/// retained while the host advances their positions.
pub(crate) fn paint_eva_logic_flow_packets(paint: &mut PaintEntityContext<'_>) {
    let Some(flow) = paint.world.get::<EvaLogicFlow>(paint.entity) else {
        return;
    };
    if flow.pulses.is_empty() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if rect.width < 240.0 || rect.height < 180.0 {
        return;
    }
    let frame = flow_frame(flow, rect);
    for (id, progress) in &flow.pulses {
        if !progress.is_finite() || !(0.0..=1.0).contains(progress) {
            continue;
        }
        let Some(link) = flow.graph.link(id) else {
            continue;
        };
        let Some(from) = endpoint_point(flow, frame, &link.from, link.from_left) else {
            continue;
        };
        let Some(to) = endpoint_point(flow, frame, &link.to, !link.to_right) else {
            continue;
        };
        let active = flow.edge_breach.active(
            flow.is_breached(&link.from.cell),
            flow.is_breached(&link.to.cell),
        );
        let x = from[0] + (to[0] - from[0]) * progress;
        let y = from[1] + (to[1] - from[1]) * progress;
        let radius = 4.0 * frame.zoom;
        paint.output.push(item(
            paint.clip,
            paint.z + 7,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: x - radius,
                    y: y - radius,
                    width: radius * 2.0,
                    height: radius * 2.0,
                },
                radius,
                color: if active {
                    flow.colors.breached
                } else {
                    flow.colors.cell
                },
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EvaPreset, EvaTheme,
        flow::{FlowCell, FlowGraph, FlowStack},
    };
    use bbui_style::ThemeKind;
    use std::sync::Arc;

    #[test]
    fn default_camera_fits_desktop_and_frames_leftmost_stack_on_phone() {
        let Ok(graph) = FlowGraph::new(
            vec![
                FlowNode::Stack(FlowStack::new(
                    "left",
                    "A",
                    [-500.0, 0.0],
                    vec![FlowCell::new("a0", "load")],
                )),
                FlowNode::Stack(FlowStack::new(
                    "right",
                    "B",
                    [500.0, 0.0],
                    vec![FlowCell::new("b0", "write")],
                )),
            ],
            vec![],
        ) else {
            panic!("valid fixture");
        };
        let flow = EvaLogicFlow::new(
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            Arc::new(graph),
        );
        let desktop = flow_frame(
            &flow,
            ClipRect {
                x: 0.0,
                y: 0.0,
                width: 1000.0,
                height: 500.0,
            },
        );
        let left = desktop.box_at([-500.0, 0.0], [136.0, 67.0]);
        let right = desktop.box_at([500.0, 0.0], [136.0, 67.0]);
        assert!(left.x >= 0.0 && right.x + right.width <= 1000.0);
        let phone = flow_frame(
            &flow,
            ClipRect {
                x: 0.0,
                y: 0.0,
                width: 400.0,
                height: 300.0,
            },
        );
        assert!((phone.box_at([-500.0, 0.0], [136.0, 67.0]).x - 24.0).abs() < 0.01);
    }

    #[test]
    fn compact_camera_uses_proportional_vertical_insets() {
        let cells = (0..8)
            .map(|row| FlowCell::new(format!("c{row}"), "op"))
            .collect();
        let graph = FlowGraph::new(
            vec![FlowNode::Stack(FlowStack::new(
                "stack",
                "SYS",
                [0.0, 0.0],
                cells,
            ))],
            vec![],
        )
        .expect("valid graph");
        let flow = EvaLogicFlow::new(
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            Arc::new(graph),
        );
        let frame = flow_frame(
            &flow,
            ClipRect {
                x: 0.0,
                y: 0.0,
                width: 1264.0,
                height: 220.0,
            },
        );
        assert!(
            frame.zoom > 1.0,
            "compact view must not inherit desktop-sized margins"
        );
        let point = frame.point([12.0, 32.0]);
        let inverse = frame.inverse(point);
        assert!((inverse[0] - 12.0).abs() < 0.01);
        assert!((inverse[1] - 32.0).abs() < 0.01);
    }
}
