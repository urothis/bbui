use super::*;
use crate::evangelion::flow::{EvangelionLogicFlow, FlowEndpoint, FlowNode};
use bevy_text::{Justify, LetterSpacing};

#[derive(Clone, Copy)]
pub(in crate::actions) struct FlowFrame {
    pub rect: ClipRect,
    pub pan: [f32; 2],
    pub zoom: f32,
}
impl FlowFrame {
    pub fn point(self, point: [f32; 2]) -> [f32; 2] {
        [
            self.rect.x + self.rect.width * 0.5 + self.pan[0] + point[0] * self.zoom,
            self.rect.y + 42.0 + self.pan[1] + point[1] * self.zoom,
        ]
    }
    pub fn inverse(self, point: [f32; 2]) -> [f32; 2] {
        [
            (point[0] - self.rect.x - self.rect.width * 0.5 - self.pan[0]) / self.zoom,
            (point[1] - self.rect.y - 42.0 - self.pan[1]) / self.zoom,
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
pub(in crate::actions) fn flow_frame(flow: &EvangelionLogicFlow, rect: ClipRect) -> FlowFrame {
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
        let size = node.size();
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
        frame.zoom = ((rect.width - 48.0) / span[0])
            .min((rect.height - 84.0) / span[1])
            .clamp(0.25, 4.0);
        frame.pan = [
            -(min[0] + max[0]) * 0.5 * frame.zoom,
            (rect.height - 42.0 - span[1] * frame.zoom) * 0.5 - min[1] * frame.zoom,
        ];
    }
    frame
}
pub(in crate::actions) fn flow_node_position(
    flow: &EvangelionLogicFlow,
    node: &FlowNode,
) -> [f32; 2] {
    flow.positions
        .get(node.id())
        .copied()
        .unwrap_or_else(|| node.position())
}
pub(super) fn flow_element_rect(
    flow: &EvangelionLogicFlow,
    frame: FlowFrame,
    id: &str,
) -> Option<ClipRect> {
    let (node_at, row) = flow.graph.element(id)?;
    let node = flow.graph.nodes().get(node_at)?;
    let pos = flow_node_position(flow, node);
    let size = node.size();
    match node {
        FlowNode::Stack(_) => {
            Some(frame.box_at([pos[0], pos[1] + 39.0 + row as f32 * 28.0], [size[0], 24.0]))
        }
        FlowNode::Listing(_) => {
            Some(frame.box_at([pos[0], pos[1] + 45.0 + row as f32 * 23.0], [size[0], 20.0]))
        }
    }
}
fn endpoint_point(
    flow: &EvangelionLogicFlow,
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
        self.out.push(item(
            self.clip,
            self.z + level,
            Primitive::Line {
                from,
                to,
                width: if level == 1 {
                    width * self.frame.zoom
                } else {
                    (width * self.frame.zoom).max(0.75)
                },
                color,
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
                    font: Some(ui_default_text_font(size * self.frame.zoom)),
                    line_height: Some(LineHeight::RelativeToFont(1.0)),
                    letter_spacing: LetterSpacing::default(),
                    justify: Justify::Left,
                    line_break: LineBreak::NoWrap,
                    effect: None,
                    horizontal_scale: 1.0,
                }),
            },
        ));
    }
}

