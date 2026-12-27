use super::*;
use crate::system_map::{EvaSystemMap, MapGeometry, MapPlaced, MapStatus, MapVerdict};
use crate::{EvaFontRole, EvaTheme};
use bbui_render::TextRenderStyle;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bevy_text::{FontSource, FontWeight, Justify, LetterSpacing, LineBreak, LineHeight, TextFont};

#[derive(Clone, Copy)]
pub(crate) struct MapFrame {
    pub rect: ClipRect,
    pub origin: [f32; 2],
    pub scale: f32,
}
impl MapFrame {
    pub fn point(self, p: [f32; 2]) -> [f32; 2] {
        [
            self.origin[0] + p[0] * self.scale,
            self.origin[1] + p[1] * self.scale,
        ]
    }
    pub fn box_at(self, center: [f32; 2], size: [f32; 2]) -> ClipRect {
        let p = self.point([center[0] - size[0] * 0.5, center[1] - size[1] * 0.5]);
        ClipRect {
            x: p[0],
            y: p[1],
            width: size[0] * self.scale,
            height: size[1] * self.scale,
        }
    }
}
pub(crate) fn map_frame(map: &EvaSystemMap, rect: ClipRect) -> MapFrame {
    let geometry = map.geometry();
    let scale = (rect.width / geometry.size[0])
        .min(rect.height / geometry.size[1])
        .max(map.min_scale);
    MapFrame {
        rect,
        origin: [
            rect.x + (rect.width - geometry.size[0] * scale) * 0.5,
            rect.y + (rect.height - geometry.size[1] * scale) * 0.5,
        ],
        scale,
    }
}
pub(crate) fn map_hit(map: &EvaSystemMap, rect: ClipRect, point: [f32; 2]) -> Option<usize> {
    let frame = map_frame(map, rect);
    map.geometry()
        .placed
        .iter()
        .rev()
        .find(|placed| {
            let bounds = frame.box_at(placed.center, placed.size);
            point[0] >= bounds.x
                && point[0] <= bounds.x + bounds.width
                && point[1] >= bounds.y
                && point[1] <= bounds.y + bounds.height
        })
        .map(|placed| placed.node)
}
fn link_exit(node: &MapPlaced, inside: [f32; 2], to: [f32; 2], cut_ratio: f32) -> [f32; 2] {
    let dx = to[0] - inside[0];
    let dy = to[1] - inside[1];
    let local = [inside[0] - node.center[0], inside[1] - node.center[1]];
    let tx = if dx > 0.0001 {
        (node.size[0] * 0.5 - local[0]) / dx
    } else if dx < -0.0001 {
        (-node.size[0] * 0.5 - local[0]) / dx
    } else {
        f32::INFINITY
    };
    let ty = if dy > 0.0001 {
        (node.size[1] * 0.5 - local[1]) / dy
    } else if dy < -0.0001 {
        (-node.size[1] * 0.5 - local[1]) / dy
    } else {
        f32::INFINITY
    };
    let mut t = tx.min(ty).min(1.0);
    // Match the cut planes in cut_corner_rect_fragment. An AABB exit falls
    // outside a chamber's diagonal face and leaves a visible gap in the tube.
    let cut_limit =
        (node.size[0] + node.size[1]) * 0.5 - node.size[0].min(node.size[1]) * cut_ratio;
    for (corner, normal) in [
        (1, [-1.0, -1.0]),
        (2, [1.0, -1.0]),
        (4, [1.0, 1.0]),
        (8, [-1.0, 1.0]),
    ] {
        if node.cuts & corner == 0 {
            continue;
        }
        let along = dx * normal[0] + dy * normal[1];
        if along > 0.0 {
            let remaining = cut_limit - local[0] * normal[0] - local[1] * normal[1];
            t = t.min(remaining / along);
        }
    }
    [inside[0] + dx * t, inside[1] + dy * t]
}
fn triad_tube_anchor(node: &MapPlaced, other: [f32; 2]) -> [f32; 2] {
    if node.core {
        // Keep each side tube behind its own half of the hub. Sending both
        // through the center leaves a visible V-shaped seam below the box.
        let dx = other[0] - node.center[0];
        let side = if dx.abs() > node.size[0] * 0.1 {
            dx.signum()
        } else {
            0.0
        };
        [node.center[0] + side * node.size[0] * 0.25, node.center[1]]
    } else {
        node.center
    }
}
fn painted_node_status(map: &EvaSystemMap, node: usize) -> MapStatus {
    let current = map.state.statuses[node];
    map.state.flicker.get(&node).map_or(
        current,
        |(before, step)| {
            if step % 2 == 0 { *before } else { current }
        },
    )
}
struct MapPaint<'a> {
    out: &'a mut Vec<DrawItem>,
    eva: &'a EvaTheme,
    clip: ClipRect,
    z: i32,
    frame: MapFrame,
}
impl MapPaint<'_> {
    fn rect(&mut self, level: i32, rect: ClipRect, color: Rgba) {
        self.out.push(item(
            self.clip,
            self.z + level,
            Primitive::RoundedRect {
                rect,
                radius: 0.0,
                color,
            },
        ));
    }
    fn line(&mut self, level: i32, from: [f32; 2], to: [f32; 2], width: f32, color: Rgba) {
        self.out.push(item(
            self.clip,
            self.z + level,
            Primitive::Line {
                from,
                to,
                width: (width * self.frame.scale).max(0.7),
                color,
            },
        ));
    }
    fn polygon_bar(
        &mut self,
        level: i32,
        start: [f32; 2],
        end: [f32; 2],
        width: f32,
        slants: [f32; 2],
        color: Rgba,
    ) {
        self.out.push(item(
            self.clip,
            self.z + level,
            Primitive::PolygonBar {
                start,
                end,
                width: width * self.frame.scale,
                slant_start: slants[0] * self.frame.scale,
                slant_end: slants[1] * self.frame.scale,
                start_color: color,
                end_color: color,
            },
        ));
    }
    fn text(
        &mut self,
        level: i32,
        origin: [f32; 2],
        text: &str,
        color: Rgba,
        size: f32,
        max_width: f32,
    ) {
        self.text_with_role(
            level,
            origin,
            text,
            color,
            max_width,
            (size, EvaFontRole::Action),
        );
    }
    fn text_with_role(
        &mut self,
        level: i32,
        origin: [f32; 2],
        text: &str,
        color: Rgba,
        max_width: f32,
        typeface: (f32, EvaFontRole),
    ) {
        let (size, role) = typeface;
        let face = self.eva.typography.face(role);
        self.out.push(item(
            self.clip,
            self.z + level,
            Primitive::TextWrapped {
                origin,
                text: text.to_owned(),
                color,
                max_width: max_width * self.frame.scale,
                wrap: false,
                style: Some(TextRenderStyle {
                    font: Some(TextFont {
                        font: FontSource::list([
                            FontSource::Family(face.family.clone().into()),
                            FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
                        ]),
                        weight: FontWeight(face.weight),
                        ..TextFont::from_font_size(size * self.frame.scale * self.eva.font_scale)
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
    fn dashed(&mut self, level: i32, from: [f32; 2], to: [f32; 2], width: f32, color: Rgba) {
        for step in (0..12).step_by(2) {
            let a = step as f32 / 12.0;
            let b = (step + 1) as f32 / 12.0;
            self.line(
                level,
                [
                    from[0] + (to[0] - from[0]) * a,
                    from[1] + (to[1] - from[1]) * a,
                ],
                [
                    from[0] + (to[0] - from[0]) * b,
                    from[1] + (to[1] - from[1]) * b,
                ],
                width,
                color,
            );
        }
    }
}
fn draw_group_frames(ctx: &mut MapPaint<'_>, map: &EvaSystemMap) {
    let frame = ctx.frame;
    let color = map.colors.frame;
    for group in &map.geometry().frames {
        let [x, y, w, h] = group.bounds;
        let tl = frame.point([x, y]);
        let tr = frame.point([x + w, y]);
        let bl = frame.point([x, y + h]);
        let br = frame.point([x + w, y + h]);
        for (a, b) in [(tl, tr), (tr, br), (br, bl), (bl, tl)] {
            ctx.dashed(1, a, b, 1.0, color);
        }
        ctx.text(
            2,
            [tl[0] + 4.0 * frame.scale, tl[1] + 2.0 * frame.scale],
            &group.label,
            map.colors.muted,
            10.0,
            w - 8.0,
        );
    }
}
#[derive(Clone, Copy)]
struct LinkRoute {
    from: [f32; 2],
    to: [f32; 2],
    tube_from: [f32; 2],
    tube_to: [f32; 2],
    triad: bool,
    status: MapStatus,
    half_width: f32,
}

fn link_route(
    map: &EvaSystemMap,
    geometry: &MapGeometry,
    frame: MapFrame,
    at: usize,
) -> Option<LinkRoute> {
    let link = map.topology.links().get(at)?;
    let (from_at, to_at) = *map.topology.link_endpoints().get(at)?;
    let (Some(a), Some(b)) = (geometry.placed_node(from_at), geometry.placed_node(to_at)) else {
        return None;
    };
    let triad = geometry.layout == crate::system_map::MapLayout::Triad;
    let cut_ratio = if triad { 0.42 } else { 0.4 };
    let from_anchor = if triad {
        triad_tube_anchor(a, b.center)
    } else {
        a.center
    };
    let to_anchor = if triad {
        triad_tube_anchor(b, a.center)
    } else {
        b.center
    };
    let from = frame.point(link_exit(a, from_anchor, to_anchor, cut_ratio));
    let to = frame.point(link_exit(b, to_anchor, from_anchor, cut_ratio));
    // Every filled node slab covers its tube at a higher paint level.
    // Extend solid tubes beneath both slabs to avoid flat-cap gaps at
    // cut corners. Packets and failure breaks use the visible segment.
    // Offline nodes only have a dashed outline, so they cannot cover a tube
    // extended beneath their slab. Stop at the visible boundary instead.
    let tube_from = if painted_node_status(map, from_at) == MapStatus::Offline {
        from
    } else {
        frame.point(from_anchor)
    };
    let tube_to = if painted_node_status(map, to_at) == MapStatus::Offline {
        to
    } else {
        frame.point(to_anchor)
    };
    let half_width = link.weight as f32
        * if triad {
            if map.compact { 3.6 } else { 4.2 }
        } else {
            2.2
        };
    Some(LinkRoute {
        from,
        to,
        tube_from,
        tube_to,
        triad,
        status: map.state.link_status(&map.topology, at),
        half_width,
    })
}

fn draw_links(ctx: &mut MapPaint<'_>, map: &EvaSystemMap, geometry: &MapGeometry) {
    let frame = ctx.frame;
    for (at, link) in map.topology.links().iter().enumerate() {
        let Some(LinkRoute {
            from,
            to,
            tube_from,
            tube_to,
            triad,
            status,
            half_width,
        }) = link_route(map, geometry, frame, at)
        else {
            continue;
        };
        let color = if !triad && status == MapStatus::Ok {
            map.colors.route_ok
        } else {
            map.colors.status(status)
        };
        // Keep a failed route legible without letting a heavy hub link turn
        // the small failed node into a solid starburst.
        let width = if !triad && status == MapStatus::Fail {
            (half_width * 2.0).min(4.4)
        } else {
            half_width * 2.0
        };
        let draw_bar = |ctx: &mut MapPaint<'_>, start, end, color| {
            if triad && matches!(status, MapStatus::Ok | MapStatus::Warn) {
                ctx.line(
                    2,
                    start,
                    end,
                    width + 2.5,
                    if status == MapStatus::Warn {
                        map.colors.warn
                    } else {
                        map.colors.frame
                    },
                );
                let inner = if status == MapStatus::Warn {
                    map.colors.background
                } else {
                    Rgba(
                        map.colors.frame.0 * 0.36,
                        map.colors.frame.1 * 0.36,
                        map.colors.frame.2 * 0.36,
                        1.0,
                    )
                };
                ctx.line(3, start, end, width, inner);
            } else {
                ctx.line(2, start, end, width, color);
            }
        };
        match status {
            MapStatus::Fail => {
                let p = |t: f32| {
                    [
                        from[0] + (to[0] - from[0]) * t,
                        from[1] + (to[1] - from[1]) * t,
                    ]
                };
                let dx = to[0] - from[0];
                let dy = to[1] - from[1];
                let len = dx.hypot(dy).max(1.0);
                let gap = (18.0 * frame.scale)
                    .max(len * if triad { 0.46 } else { 0.3 })
                    .min((len - 10.0 * frame.scale).max(6.0 * frame.scale))
                    / len;
                let near = p(0.5 - gap * 0.5);
                let far = p(0.5 + gap * 0.5);
                let slant = width * 0.7;
                let near_length = (near[0] - tube_from[0]).hypot(near[1] - tube_from[1]);
                let far_length = (tube_to[0] - far[0]).hypot(tube_to[1] - far[1]);
                ctx.polygon_bar(
                    2,
                    tube_from,
                    near,
                    width,
                    [0.0, slant.min(near_length / frame.scale)],
                    color,
                );
                ctx.polygon_bar(
                    2,
                    far,
                    tube_to,
                    width,
                    [slant.min(far_length / frame.scale), 0.0],
                    color,
                );
            }
            MapStatus::Offline => ctx.dashed(2, from, to, 1.0, color),
            _ => {
                draw_bar(ctx, tube_from, tube_to, color);
            }
        }
        if let Some(label) = &link.label {
            let p = [(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5];
            let width = (label.chars().count() as f32 * 9.0 * 0.62 + 8.0) * frame.scale;
            let label_rect = ClipRect {
                x: p[0] - width * 0.5,
                y: p[1] - 7.0 * frame.scale,
                width,
                height: 14.0 * frame.scale,
            };
            ctx.rect(5, label_rect, map.colors.background);
            for (start, end) in [
                (
                    [label_rect.x, label_rect.y],
                    [label_rect.x + width, label_rect.y],
                ),
                (
                    [label_rect.x + width, label_rect.y],
                    [label_rect.x + width, label_rect.y + label_rect.height],
                ),
                (
                    [label_rect.x + width, label_rect.y + label_rect.height],
                    [label_rect.x, label_rect.y + label_rect.height],
                ),
                (
                    [label_rect.x, label_rect.y + label_rect.height],
                    [label_rect.x, label_rect.y],
                ),
            ] {
                ctx.line(
                    6,
                    start,
                    end,
                    1.0,
                    if status == MapStatus::Fail {
                        map.colors.fail
                    } else {
                        map.colors.frame
                    },
                );
            }
            ctx.text_with_role(
                7,
                [
                    label_rect.x + 4.0 * frame.scale,
                    label_rect.y + 2.0 * frame.scale,
                ],
                label,
                if status == MapStatus::Fail {
                    map.colors.fail
                } else {
                    map.colors.frame
                },
                width / frame.scale - 8.0,
                (9.0, EvaFontRole::Mono),
            );
        }
    }
}
fn draw_packets(ctx: &mut MapPaint<'_>, map: &EvaSystemMap, geometry: &MapGeometry) {
    let frame = ctx.frame;
    for at in 0..map.topology.links().len() {
        let Some(LinkRoute {
            from,
            to,
            triad,
            status,
            ..
        }) = link_route(map, geometry, frame, at)
        else {
            continue;
        };
        if status == MapStatus::Fail {
            if let Some(phase) = map.state.packet_phase {
                let dx = to[0] - from[0];
                let dy = to[1] - from[1];
                let len = dx.hypot(dy).max(1.0);
                let gap = (18.0 * frame.scale)
                    .max(len * if triad { 0.46 } else { 0.3 })
                    .min((len - 10.0 * frame.scale).max(6.0 * frame.scale))
                    / len;
                let t = (0.5 - gap * 0.5) + (phase * 8.0 + at as f32 * 0.13).fract() * gap;
                let size = (2.0 * frame.scale).max(1.0);
                ctx.rect(
                    4,
                    ClipRect {
                        x: from[0] + dx * t - size,
                        y: from[1] + dy * t - size,
                        width: size * 2.0,
                        height: size * 2.0,
                    },
                    map.colors.status(status),
                );
            }
        } else if status != MapStatus::Offline {
            let phase = map
                .state
                .packet_phase
                .map(|phase| (phase + at as f32 * 0.27).fract())
                .or_else(|| {
                    map.state
                        .packet_step
                        .map(|step| ((step as usize + at * 3) % 9) as f32 / 9.0)
                });
            if let Some(t) = phase {
                let size = (3.0 * frame.scale).max(2.0);
                ctx.rect(
                    4,
                    ClipRect {
                        x: from[0] + (to[0] - from[0]) * t - size,
                        y: from[1] + (to[1] - from[1]) * t - size,
                        width: size * 2.0,
                        height: size * 2.0,
                    },
                    if triad {
                        map.colors.approval
                    } else {
                        map.colors.packet
                    },
                );
            }
        }
    }
}
fn breach_hash(id: &str, index: usize) -> u32 {
    let mut hash = 2_166_136_261_u32;
    for byte in id.bytes().chain([b'/', b'0' + index as u8]) {
        hash = (hash ^ u32::from(byte)).wrapping_mul(16_777_619);
    }
    hash
}
fn draw_nodes(ctx: &mut MapPaint<'_>, map: &EvaSystemMap, geometry: &MapGeometry) {
    let frame = ctx.frame;
    for p in &geometry.placed {
        let Some(node) = map.topology.nodes().get(p.node) else {
            continue;
        };
        let bounds = frame.box_at(p.center, p.size);
        if bounds.x + bounds.width < frame.rect.x
            || bounds.x > frame.rect.x + frame.rect.width
            || bounds.y + bounds.height < frame.rect.y
            || bounds.y > frame.rect.y + frame.rect.height
        {
            continue;
        }
        let status = painted_node_status(map, p.node);
        let color = if let Some(&fill) = map.state.node_fills.get(&p.node) {
            fill
        } else if p.core && status != MapStatus::Fail {
            map.colors.background
        } else {
            map.colors.status(status)
        };
        let gradient = match status {
            _ if map.state.node_fills.contains_key(&p.node) => None,
            _ if p.core => None,
            MapStatus::Ok => map.colors.ok_gradient,
            MapStatus::Fail => map.colors.fail_gradient,
            _ => None,
        };
        if status == MapStatus::Offline {
            let tl = [bounds.x, bounds.y];
            let tr = [bounds.x + bounds.width, bounds.y];
            let bl = [bounds.x, bounds.y + bounds.height];
            let br = [bounds.x + bounds.width, bounds.y + bounds.height];
            for (a, b) in [(tl, tr), (tr, br), (br, bl), (bl, tl)] {
                ctx.dashed(4, a, b, 1.5, color);
            }
        } else {
            let triad = geometry.layout == crate::system_map::MapLayout::Triad;
            ctx.out.push(item(
                ctx.clip,
                ctx.z + 4,
                crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::CutCornerRect {
                    rect: bounds,
                    fill: gradient.map_or(color, |pair| pair[0]),
                    fill_end: gradient.map(|pair| pair[1]),
                    border: map.colors.frame,
                    border_width: if triad { 3.0 } else { 2.0 },
                    cut_ratio: if triad { 0.42 } else { 0.4 },
                    corners: p.cuts,
                }),
            ));
        }
        if let Some(&progress) = map.state.intrusions.get(&p.node) {
            // Episode 13's MAGI breach is local to one otherwise live panel.
            // Fixed blocks grow with host progress; no per-frame geometry is
            // generated unless that state changes.
            for index in 0..14 {
                if (index as f32 + 1.0) / 14.0 > progress {
                    break;
                }
                let hash = breach_hash(&node.id, index + 51);
                let width = bounds.width * (0.10 + (hash % 8) as f32 * 0.018);
                let height = bounds.height * (0.08 + ((hash >> 5) % 5) as f32 * 0.018);
                let x = bounds.x + bounds.width * (0.27 + ((hash >> 10) % 49) as f32 / 100.0);
                let y = bounds.y + bounds.height * (0.13 + ((hash >> 17) % 62) as f32 / 100.0);
                ctx.rect(
                    4,
                    ClipRect {
                        x: x.min(bounds.x + bounds.width - width - 5.0),
                        y: y.min(bounds.y + bounds.height - height - 5.0),
                        width,
                        height,
                    },
                    map.colors.fail,
                );
            }
        }
        let label = node.display_name();
        let name_color =
            if status == MapStatus::Fail && map.theme().preset == crate::EvaPreset::Mono {
                map.colors.background
            } else if p.core && status != MapStatus::Fail {
                map.colors.frame
            } else if status == MapStatus::Offline {
                map.colors.muted
            } else if map.theme().preset == crate::EvaPreset::Original
                && map.theme().kind == bbui_style::ThemeKind::Dark
            {
                map.colors.background
            } else {
                map.colors.text
            };
        let size = if p.core {
            if geometry.layout == crate::system_map::MapLayout::Triad {
                20.0
            } else {
                15.0
            }
        } else if geometry.layout == crate::system_map::MapLayout::Triad {
            if map.compact { 18.0 } else { 22.0 }
        } else {
            if geometry.placed.len() > 24 {
                10.0
            } else {
                12.0
            }
        };
        let has_value = node.value.is_some() && bounds.height > 25.0 * frame.scale;
        let text_y = bounds.y + (p.size[1] - size) * 0.5 * frame.scale
            - if has_value {
                size * 0.4 * frame.scale
            } else {
                0.0
            };
        let label_width = (label.chars().count() as f32 * size * 0.55).min(p.size[0] - 10.0);
        ctx.text(
            5,
            [
                bounds.x + (p.size[0] - label_width) * 0.5 * frame.scale,
                text_y,
            ],
            &label,
            name_color,
            size,
            p.size[0] - 10.0,
        );
        if let Some(value) = &node.value
            && has_value
        {
            let value_size = if geometry.layout == crate::system_map::MapLayout::Triad {
                12.0
            } else {
                9.0
            };
            let value_width =
                (value.chars().count() as f32 * value_size * 0.55).min(p.size[0] - 10.0);
            ctx.text_with_role(
                5,
                [
                    bounds.x + (p.size[0] - value_width) * 0.5 * frame.scale,
                    text_y + size * 1.35 * frame.scale,
                ],
                value,
                name_color,
                p.size[0] - 10.0,
                (value_size, EvaFontRole::Mono),
            );
        }
        if let Some(verdict) = map.state.verdicts[p.node] {
            let word = match verdict {
                MapVerdict::Approve => "可決",
                MapVerdict::Reject => "否決",
                MapVerdict::Pending => "審議",
            };
            let tone = match verdict {
                MapVerdict::Approve => map.colors.approval,
                MapVerdict::Reject => map.colors.fail,
                MapVerdict::Pending => map.colors.warn,
            };
            if geometry.layout == crate::system_map::MapLayout::Triad {
                let plaque_width = if map.compact { 26.0 } else { 30.0 };
                let plaque_height = if map.compact { 50.0 } else { 66.0 };
                let x = if p.verdict_side < 0 {
                    bounds.x - (plaque_width + 8.0) * frame.scale
                } else {
                    bounds.x + bounds.width + 8.0 * frame.scale
                };
                let plaque = ClipRect {
                    x,
                    y: bounds.y,
                    width: plaque_width * frame.scale,
                    height: plaque_height * frame.scale,
                };
                ctx.rect(
                    6,
                    plaque,
                    if verdict == MapVerdict::Reject {
                        tone
                    } else {
                        map.colors.background
                    },
                );
                let right = plaque.x + plaque.width;
                let bottom = plaque.y + plaque.height;
                for (start, end) in [
                    ([plaque.x, plaque.y], [right, plaque.y]),
                    ([right, plaque.y], [right, bottom]),
                    ([right, bottom], [plaque.x, bottom]),
                    ([plaque.x, bottom], [plaque.x, plaque.y]),
                ] {
                    ctx.line(
                        7,
                        start,
                        end,
                        2.0,
                        if verdict == MapVerdict::Reject {
                            tone
                        } else {
                            map.colors.frame
                        },
                    );
                }
                let fs = if map.compact { 16.0 } else { 20.0 };
                for (row, ch) in word.chars().enumerate() {
                    ctx.text_with_role(
                        8,
                        [
                            x + 5.0 * frame.scale,
                            bounds.y + (12.0 + row as f32 * fs * 1.08) * frame.scale,
                        ],
                        &ch.to_string(),
                        if verdict == MapVerdict::Reject {
                            map.colors.background
                        } else {
                            tone
                        },
                        plaque_width - 8.0,
                        (
                            fs,
                            if map.theme().preset == crate::EvaPreset::Original {
                                EvaFontRole::Mincho
                            } else {
                                EvaFontRole::Action
                            },
                        ),
                    );
                }
            } else {
                ctx.rect(
                    6,
                    ClipRect {
                        x: bounds.x + bounds.width - 8.0 * frame.scale,
                        y: bounds.y - 6.0 * frame.scale,
                        width: 7.0 * frame.scale,
                        height: 7.0 * frame.scale,
                    },
                    tone,
                );
            }
        }
        if map.state.selected == Some(p.node) {
            let outline = map.colors.selected;
            let margin = 3.0 * frame.scale;
            let tl = [bounds.x - margin, bounds.y - margin];
            let tr = [bounds.x + bounds.width + margin, bounds.y - margin];
            let bl = [bounds.x - margin, bounds.y + bounds.height + margin];
            let br = [
                bounds.x + bounds.width + margin,
                bounds.y + bounds.height + margin,
            ];
            for (a, b) in [(tl, tr), (tr, br), (br, bl), (bl, tl)] {
                ctx.line(7, a, b, 1.2, outline);
            }
        }
        if status == MapStatus::Fail
            && !p.core
            && geometry.layout == crate::system_map::MapLayout::Triad
        {
            for i in 0..9 {
                let hash = breach_hash(&node.id, i);
                let block_width = (9.0 + (hash % 4) as f32 * 6.0) * frame.scale;
                let x = bounds.x
                    + ((hash >> 3) % 1000) as f32 / 1000.0 * (bounds.width - block_width).max(0.0);
                let y = if i % 2 == 0 {
                    bounds.y
                        + (6.0 + ((hash >> 13) % 1000) as f32 / 1000.0 * p.size[1] * 0.22)
                            * frame.scale
                } else {
                    frame.point(p.center)[1]
                        + (p.size[1] * 0.24
                            + ((hash >> 13) % 1000) as f32 / 1000.0 * p.size[1] * 0.2)
                            * frame.scale
                };
                ctx.rect(
                    6,
                    ClipRect {
                        x,
                        y,
                        width: block_width,
                        height: 7.0 * frame.scale,
                    },
                    map.colors.background,
                );
            }
        }
    }
}
fn draw_plate(ctx: &mut MapPaint<'_>, map: &EvaSystemMap, geometry: &MapGeometry) {
    let frame = ctx.frame;
    let design = geometry.size;
    let (x, y) = if geometry.layout == crate::system_map::MapLayout::Triad {
        (14.0, 24.0)
    } else {
        (14.0, 17.0)
    };
    let plate = map.topology.plate();
    let selected = map
        .state
        .selected
        .and_then(|at| map.topology.nodes().get(at));
    let code = selected.map_or_else(
        || plate.code.clone().unwrap_or_default(),
        |node| node.display_name(),
    );
    let title = if selected.is_some() {
        format!("FILE : {code}")
    } else {
        format!("CODE : {code}")
    };
    ctx.text(
        8,
        frame.point([x, y]),
        &title,
        map.colors.text,
        if map.compact { 10.0 } else { 11.5 },
        design[0] * 0.5,
    );
    let lines = selected.map_or(plate.lines.as_slice(), |node| node.meta.as_slice());
    let max_lines = if map.compact { 3 } else { 5 };
    for (row, line) in lines.iter().take(max_lines).enumerate() {
        ctx.text_with_role(
            8,
            frame.point([x, y + 16.0 + row as f32 * 14.0]),
            line,
            map.colors.muted,
            design[0] * 0.5,
            (if map.compact { 9.0 } else { 10.0 }, EvaFontRole::Mono),
        );
    }
    if let Some(node) = selected {
        let kind = node.kind.as_deref().unwrap_or("NODE");
        let status = map.state.statuses[map.state.selected.unwrap_or(0)];
        ctx.text_with_role(
            8,
            frame.point([x, y + 16.0 + max_lines as f32 * 14.0]),
            &format!("{} / {:?}", kind.to_uppercase(), status),
            map.colors.status(status),
            design[0] * 0.5,
            (9.0, EvaFontRole::Mono),
        );
    }
    if let Some(title) = &plate.title {
        let size = if geometry.layout == crate::system_map::MapLayout::Triad {
            if map.compact { 30.0 } else { 42.0 }
        } else {
            if map.compact { 30.0 } else { 38.0 }
        };
        let x = design[0]
            - if geometry.layout == crate::system_map::MapLayout::Triad {
                180.0
            } else {
                190.0
            };
        ctx.text_with_role(
            8,
            frame.point([x, if map.compact { 22.0 } else { 26.0 }]),
            title,
            map.colors.text,
            170.0,
            (
                size,
                if map.theme().preset == crate::EvaPreset::Original {
                    EvaFontRole::Mincho
                } else {
                    EvaFontRole::Action
                },
            ),
        );
    }
    if let Some((label, status)) = &plate.result {
        let x = design[0] - 170.0;
        let y = if map.compact { 64.0 } else { 82.0 };
        let bounds = ClipRect {
            x: frame.point([x, y])[0],
            y: frame.point([x, y])[1],
            width: 155.0 * frame.scale,
            height: 28.0 * frame.scale,
        };
        let fui = map.theme().preset != crate::EvaPreset::Original;
        let fill = match status {
            MapStatus::Fail if fui => map.colors.background.mix(map.colors.fail, 0.4),
            MapStatus::Fail => map.colors.fail,
            _ => map.colors.background,
        };
        let ink = match status {
            MapStatus::Fail if fui => map.colors.text,
            MapStatus::Fail => map.colors.background,
            MapStatus::Warn => map.colors.warn,
            _ => map.colors.approval,
        };
        let border = if fui && *status == MapStatus::Ok {
            map.colors.idle
        } else {
            ink
        };
        ctx.rect(8, bounds, fill);
        let tl = [bounds.x, bounds.y];
        let tr = [bounds.x + bounds.width, bounds.y];
        let br = [bounds.x + bounds.width, bounds.y + bounds.height];
        let bl = [bounds.x, bounds.y + bounds.height];
        for (from, to) in [(tl, tr), (tr, br), (br, bl), (bl, tl)] {
            ctx.line(8, from, to, if fui { 1.0 } else { 2.0 }, border);
        }
        ctx.text_with_role(
            9,
            [bounds.x + 7.0 * frame.scale, bounds.y + 4.0 * frame.scale],
            label,
            ink,
            145.0,
            (
                16.0,
                if fui {
                    EvaFontRole::Action
                } else {
                    EvaFontRole::Mincho
                },
            ),
        );
    }
}
pub(crate) fn paint_eva_system_map_base(paint: &mut PaintEntityContext<'_>) {
    let Some(crate::system_map::MapBasePaint(map)) = paint
        .world
        .get::<crate::system_map::MapBasePaint>(paint.entity)
    else {
        return;
    };
    if map.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if rect.width < 180.0 || rect.height < 140.0 {
        return;
    }
    let frame = map_frame(map, rect);
    let geometry = map.geometry();
    let mut ctx = MapPaint {
        out: &mut *paint.output,
        eva: map.theme(),
        clip: paint.clip,
        z: paint.z,
        frame,
    };
    ctx.rect(0, rect, map.colors.background);
    draw_group_frames(&mut ctx, map);
    draw_links(&mut ctx, map, geometry);
    draw_nodes(&mut ctx, map, geometry);
    draw_plate(&mut ctx, map, geometry);
}

pub(crate) fn paint_eva_system_map_packets(paint: &mut PaintEntityContext<'_>) {
    let Some(map) = paint.world.get::<EvaSystemMap>(paint.entity) else {
        return;
    };
    if map.state.packet_phase.is_none() && map.state.packet_step.is_none() {
        return;
    }
    if map.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if rect.width < 180.0 || rect.height < 140.0 {
        return;
    }
    let mut ctx = MapPaint {
        out: &mut *paint.output,
        eva: map.theme(),
        clip: paint.clip,
        z: paint.z,
        frame: map_frame(map, rect),
    };
    draw_packets(&mut ctx, map, map.geometry());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system_map::{MapLayout, system_map_fleet, system_map_kubernetes};
    use crate::{EvaPreset, EvaTheme};
    use bbui_style::ThemeKind;

    #[test]
    fn triad_link_exit_meets_the_cut_face() {
        let mut chamber = MapPlaced {
            node: 0,
            center: [0.0, 0.0],
            size: [200.0, 100.0],
            core: false,
            verdict_side: 0,
            cuts: 2,
        };
        let right = link_exit(&chamber, chamber.center, [200.0, -100.0], 0.42);
        assert!((right[0] - right[1] - 108.0).abs() < 0.001);
        assert!(right[0] < 100.0);

        chamber.cuts = 1;
        let left = link_exit(&chamber, chamber.center, [-200.0, -100.0], 0.42);
        assert!((-left[0] - left[1] - 108.0).abs() < 0.001);
        assert!(left[0] > -100.0);

        chamber.cuts = 0;
        assert_eq!(
            link_exit(&chamber, chamber.center, [200.0, -100.0], 0.42),
            [100.0, -50.0]
        );
    }

    #[test]
    fn triad_tube_anchors_stay_inside_their_hub_half() {
        let hub = MapPlaced {
            node: 0,
            center: [360.0, 220.0],
            size: [120.0, 38.0],
            core: true,
            verdict_side: 0,
            cuts: 0,
        };
        assert_eq!(triad_tube_anchor(&hub, [360.0, 80.0]), [360.0, 220.0]);
        assert_eq!(triad_tube_anchor(&hub, [150.0, 300.0]), [330.0, 220.0]);
        assert_eq!(triad_tube_anchor(&hub, [570.0, 300.0]), [390.0, 220.0]);
    }

    #[test]
    fn triad_packet_route_follows_the_painted_tube() {
        let chamber = MapPlaced {
            node: 0,
            center: [570.0, 300.0],
            size: [200.0, 130.0],
            core: false,
            verdict_side: 0,
            cuts: 1,
        };
        let hub = MapPlaced {
            node: 1,
            center: [360.0, 220.0],
            size: [120.0, 38.0],
            core: true,
            verdict_side: 0,
            cuts: 0,
        };
        let start = triad_tube_anchor(&chamber, hub.center);
        let end = triad_tube_anchor(&hub, chamber.center);
        let visible = [
            link_exit(&chamber, start, end, 0.42),
            link_exit(&hub, end, start, 0.42),
        ];
        for point in visible {
            let cross = (point[0] - start[0]) * (end[1] - start[1])
                - (point[1] - start[1]) * (end[0] - start[0]);
            assert!(cross.abs() < 0.001);
        }
    }

    #[test]
    fn cluster_and_fleet_tubes_extend_beneath_both_node_slabs() {
        for (topology, state) in [
            system_map_kubernetes(&[]).expect("kubernetes fixture"),
            system_map_fleet(&[], None).expect("fleet fixture"),
        ] {
            let mut map = EvaSystemMap::new(
                EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
                topology,
                MapLayout::Clusters,
                false,
            );
            map.state = state;
            let rect = ClipRect {
                x: 0.0,
                y: 0.0,
                width: map.geometry().size[0],
                height: map.geometry().size[1],
            };
            let mut output = Vec::new();
            let mut ctx = MapPaint {
                out: &mut output,
                eva: map.theme(),
                clip: rect,
                z: 0,
                frame: MapFrame {
                    rect,
                    origin: [0.0, 0.0],
                    scale: 1.0,
                },
            };
            draw_links(&mut ctx, &map, map.geometry());

            let mut checked = 0;
            for (at, &(from, to)) in map.topology.link_endpoints().iter().enumerate() {
                if matches!(
                    map.state.link_status(&map.topology, at),
                    MapStatus::Fail | MapStatus::Offline
                ) {
                    continue;
                }
                let a = map.geometry().placed_node(from).expect("placed start");
                let b = map.geometry().placed_node(to).expect("placed end");
                assert!(
                    output.iter().any(|item| {
                        matches!(
                            item.primitive,
                            Primitive::Line { from, to, .. }
                                if from == a.center && to == b.center
                        )
                    }),
                    "active tube must continue beneath both node slabs"
                );
                checked += 1;
            }
            assert!(checked > 0, "fixture must contain an active tube");
        }
    }

    #[test]
    fn failed_cluster_and_fleet_links_keep_aligned_slanted_stubs() {
        for (topology, state) in [
            system_map_kubernetes(&[]).expect("kubernetes fixture"),
            system_map_fleet(&[], None).expect("fleet fixture"),
        ] {
            let mut map = EvaSystemMap::new(
                EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
                topology,
                MapLayout::Clusters,
                false,
            );
            map.state = state;
            map.state.link_statuses.fill(MapStatus::Offline);
            map.state.link_statuses[0] = MapStatus::Fail;
            let (from, to) = map.topology.link_endpoints()[0];
            let a = map
                .geometry()
                .placed_node(from)
                .expect("placed start")
                .center;
            let b = map.geometry().placed_node(to).expect("placed end").center;
            let rect = ClipRect {
                x: 0.0,
                y: 0.0,
                width: map.geometry().size[0],
                height: map.geometry().size[1],
            };
            let mut output = Vec::new();
            draw_links(
                &mut MapPaint {
                    out: &mut output,
                    eva: map.theme(),
                    clip: rect,
                    z: 0,
                    frame: MapFrame {
                        rect,
                        origin: [0.0, 0.0],
                        scale: 1.0,
                    },
                },
                &map,
                map.geometry(),
            );
            let solid: Vec<_> = output
                .iter()
                .filter_map(|item| match item.primitive {
                    Primitive::PolygonBar {
                        start,
                        end,
                        slant_start,
                        slant_end,
                        ..
                    } => Some((start, end, slant_start, slant_end)),
                    _ => None,
                })
                .collect();
            assert_eq!(solid.len(), 2, "failure keeps two channel halves");
            assert_eq!(solid[0].0, a);
            assert_eq!(solid[0].2, 0.0);
            assert!(solid[0].3 > 0.0 && solid[1].2 > 0.0);
            assert_eq!(solid[1].3, 0.0);
            assert_eq!(solid[1].1, b);
            let cross =
                (solid[1].0[0] - a[0]) * (b[1] - a[1]) - (solid[1].0[1] - a[1]) * (b[0] - a[0]);
            assert!(
                cross.abs() < 0.01,
                "far stub must parallel the original route"
            );
        }
    }

    #[test]
    fn failed_kubernetes_links_stop_at_unfilled_offline_nodes() {
        let (topology, state) = system_map_kubernetes(&["node-c"]).expect("fixture");
        let mut map = EvaSystemMap::new(
            EvaTheme::new(EvaPreset::Mono, ThemeKind::Dark),
            topology,
            MapLayout::Clusters,
            false,
        );
        map.state = state;
        let rect = ClipRect {
            x: 0.0,
            y: 0.0,
            width: map.geometry().size[0],
            height: map.geometry().size[1],
        };
        let frame = MapFrame {
            rect,
            origin: [0.0, 0.0],
            scale: 1.0,
        };
        let mut checked = 0;
        for (at, &(from_node, to_node)) in map.topology.link_endpoints().iter().enumerate() {
            if map.state.link_status(&map.topology, at) != MapStatus::Fail {
                continue;
            }
            let route = link_route(&map, map.geometry(), frame, at).expect("route");
            if painted_node_status(&map, from_node) == MapStatus::Offline {
                assert_eq!(route.tube_from, route.from);
                checked += 1;
            }
            if painted_node_status(&map, to_node) == MapStatus::Offline {
                assert_eq!(route.tube_to, route.to);
                checked += 1;
            }
        }
        assert!(
            checked > 0,
            "fixture must include failed links to offline nodes"
        );
    }
}
