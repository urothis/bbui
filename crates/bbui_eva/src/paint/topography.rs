use super::*;
use crate::EvaFontRole;
use crate::topography::chrome::TopoChromeGeometry;
use crate::topography::{EvaTopoMap, TopoInteraction, TopoProjector, TopoTooltip};
use bbui_render::TextRenderStyle;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bevy::prelude::{Projection, Transform, Vec2};
use bevy::text::{FontSource, FontWeight, Justify, LetterSpacing, LineBreak, LineHeight, TextFont};

pub(crate) fn paint_eva_topo_map(paint: &mut PaintEntityContext<'_>) {
    let Some(source) = paint.world.get::<EvaTopoMap>(paint.entity) else {
        return;
    };
    let themed = crate::themed_for_entity(paint.world, paint.entity, source);
    let map = themed.as_ref().unwrap_or(source);
    let rect = ClipRect::from(paint.rect);
    if rect.width < 180.0 || rect.height < 120.0 {
        return;
    }
    let clip = paint.clip;
    let z = paint.z;
    let top = if map.header { 58.0 } else { 0.0 };
    let chrome = TopoChromeGeometry::new(map, paint.rect);
    let viewport = chrome.viewport;
    let p = &map.theme.palette;
    paint.output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            radius: 0.0,
            rect,
            color: p.background,
        },
    ));
    paint.output.push(item(
        clip,
        z + 1,
        Primitive::Viewport {
            rect: viewport,
            camera: map.camera,
        },
    ));
    if map.show_labels && !map.layer_labels.is_empty() {
        let legend = ClipRect {
            x: viewport.x + 14.0,
            y: viewport.y + 12.0,
            width: 120.0,
            height: 12.0 + map.layer_labels.len() as f32 * 15.0,
        };
        paint.output.push(item(
            clip,
            z + 5,
            Primitive::RoundedRect {
                rect: legend,
                radius: 0.0,
                color: p.surface,
            },
        ));
        paint.output.push(item(
            clip,
            z + 6,
            Primitive::RoundedBorder {
                rect: legend,
                radius: 0.0,
                width: 1.0,
                color: p.border,
            },
        ));
        for (index, layer) in map.layer_labels.iter().enumerate() {
            let y = legend.y + 7.0 + index as f32 * 15.0;
            paint.output.push(item(
                clip,
                z + 7,
                Primitive::RoundedRect {
                    rect: ClipRect {
                        x: legend.x + 9.0,
                        y: y + 5.0,
                        width: 10.0,
                        height: 2.0,
                    },
                    radius: 0.0,
                    color: layer.color,
                },
            ));
            paint.output.push(item(
                clip,
                z + 7,
                Primitive::TextWrapped {
                    origin: [legend.x + 26.0, y],
                    text: layer.label.to_uppercase(),
                    color: p.muted,
                    max_width: legend.width - 32.0,
                    wrap: false,
                    style: Some(TextRenderStyle {
                        font: Some(TextFont {
                            font: FontSource::list([
                                FontSource::Family(
                                    map.theme
                                        .typography
                                        .face(EvaFontRole::Mono)
                                        .family
                                        .clone()
                                        .into(),
                                ),
                                FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
                            ]),
                            weight: FontWeight(600),
                            ..TextFont::from_font_size(9.5 * map.theme.font_scale)
                        }),
                        line_height: Some(LineHeight::RelativeToFont(1.0)),
                        letter_spacing: LetterSpacing::Px(0.665 * map.theme.font_scale),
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
    if map.header {
        paint.output.push(item(
            clip,
            z + 2,
            Primitive::RoundedRect {
                radius: 0.0,
                rect: ClipRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: top,
                },
                color: p.surface,
            },
        ));
        for (origin, text, color) in [
            ([rect.x + 16.0, rect.y + 10.0], map.title.as_str(), p.text),
            (
                [rect.x + 16.0, rect.y + 32.0],
                map.subtitle.as_str(),
                p.muted,
            ),
            (
                [rect.x + rect.width - 80.0, rect.y + 12.0],
                map.japanese_title.as_str(),
                p.caution,
            ),
        ] {
            paint.output.push(item(
                clip,
                z + 3,
                Primitive::Text {
                    origin,
                    text: text.into(),
                    color,
                },
            ));
        }
    }
    if let Some(buttons) = chrome.views {
        let active = paint
            .world
            .get::<TopoInteraction>(paint.entity)
            .map(|state| state.view)
            .unwrap_or(crate::topography::TopoView::Perspective);
        for (button, (view, label)) in buttons.into_iter().zip([
            (crate::topography::TopoView::Perspective, "3D"),
            (crate::topography::TopoView::Top, "TOP"),
            (crate::topography::TopoView::Low, "LOW"),
            (crate::topography::TopoView::Stack, "STACK"),
        ]) {
            paint.output.push(item(
                clip,
                z + 5,
                Primitive::RoundedRect {
                    rect: button,
                    radius: 0.0,
                    color: if active == view { p.live } else { p.raised },
                },
            ));
            paint.output.push(item(
                clip,
                z + 6,
                Primitive::TextWrapped {
                    origin: [button.x + 4.0, button.y + 5.0],
                    text: label.into(),
                    color: if active == view { p.background } else { p.text },
                    max_width: button.width - 6.0,
                    wrap: false,
                    style: Some(TextRenderStyle {
                        font: Some(TextFont {
                            font: FontSource::list([
                                FontSource::Family(
                                    map.theme
                                        .typography
                                        .face(EvaFontRole::Mono)
                                        .family
                                        .clone()
                                        .into(),
                                ),
                                FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
                            ]),
                            weight: FontWeight(700),
                            ..TextFont::from_font_size(10.5 * map.theme.font_scale)
                        }),
                        line_height: Some(LineHeight::RelativeToFont(1.0)),
                        letter_spacing: LetterSpacing::Px(0.6 * map.theme.font_scale),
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
    if let Some([plus, minus]) = chrome.zoom {
        for (button, label) in [(plus, "+"), (minus, "−")] {
            paint.output.push(item(
                clip,
                z + 5,
                Primitive::RoundedRect {
                    rect: button,
                    radius: 0.0,
                    color: p.raised,
                },
            ));
            paint.output.push(item(
                clip,
                z + 6,
                Primitive::Text {
                    origin: [button.x + 8.0, button.y + 4.0],
                    text: label.into(),
                    color: p.text,
                },
            ));
        }
    }
    if let Some(button) = chrome.fullscreen {
        paint.output.push(item(
            clip,
            z + 5,
            Primitive::RoundedRect {
                rect: button,
                radius: 0.0,
                color: p.raised,
            },
        ));
        paint.output.push(item(
            clip,
            z + 6,
            Primitive::Text {
                origin: [button.x + 5.0, button.y + 5.0],
                text: if map.expanded { "COLLAPSE" } else { "EXPAND" }.into(),
                color: p.text,
            },
        ));
    }
    if map.frame {
        paint.output.push(item(
            clip,
            z + 4,
            Primitive::RoundedBorder {
                radius: 0.0,
                rect,
                width: map.theme.border_width.max(1.0),
                color: p.border,
            },
        ));
    }
    if map.frame {
        let steps = ((rect.width / 48.0).floor() as usize).clamp(2, 32);
        for index in 1..steps {
            let x = rect.x + rect.width * index as f32 / steps as f32;
            for y in [viewport.y, rect.y + rect.height - 7.0] {
                paint.output.push(item(
                    clip,
                    z + 5,
                    Primitive::Line {
                        from: [x, y],
                        to: [x, y + 6.0],
                        width: 1.0,
                        color: p.border,
                    },
                ));
            }
        }
    }
    if map.elevation_ruler {
        let height = (viewport.height - 110.0).max(60.0);
        let x = viewport.x + viewport.width - 32.0;
        let start = viewport.y + 70.0;
        for index in 0..=4 {
            let y = start + height * index as f32 / 4.0;
            let value = map.elevation_range[1]
                - (map.elevation_range[1] - map.elevation_range[0]) * index as f32 / 4.0;
            paint.output.push(item(
                clip,
                z + 5,
                Primitive::Line {
                    from: [x - 8.0, y],
                    to: [x, y],
                    width: 1.0,
                    color: p.muted,
                },
            ));
            paint.output.push(item(
                clip,
                z + 6,
                Primitive::Text {
                    origin: [x - 66.0, y - 7.0],
                    text: format!("{value:.0} {}", map.unit),
                    color: p.muted,
                },
            ));
        }
    }
    if !map.readouts.is_empty() {
        let panel_height = map.readouts.len() as f32 * 29.0 + 20.0;
        let y0 = viewport.y + viewport.height - 42.0 - panel_height;
        let panel = ClipRect {
            x: viewport.x + 10.0,
            y: y0,
            width: 170.0,
            height: panel_height,
        };
        paint.output.push(item(
            clip,
            z + 5,
            Primitive::RoundedRect {
                rect: panel,
                radius: 0.0,
                color: p.raised,
            },
        ));
        for (index, readout) in map.readouts.iter().enumerate() {
            let y = y0 + 10.0 + index as f32 * 29.0;
            paint.output.push(item(
                clip,
                z + 6,
                Primitive::Text {
                    origin: [panel.x + 9.0, y],
                    text: readout.label.clone(),
                    color: p.muted,
                },
            ));
            paint.output.push(item(
                clip,
                z + 6,
                Primitive::Text {
                    origin: [panel.x + 100.0, y],
                    text: readout.value.clone(),
                    color: readout.tone.color_theme(&map.theme),
                },
            ));
            if let Some(progress) = readout.progress {
                paint.output.push(item(
                    clip,
                    z + 6,
                    Primitive::RoundedRect {
                        rect: ClipRect {
                            x: panel.x + 9.0,
                            y: y + 19.0,
                            width: 150.0 * progress,
                            height: 2.0,
                        },
                        radius: 0.0,
                        color: readout.tone.color_theme(&map.theme),
                    },
                ));
            }
        }
    }
    if let Some(footer) = &map.footer {
        paint.output.push(item(
            clip,
            z + 4,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: viewport.x,
                    y: viewport.y + viewport.height - 61.0,
                    width: viewport.width,
                    height: 29.0,
                },
                radius: 0.0,
                color: p.surface,
            },
        ));
        paint.output.push(item(
            clip,
            z + 5,
            Primitive::Text {
                origin: [viewport.x + 12.0, viewport.y + viewport.height - 52.0],
                text: footer.clone(),
                color: p.text,
            },
        ));
    }
    let state = paint.world.get::<TopoInteraction>(paint.entity);
    if map.telemetry {
        paint.output.push(item(
            clip,
            z + 4,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: viewport.x,
                    y: viewport.y + viewport.height - 32.0,
                    width: viewport.width,
                    height: 32.0,
                },
                radius: 0.0,
                color: p.surface,
            },
        ));
        let (yaw, pitch) = state
            .map(|s| (s.yaw.to_degrees().rem_euclid(360.0), s.pitch.to_degrees()))
            .unwrap_or((22.0, 30.0));
        paint.output.push(item(
            clip,
            z + 5,
            Primitive::Text {
                origin: [rect.x + 16.0, rect.y + rect.height - 26.0],
                text: format!("AZM {yaw:03.0}°   ELV {pitch:02.0}°"),
                color: p.muted,
            },
        ));
    }
    if map.show_labels
        && !map.zone_labels.is_empty()
        && paint
            .world
            .get::<crate::topography::TopoZonesVisible>(map.camera)
            .is_none_or(|state| state.0)
        && let (Some(projection), Some(transform)) = (
            paint.world.get::<Projection>(map.camera),
            paint.world.get::<Transform>(map.camera),
        )
        && let Some(projector) = TopoProjector::new(
            projection,
            transform,
            Vec2::new(viewport.width, viewport.height),
        )
    {
        let face = map.theme.typography.face(EvaFontRole::Mono);
        for label in &map.zone_labels {
            let Some(projected) = projector.project(label.world_position) else {
                continue;
            };
            if projected.x <= 16.0
                || projected.x >= viewport.width - 16.0
                || projected.y <= 14.0
                || projected.y >= viewport.height - 14.0
            {
                continue;
            }
            let origin = [
                viewport.x + projected.x - 60.0,
                viewport.y + projected.y - 5.0,
            ];
            let text = label.label.to_uppercase();
            let style = TextRenderStyle {
                font: Some(TextFont {
                    font: FontSource::list([
                        FontSource::Family(face.family.clone().into()),
                        FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
                    ]),
                    weight: FontWeight(face.weight),
                    ..TextFont::from_font_size(9.5 * map.theme.font_scale)
                }),
                line_height: Some(LineHeight::RelativeToFont(1.0)),
                letter_spacing: LetterSpacing::Px(0.76 * map.theme.font_scale),
                justify: Justify::Center,
                line_break: LineBreak::NoWrap,
                effect: None,
                horizontal_scale: 1.0,
                transform: None,
            };
            // The source keeps bare cartographic labels legible over contour
            // lines with a dark text shadow. Offset glyphs follow the same path.
            for offset in [[-1.0, 0.0], [1.0, 1.0]] {
                paint.output.push(item(
                    clip,
                    z + 6,
                    Primitive::TextWrapped {
                        origin: [origin[0] + offset[0], origin[1] + offset[1]],
                        text: text.clone(),
                        color: Rgba::new(0.0, 0.0, 0.0, 0.9),
                        max_width: 120.0,
                        wrap: false,
                        style: Some(style.clone()),
                    },
                ));
            }
            paint.output.push(item(
                clip,
                z + 7,
                Primitive::TextWrapped {
                    origin,
                    text,
                    color: label.color,
                    max_width: 120.0,
                    wrap: false,
                    style: Some(style),
                },
            ));
        }
    }
    if !paint
        .world
        .get::<crate::topography::TopoMarkersVisible>(map.camera)
        .is_none_or(|state| state.0)
        || map.tooltip == TopoTooltip::Off
    {
        return;
    }
    let selected = state.and_then(|state| {
        if map.tooltip == TopoTooltip::Hover {
            state
                .hovered_marker_id
                .as_deref()
                .filter(|id| map.markers.iter().any(|marker| marker.id == *id))
                .or_else(|| map.pinned_marker_id(state))
        } else {
            map.pinned_marker_id(state)
        }
    });
    let Some(marker) = selected.and_then(|id| map.markers.iter().find(|m| m.id == id)) else {
        return;
    };
    let (Some(projection), Some(transform)) = (
        paint.world.get::<Projection>(map.camera),
        paint.world.get::<Transform>(map.camera),
    ) else {
        return;
    };
    let Some(projector) = TopoProjector::new(
        projection,
        transform,
        Vec2::new(viewport.width, viewport.height),
    ) else {
        return;
    };
    let Some(projected) = projector.project(marker.world_position) else {
        return;
    };
    let width = 190.0_f32.min(viewport.width - 8.0);
    let x = (viewport.x + projected.x + 14.0)
        .clamp(viewport.x + 4.0, viewport.x + viewport.width - width - 4.0);
    let y = (viewport.y + projected.y - 65.0)
        .clamp(viewport.y + 4.0, viewport.y + viewport.height - 62.0);
    let box_rect = ClipRect {
        x,
        y,
        width,
        height: 54.0,
    };
    paint.output.push(item(
        clip,
        z + 7,
        Primitive::RoundedRect {
            rect: box_rect,
            radius: 0.0,
            color: p.raised,
        },
    ));
    paint.output.push(item(
        clip,
        z + 8,
        Primitive::RoundedBorder {
            rect: box_rect,
            radius: 0.0,
            width: 1.0,
            color: p.border,
        },
    ));
    paint.output.push(item(
        clip,
        z + 9,
        Primitive::Text {
            origin: [x + 9.0, y + 7.0],
            text: marker.label.clone(),
            color: marker.tone.color_theme(&map.theme),
        },
    ));
    if let Some(detail) = &marker.detail {
        paint.output.push(item(
            clip,
            z + 9,
            Primitive::Text {
                origin: [x + 9.0, y + 29.0],
                text: detail.clone(),
                color: p.muted,
            },
        ));
    }
}