pub(super) fn paint_evangelion_logic_flow(paint: &mut PaintEntityContext<'_>) {
    let Some(flow) = paint.world.get::<EvangelionLogicFlow>(paint.entity) else {
        return;
    };
    if flow.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if rect.width < 240.0 || rect.height < 180.0 {
        return;
    }
    let frame = flow_frame(flow, rect);
    let colors = flow.colors;
    let mut ctx = FlowPaint {
        out: &mut *paint.output,
        clip: paint.clip,
        z: paint.z,
        frame,
    };
    ctx.rect(0, rect, colors.background, flow.theme.corner_radius);
    let grid = Rgba(
        colors.grid.0,
        colors.grid.1,
        colors.grid.2,
        colors.grid.3 * 0.22,
    );
    let spacing = 48.0 * flow.zoom;
    let x_origin = (rect.x + rect.width * 0.5 + flow.pan[0]).rem_euclid(spacing);
    let y_origin = (rect.y + 42.0 + flow.pan[1]).rem_euclid(spacing);
    for n in 0..=((rect.width / spacing) as usize + 1) {
        let x = rect.x + x_origin + n as f32 * spacing;
        ctx.line(1, [x, rect.y], [x, rect.y + rect.height], 0.5, grid);
    }
    for n in 0..=((rect.height / spacing) as usize + 1) {
        let y = rect.y + y_origin + n as f32 * spacing;
        ctx.line(1, [rect.x, y], [rect.x + rect.width, y], 0.5, grid);
    }
    for link in flow.graph.links() {
        let Some(from) = endpoint_point(flow, frame, &link.from, link.from_left) else {
            continue;
        };
        let Some(to) = endpoint_point(flow, frame, &link.to, !link.to_right) else {
            continue;
        };
        let active = flow.edge_breach.active(
            flow.breached.contains(&link.from.cell),
            flow.breached.contains(&link.to.cell),
        );
        let color = if active { colors.breached } else { colors.link };
        let width = link.weight as f32 * if active { 1.4 } else { 0.85 };
        if link.double {
            for offset in [-3.0, 3.0] {
                ctx.line(
                    2,
                    [from[0], from[1] + offset * flow.zoom],
                    [to[0], to[1] + offset * flow.zoom],
                    width,
                    color,
                );
            }
        } else {
            ctx.line(2, from, to, width, color);
        }
        if let Some(progress) = flow.pulses.get(&link.id) {
            let x = from[0] + (to[0] - from[0]) * progress;
            let y = from[1] + (to[1] - from[1]) * progress;
            let radius = 4.0 * flow.zoom;
            ctx.rect(
                7,
                ClipRect {
                    x: x - radius,
                    y: y - radius,
                    width: radius * 2.0,
                    height: radius * 2.0,
                },
                if active { colors.breached } else { colors.cell },
                radius,
            );
        }
    }
    for node in flow.graph.nodes() {
        let pos = flow_node_position(flow, node);
        let size = node.size();
        let bounds = frame.box_at(pos, size);
        if bounds.x + bounds.width < rect.x
            || bounds.x > rect.x + rect.width
            || bounds.y + bounds.height < rect.y
            || bounds.y > rect.y + rect.height
        {
            continue;
        }
        let selected = flow.selected.as_deref() == Some(node.id());
        ctx.rect(3, bounds, colors.background, 0.0);
        let border = if selected {
            colors.breached
        } else {
            colors.border
        };
        let tl = [bounds.x, bounds.y];
        let tr = [bounds.x + bounds.width, bounds.y];
        let bl = [bounds.x, bounds.y + bounds.height];
        let br = [bounds.x + bounds.width, bounds.y + bounds.height];
        for (a, b) in [(tl, tr), (tr, br), (br, bl), (bl, tl)] {
            ctx.line(4, a, b, if selected { 2.0 } else { 1.0 }, border);
        }
        match node {
            FlowNode::Stack(stack) => {
                let header = frame.box_at(pos, [size[0], 34.0]);
                ctx.rect(5, header, colors.border, 0.0);
                ctx.text(
                    6,
                    [header.x + 8.0 * flow.zoom, header.y + 7.0 * flow.zoom],
                    &stack.name,
                    colors.background,
                    14.0,
                    size[0] - 14.0,
                );
                for (row, cell) in stack.cells.iter().enumerate() {
                    let at = [pos[0], pos[1] + 39.0 + row as f32 * 28.0];
                    let cell_rect = frame.box_at(at, [size[0], 24.0]);
                    let breached = flow.breached.contains(&cell.id);
                    let color = if breached {
                        colors.breached
                    } else {
                        colors.cell
                    };
                    ctx.fill(
                        5,
                        cell_rect,
                        color,
                        if breached {
                            colors.breached_gradient
                        } else {
                            colors.cell_gradient
                        },
                    );
                    ctx.text(
                        6,
                        [cell_rect.x + 8.0 * flow.zoom, cell_rect.y + 4.0 * flow.zoom],
                        &cell.label,
                        colors.background,
                        11.0,
                        size[0] - 12.0,
                    );
                    if let Some(tag) = stack.tags.iter().find(|tag| tag.at == row) {
                        let tag_rect = frame.box_at([pos[0] - 38.0, at[1]], [34.0, 20.0]);
                        ctx.rect(5, tag_rect, colors.border, 0.0);
                        ctx.text(
                            6,
                            [tag_rect.x + 3.0 * flow.zoom, tag_rect.y + 3.0 * flow.zoom],
                            &tag.label,
                            colors.text,
                            9.0,
                            32.0,
                        );
                    }
                }
                if let Some(banner) = &stack.banner {
                    let banner_at = frame.point([pos[0], pos[1] + size[1] + 4.0]);
                    ctx.text(6, banner_at, &banner.text, colors.breached, 12.0, size[0]);
                    ctx.text(
                        6,
                        [banner_at[0], banner_at[1] + 15.0 * flow.zoom],
                        &banner.sub,
                        colors.muted,
                        9.0,
                        size[0],
                    );
                }
            }
            FlowNode::Listing(listing) => {
                ctx.text(
                    6,
                    [bounds.x + 8.0 * flow.zoom, bounds.y + 8.0 * flow.zoom],
                    &listing.title,
                    colors.text,
                    13.0,
                    size[0] - 14.0,
                );
                ctx.line(
                    5,
                    [bounds.x, bounds.y + 36.0 * flow.zoom],
                    [bounds.x + bounds.width, bounds.y + 36.0 * flow.zoom],
                    1.0,
                    colors.border,
                );
                for (row, line) in listing.lines.iter().enumerate() {
                    let p = frame.point([
                        pos[0] + listing.side_width + 4.0,
                        pos[1] + 45.0 + row as f32 * 23.0,
                    ]);
                    let port = listing.ports.iter().find(|port| port.at == row);
                    let active = port.is_some_and(|port| flow.breached.contains(&port.id));
                    let color = if active { colors.breached } else { colors.cell };
                    if active {
                        ctx.rect(
                            5,
                            frame.box_at(
                                [
                                    pos[0] + listing.side_width,
                                    pos[1] + 43.0 + row as f32 * 23.0,
                                ],
                                [size[0] - listing.side_width - 4.0, 20.0],
                            ),
                            Rgba(
                                colors.breached.0,
                                colors.breached.1,
                                colors.breached.2,
                                0.23,
                            ),
                            0.0,
                        );
                    }
                    ctx.text(6, p, line, color, 11.0, size[0] - listing.side_width - 8.0);
                    if let Some(section) = listing.sections.iter().find(|section| section.at == row)
                    {
                        let at = frame.point([pos[0] + 3.0, pos[1] + 45.0 + row as f32 * 23.0]);
                        ctx.text(
                            6,
                            at,
                            &section.label,
                            colors.muted,
                            9.0,
                            listing.side_width - 4.0,
                        );
                    }
                    if port.is_some() {
                        let dot = frame.point([pos[0] - 3.0, pos[1] + 55.0 + row as f32 * 23.0]);
                        ctx.rect(
                            7,
                            ClipRect {
                                x: dot[0],
                                y: dot[1],
                                width: 7.0 * flow.zoom,
                                height: 7.0 * flow.zoom,
                            },
                            color,
                            0.0,
                        );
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evangelion::{
        EvangelionPreset, EvangelionTheme,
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
        let flow = EvangelionLogicFlow::new(
            EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark),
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
}
