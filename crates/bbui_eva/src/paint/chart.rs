use super::*;
use crate::charts::{BarSpikePhase, ChartCurve, ChartKind, EvaChart};
use crate::{EvaFontRole, EvaPreset, EvaTheme};
use bbui_core::UiFocus;
use bbui_layout::UiLayoutResult;
use bbui_style::Theme;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bbui_widgets::actions::{
    measured_text_width_with_font, styled_text_primitive, widget_paint_theme,
};
use bevy_text::{FontSource, Justify, LetterSpacing, LineHeight, TextFont};

fn line(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    from: [f32; 2],
    to: [f32; 2],
    color: Rgba,
    width: f32,
) {
    output.push(item(
        clip,
        z,
        Primitive::Line {
            from,
            to,
            width,
            color,
        },
    ));
}

struct ChartTypeface<'a> {
    eva: &'a EvaTheme,
    ui: &'a Theme,
}

fn chart_heading_spec(theme: &EvaTheme, kind: ChartKind) -> (EvaFontRole, f32, f32) {
    if theme.preset == EvaPreset::Original {
        if kind == ChartKind::Area {
            (EvaFontRole::Action, 17.0, 0.68)
        } else {
            (EvaFontRole::Action, 21.0, -0.21)
        }
    } else {
        (EvaFontRole::Wide, 18.0, 0.9)
    }
}

impl ChartTypeface<'_> {
    fn label(
        &self,
        output: &mut Vec<DrawItem>,
        clip: ClipRect,
        z: i32,
        origin: [f32; 2],
        text: impl Into<String>,
        color: Rgba,
    ) {
        self.draw(
            output,
            clip,
            z,
            origin,
            text,
            color,
            EvaFontRole::Mono,
            10.5,
            0.42,
        );
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "text geometry and source role are independent inputs"
    )]
    fn draw(
        &self,
        output: &mut Vec<DrawItem>,
        clip: ClipRect,
        z: i32,
        origin: [f32; 2],
        text: impl Into<String>,
        color: Rgba,
        role: EvaFontRole,
        size: f32,
        spacing: f32,
    ) {
        let primitive = self.primitive(clip, origin, text.into(), color, role, size, spacing);
        output.push(item(clip, z, primitive));
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "text box geometry and source type role are independent inputs"
    )]
    fn draw_box(
        &self,
        output: &mut Vec<DrawItem>,
        clip: ClipRect,
        z: i32,
        box_origin: [f32; 2],
        box_width: f32,
        justify: Justify,
        text: impl Into<String>,
        color: Rgba,
        role: EvaFontRole,
        size: f32,
        spacing: f32,
    ) {
        let mut primitive =
            self.primitive(clip, box_origin, text.into(), color, role, size, spacing);
        if let Primitive::TextWrapped {
            max_width,
            style: Some(style),
            ..
        } = &mut primitive
        {
            *max_width = box_width.max(1.0);
            style.justify = justify;
        }
        output.push(item(clip, z, primitive));
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "text geometry and source role are independent inputs"
    )]
    fn primitive(
        &self,
        clip: ClipRect,
        origin: [f32; 2],
        text: String,
        color: Rgba,
        role: EvaFontRole,
        size: f32,
        spacing: f32,
    ) -> Primitive {
        let face = self.eva.typography.face(role);
        let mut primitive = styled_text_primitive(clip, origin, text, color, self.ui, false);
        if let Primitive::TextWrapped {
            style: Some(style), ..
        } = &mut primitive
        {
            style.font = Some(TextFont {
                font: FontSource::list([
                    FontSource::Family(face.family.clone().into()),
                    FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
                ]),
                weight: bevy_text::FontWeight(face.weight),
                ..TextFont::from_font_size(size * self.eva.font_scale)
            });
            style.line_height = Some(LineHeight::RelativeToFont(1.0));
            style.letter_spacing = LetterSpacing::Px(spacing * self.eva.font_scale);
        }
        primitive
    }
}

fn source_x_tick_step(kind: ChartKind, count: usize, plot_width: f32) -> usize {
    let spacing = match kind {
        ChartKind::Area => 72.0,
        ChartKind::Bar => 56.0,
        ChartKind::Line => 64.0,
    };
    let capacity = (plot_width / spacing).floor().max(2.0) as usize;
    count.div_ceil(capacity).max(1)
}

fn measure_chart_text(
    world: &mut World,
    theme: &EvaTheme,
    role: EvaFontRole,
    base_size: f32,
    base_spacing: f32,
    text: &str,
) -> f32 {
    let face = theme.typography.face(role);
    let size = base_size * theme.font_scale;
    let font = TextFont {
        font: FontSource::list([
            FontSource::Family(face.family.clone().into()),
            FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
        ]),
        weight: bevy_text::FontWeight(face.weight),
        ..TextFont::from_font_size(size)
    };
    measured_text_width_with_font(
        world,
        None,
        text,
        &font,
        LetterSpacing::Px(base_spacing * theme.font_scale),
        size,
    )
}

#[derive(Clone, Default)]
struct ChartHeaderWidths {
    title: f32,
    japanese: f32,
    status: Vec<(f32, f32)>,
    tags: Vec<f32>,
    ranges: Vec<f32>,
}

impl ChartHeaderWidths {
    fn original_header(
        &self,
        chart: &EvaChart,
        width: f32,
    ) -> Option<crate::charts::OriginalChartHeader> {
        let title_width = if chart.annotations.title.is_some() {
            self.title
                + if chart.annotations.title_jp.is_some() {
                    self.japanese + 10.0
                } else {
                    0.0
                }
                + 24.0
        } else {
            0.0
        };
        let status_width = self
            .status
            .iter()
            .map(|(label, value)| label + value + 27.0)
            .fold(0.0_f32, f32::max);
        chart.original_plate_header_with_widths(width, title_width, status_width)
    }
}

#[derive(Component)]
pub(crate) struct ChartHeaderMeasureCache {
    preset: EvaPreset,
    kind: ChartKind,
    typography: crate::EvaTypography,
    font_scale: f32,
    title: Option<String>,
    japanese: Option<String>,
    status: Vec<crate::charts::ChartStatusLine>,
    tags: Vec<String>,
    ranges: Vec<crate::charts::ChartRangeOption>,
    widths: ChartHeaderWidths,
}

impl ChartHeaderMeasureCache {
    pub(crate) fn range_widths(&self, chart: &EvaChart) -> Option<&[f32]> {
        self.matches(chart).then_some(self.widths.ranges.as_slice())
    }

    fn matches(&self, chart: &EvaChart) -> bool {
        self.preset == chart.theme.preset
            && self.kind == chart.kind
            && self.typography == chart.theme.typography
            && self.font_scale == chart.theme.font_scale
            && self.title == chart.annotations.title
            && self.japanese == chart.annotations.title_jp
            && self.status == chart.status
            && self.tags == chart.annotations.tags
            && self.ranges == chart.range_options
    }

    pub(crate) fn original_header(
        &self,
        chart: &EvaChart,
        width: f32,
    ) -> Option<crate::charts::OriginalChartHeader> {
        if self.matches(chart) {
            self.widths.original_header(chart, width)
        } else {
            chart.original_plate_header(width)
        }
    }
}

fn measured_chart_header(world: &mut World, entity: Entity) -> ChartHeaderWidths {
    let Some(chart) = world.get::<EvaChart>(entity) else {
        return ChartHeaderWidths::default();
    };
    if let Some(cached) = world.get::<ChartHeaderMeasureCache>(entity)
        && cached.matches(chart)
    {
        return cached.widths.clone();
    }
    let theme = chart.theme.clone();
    let kind = chart.kind;
    let title = chart.annotations.title.clone();
    let japanese = chart.annotations.title_jp.clone();
    let status = chart.status.clone();
    let tags = chart.annotations.tags.clone();
    let ranges = chart.range_options.clone();
    let (role, size, spacing) = chart_heading_spec(&theme, kind);
    let title_width = title
        .as_deref()
        .filter(|_| {
            japanese.is_some() || (theme.preset == EvaPreset::Original && kind != ChartKind::Area)
        })
        .map_or(0.0, |title| {
            measure_chart_text(world, &theme, role, size, spacing, title)
        });
    let japanese_width = if theme.preset == EvaPreset::Original && kind != ChartKind::Area {
        japanese.as_deref().map_or(0.0, |japanese| {
            measure_chart_text(world, &theme, EvaFontRole::Mincho, 13.0, 0.0, japanese)
        })
    } else {
        0.0
    };
    let status_widths = status
        .iter()
        .map(|line| {
            let (role, label_size, label_spacing, value_size, value_spacing) =
                if theme.preset == EvaPreset::Original && kind != ChartKind::Area {
                    (EvaFontRole::Action, 10.0, 0.2, 15.0, -0.15)
                } else {
                    (EvaFontRole::Wide, 11.5, 0.0, 11.5, 0.0)
                };
            (
                measure_chart_text(
                    world,
                    &theme,
                    role,
                    label_size,
                    label_spacing,
                    &format!("{}:", line.label),
                ),
                measure_chart_text(world, &theme, role, value_size, value_spacing, &line.value),
            )
        })
        .collect();
    let tag_widths = if kind == ChartKind::Bar {
        tags.iter()
            .map(|tag| {
                let (role, size, spacing) = if theme.preset == EvaPreset::Original {
                    (EvaFontRole::Action, 12.0, 0.24)
                } else {
                    (EvaFontRole::Wide, 11.5, 0.0)
                };
                measure_chart_text(world, &theme, role, size, spacing, tag) + 16.0
            })
            .collect()
    } else {
        Vec::new()
    };
    let range_widths = ranges
        .iter()
        .map(|range| measure_chart_text(world, &theme, EvaFontRole::Mono, 11.0, 0.88, &range.label))
        .collect();
    let widths = ChartHeaderWidths {
        title: title_width,
        japanese: japanese_width,
        status: status_widths,
        tags: tag_widths,
        ranges: range_widths,
    };
    world.entity_mut(entity).insert(ChartHeaderMeasureCache {
        preset: theme.preset,
        kind,
        typography: theme.typography,
        font_scale: theme.font_scale,
        title,
        japanese,
        status,
        tags,
        ranges,
        widths: widths.clone(),
    });
    widths
}

fn stroke(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    points: [[f32; 2]; 4],
    color: Rgba,
    gradient: Option<[Rgba; 2]>,
) {
    output.push(item(
        clip,
        z,
        if let Some([start_color, end_color]) = gradient {
            Primitive::BezierGradient {
                points,
                width: 2.0,
                start_color,
                end_color,
            }
        } else {
            Primitive::Bezier {
                points,
                width: 2.0,
                color,
            }
        },
    ));
}

fn cubic_linear(a: [f32; 2], b: [f32; 2]) -> [[f32; 2]; 4] {
    let dx = (b[0] - a[0]) / 3.0;
    let dy = (b[1] - a[1]) / 3.0;
    [a, [a[0] + dx, a[1] + dy], [b[0] - dx, b[1] - dy], b]
}

fn monotone_tangents(values: &[f32]) -> Vec<f32> {
    let slopes: Vec<_> = values.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let mut tangents = vec![0.0; values.len()];
    tangents[0] = slopes[0];
    tangents[values.len() - 1] = slopes[slopes.len() - 1];
    for index in 1..values.len() - 1 {
        let left = slopes[index - 1];
        let right = slopes[index];
        tangents[index] = if left * right <= 0.0 {
            0.0
        } else {
            (left + right) * 0.5
        };
    }
    for (index, slope) in slopes.iter().copied().enumerate() {
        if slope == 0.0 {
            tangents[index] = 0.0;
            tangents[index + 1] = 0.0;
            continue;
        }
        let a = tangents[index] / slope;
        let b = tangents[index + 1] / slope;
        let h = a * a + b * b;
        if h > 9.0 {
            let k = 3.0 / h.sqrt();
            tangents[index] = k * a * slope;
            tangents[index + 1] = k * b * slope;
        }
    }
    tangents
}

fn area_points(
    values: &[f32],
    index: usize,
    plot: ClipRect,
    max: f32,
    curve: ChartCurve,
    tangents: &[f32],
) -> [[f32; 2]; 4] {
    let last = (values.len() - 1) as f32;
    let x0 = plot.x + plot.width * index as f32 / last;
    let x1 = plot.x + plot.width * (index + 1) as f32 / last;
    let y = |value: f32| plot.y + plot.height * (1.0 - (value / max).clamp(0.0, 1.0));
    let a = [x0, y(values[index])];
    let b = [x1, y(values[index + 1])];
    match curve {
        ChartCurve::Linear => cubic_linear(a, b),
        ChartCurve::Step => cubic_linear(a, [x1, a[1]]),
        ChartCurve::Natural => {
            let dx = (x1 - x0) / 3.0;
            let scale = -plot.height / max;
            let left = tangents[index] * scale;
            let right = tangents[index + 1] * scale;
            [
                a,
                [x0 + dx, a[1] + left / 3.0],
                [x1 - dx, b[1] - right / 3.0],
                b,
            ]
        }
    }
}

fn bar_spike_sample(
    chart: &EvaChart,
    index: usize,
    count: usize,
    base: f32,
    max: f32,
) -> (f32, f32, bool) {
    let Some(spike) = chart.spike else {
        return (base, base, false);
    };
    let reach = 0.94 + ((index * 37) % 11) as f32 / 80.0;
    let goal = reach * max;
    match spike.phase {
        BarSpikePhase::Rest => (base, base, false),
        BarSpikePhase::Rising { elapsed_ms } => {
            let stagger = (150.0 / count.saturating_sub(1).max(1) as f32).min(26.0);
            let since = elapsed_ms - index as f32 * stagger;
            let progress = (since / 150.0).clamp(0.0, 1.0);
            (
                base + (goal - base) * progress,
                base + (goal - base) * progress,
                (150.0..190.0).contains(&since),
            )
        }
        BarSpikePhase::Live { tick } => {
            let jitter = if tick == 0 {
                0.5
            } else {
                let x = (index as f64 * 12.9898 + tick as f64 * 78.233).sin() * 43758.5453;
                (x - x.floor()) as f32
            };
            (goal * (1.0 + (jitter - 0.5) * 0.07), goal, false)
        }
    }
}

pub(crate) fn paint_eva_chart(paint: &mut PaintEntityContext<'_>) {
    let rect = ClipRect::from(paint.rect);
    if !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width < 120.0
        || rect.height < 90.0
    {
        return;
    }
    if paint
        .world
        .get::<EvaChart>(paint.entity)
        .is_none_or(|chart| chart.validate().is_err())
    {
        return;
    }
    let header_widths = measured_chart_header(paint.world, paint.entity);
    let Some(chart) = paint.world.get::<EvaChart>(paint.entity) else {
        return;
    };
    let palette = chart.theme.palette;
    let clip = paint.clip;
    let z = paint.z;
    let focused = paint
        .world
        .get_resource::<UiFocus>()
        .and_then(|focus| focus.state(paint.world.get::<UiLayoutResult>(paint.entity)?.window))
        .is_some_and(|state| state.focused == Some(paint.entity));
    let ui_theme = widget_paint_theme(paint.world, paint.entity);
    let output = &mut *paint.output;
    let typeface = ChartTypeface {
        eva: &chart.theme,
        ui: &ui_theme,
    };
    let original_plate = header_widths.original_header(chart, rect.width);
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect,
            radius: chart.theme.corner_radius,
            color: palette.surface,
        },
    ));
    output.push(item(
        clip,
        z + 1,
        Primitive::RoundedBorder {
            rect,
            radius: chart.theme.corner_radius,
            width: chart.theme.border_width + if focused { 1.0 } else { 0.0 },
            color: if focused {
                palette.live
            } else {
                palette.border
            },
        },
    ));
    if let Some(title) = &chart.annotations.title {
        let (role, size, spacing) = chart_heading_spec(&chart.theme, chart.kind);
        if original_plate.is_some() {
            let plate_width = (header_widths.title
                + if chart.annotations.title_jp.is_some() {
                    header_widths.japanese + 10.0
                } else {
                    0.0
                }
                + 24.0)
                .min((rect.width - 16.0).max(1.0));
            let plate = ClipRect {
                x: rect.x + 8.0,
                y: rect.y + 5.0,
                width: plate_width,
                height: 34.0,
            };
            output.push(item(
                clip,
                z + 2,
                Primitive::RoundedBorder {
                    rect: plate,
                    radius: 8.0,
                    width: 7.0,
                    color: palette.caution.with_alpha(0.2),
                },
            ));
            output.push(item(
                clip,
                z + 3,
                Primitive::RoundedBorder {
                    rect: plate,
                    radius: 8.0,
                    width: 3.0,
                    color: palette.caution,
                },
            ));
        }
        typeface.draw(
            output,
            clip,
            z + 4,
            if original_plate.is_some() {
                [rect.x + 20.0, rect.y + 12.0]
            } else {
                [rect.x + 8.0, rect.y + 5.0]
            },
            title.clone(),
            if original_plate.is_some() {
                palette.caution
            } else {
                palette.text
            },
            role,
            size,
            spacing,
        );
        if let Some(japanese) = &chart.annotations.title_jp {
            let x = if original_plate.is_some() {
                rect.x + 30.0 + header_widths.title
            } else {
                rect.x + 18.0 + header_widths.title
            };
            typeface.draw(
                output,
                clip,
                z + 4,
                [
                    x,
                    rect.y + if original_plate.is_some() { 16.0 } else { 5.0 },
                ],
                japanese.clone(),
                if original_plate.is_some() {
                    palette.caution.with_alpha(0.8)
                } else {
                    palette.live
                },
                EvaFontRole::Mincho,
                13.0,
                0.0,
            );
        }
    }
    if let Some(description) = &chart.annotations.description {
        let source_plate = original_plate.is_some();
        typeface.draw(
            output,
            clip,
            z + 4,
            if let Some(layout) = original_plate {
                [rect.x + 20.0, rect.y + 5.0 + layout.description_top]
            } else {
                [rect.x + 8.0, rect.y + 24.0]
            },
            description.clone(),
            if source_plate {
                palette.caution
            } else {
                palette.muted
            },
            if source_plate {
                EvaFontRole::Action
            } else if chart.theme.preset == EvaPreset::Original {
                EvaFontRole::Mono
            } else {
                EvaFontRole::Wide
            },
            if source_plate { 13.0 } else { 12.0 },
            if source_plate { 0.26 } else { 0.0 },
        );
    }
    for (index, option) in chart.range_options.iter().enumerate() {
        let [x, y, width, height] = chart.range_button_bounds_with_widths(
            [rect.x, rect.y],
            [rect.width, rect.height],
            index,
            Some(&header_widths.ranges),
        );
        let bounds = ClipRect {
            x,
            y,
            width,
            height,
        };
        let selected = chart.range_points.unwrap_or(chart.labels.len()) == option.points;
        output.push(item(
            clip,
            z + 2,
            Primitive::RoundedRect {
                rect: bounds,
                radius: 0.0,
                color: if selected {
                    if chart.theme.preset == EvaPreset::Original {
                        palette.live
                    } else {
                        palette.text
                    }
                } else {
                    palette.surface
                },
            },
        ));
        output.push(item(
            clip,
            z + 3,
            Primitive::RoundedBorder {
                rect: bounds,
                radius: 0.0,
                width: 1.0,
                color: palette.border,
            },
        ));
        typeface.draw_box(
            output,
            clip,
            z + 4,
            [x + 4.0, y + 7.0],
            (width - 8.0).max(1.0),
            Justify::Center,
            option.label.clone(),
            if selected {
                if chart.theme.preset == EvaPreset::Original {
                    palette.background
                } else {
                    palette.surface
                }
            } else {
                palette.muted
            },
            EvaFontRole::Mono,
            11.0,
            0.88,
        );
    }
    for (index, status) in chart.status.iter().enumerate() {
        if let Some(layout) = original_plate {
            let (label_width, value_width) = header_widths.status[index];
            let width = (label_width + value_width + 27.0).min((rect.width - 16.0).max(1.0));
            let bounds = ClipRect {
                x: rect.x + rect.width - width - 8.0,
                y: rect.y + 5.0 + layout.status_top + index as f32 * 32.0,
                width,
                height: 26.0,
            };
            let tone = palette.tone(status.tone);
            output.push(item(
                clip,
                z + 2,
                Primitive::RoundedBorder {
                    rect: bounds,
                    radius: 7.0,
                    width: 6.0,
                    color: tone.with_alpha(0.2),
                },
            ));
            output.push(item(
                clip,
                z + 3,
                Primitive::RoundedBorder {
                    rect: bounds,
                    radius: 7.0,
                    width: 2.5,
                    color: tone,
                },
            ));
            typeface.draw(
                output,
                clip,
                z + 4,
                [bounds.x + 8.0, bounds.y + 8.0],
                format!("{}:", status.label),
                tone,
                EvaFontRole::Action,
                10.0,
                0.2,
            );
            typeface.draw_box(
                output,
                clip,
                z + 4,
                [bounds.x + 14.0 + label_width, bounds.y + 5.0],
                (bounds.width - label_width - 22.0).max(1.0),
                Justify::Left,
                status.value.clone(),
                tone,
                EvaFontRole::Action,
                15.0,
                -0.15,
            );
            continue;
        }
        let (label_width, value_width) = header_widths.status[index];
        let width = label_width + value_width + 34.0;
        let preceding = header_widths.status[..index]
            .iter()
            .map(|(label, value)| label + value + 40.0)
            .sum::<f32>();
        let x = rect.x + rect.width - 8.0 - preceding - width;
        let top = rect.y
            + if chart.range_options.is_empty() {
                5.0
            } else {
                27.0
            };
        let bounds = ClipRect {
            x,
            y: top,
            width,
            height: 22.0,
        };
        output.push(item(
            clip,
            z + 2,
            Primitive::RoundedBorder {
                rect: bounds,
                radius: 6.0,
                width: 1.0,
                color: palette.border,
            },
        ));
        output.push(item(
            clip,
            z + 3,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: x + 8.0,
                    y: top + 8.0,
                    width: 6.0,
                    height: 6.0,
                },
                radius: 3.0,
                color: palette.tone(status.tone),
            },
        ));
        typeface.draw(
            output,
            clip,
            z + 4,
            [x + 20.0, top + 4.0],
            format!("{}:", status.label),
            palette.muted,
            EvaFontRole::Wide,
            11.5,
            0.0,
        );
        typeface.draw(
            output,
            clip,
            z + 4,
            [x + 26.0 + label_width, top + 4.0],
            status.value.clone(),
            palette.text,
            EvaFontRole::Wide,
            11.5,
            0.0,
        );
    }
    let [x, y, width, height] = chart.plot_bounds_with_original_header(
        [rect.x, rect.y],
        [rect.width, rect.height],
        original_plate,
    );
    let plot = ClipRect {
        x,
        y,
        width,
        height,
    };
    let start = chart.visible_start();
    let count = chart.labels.len() - start;
    let max = chart.y_max(start);
    let y = |value: f32| plot.y + plot.height * (1.0 - (value / max).clamp(0.0, 1.0));
    let original_line = chart.kind == ChartKind::Line && chart.theme.preset == EvaPreset::Original;
    let divisions = if chart.kind == ChartKind::Line {
        chart.ticks
    } else {
        4
    };
    for index in 0..=divisions {
        let yy = plot.y + plot.height * index as f32 / divisions as f32;
        if !original_line {
            line(
                output,
                clip,
                z + 2,
                [plot.x, yy],
                [plot.x + plot.width, yy],
                palette.grid,
                1.0,
            );
        }
        if chart.axes {
            typeface.label(
                output,
                clip,
                z + 3,
                [rect.x + 5.0, yy - 7.0],
                chart.formatted_y(max * (divisions - index) as f32 / divisions as f32),
                palette.muted,
            );
        }
    }
    if original_line {
        for index in 0..=4 {
            let x = plot.x + plot.width * index as f32 / 4.0;
            line(
                output,
                clip,
                z + 2,
                [x, plot.y - 6.0],
                [x, plot.y + plot.height],
                palette.live.with_alpha(0.28),
                1.0,
            );
        }
        for column in 0..8 {
            let x = plot.x + (column as f32 + 0.5) * plot.width / 8.0;
            for row in 1..=divisions {
                let yy = plot.y + row as f32 * plot.height / divisions as f32;
                line(
                    output,
                    clip,
                    z + 2,
                    [x - 4.0, yy],
                    [x + 4.0, yy],
                    palette.live.with_alpha(0.25),
                    1.0,
                );
                line(
                    output,
                    clip,
                    z + 2,
                    [x, yy - 4.0],
                    [x, yy + 4.0],
                    palette.live.with_alpha(0.25),
                    1.0,
                );
            }
        }
        line(
            output,
            clip,
            z + 3,
            [plot.x - 8.0, plot.y - 6.0],
            [plot.x - 8.0, plot.y + plot.height],
            palette.caution,
            1.0,
        );
        for tick in 0..=divisions * 4 {
            let yy = plot.y + plot.height * tick as f32 / (divisions * 4) as f32;
            line(
                output,
                clip,
                z + 3,
                [plot.x - 12.0, yy],
                [plot.x - 8.0, yy],
                palette.caution,
                1.0,
            );
        }
        line(
            output,
            clip,
            z + 3,
            [plot.x - 8.0, plot.y + plot.height],
            [plot.x + plot.width, plot.y + plot.height],
            palette.caution,
            1.0,
        );
    }
    if let Some(limit) = chart.limit.filter(|value| value.is_finite()) {
        let yy = y(limit);
        for section in 0..((plot.width / 12.0) as usize) {
            let x = plot.x + section as f32 * 12.0;
            line(
                output,
                clip,
                z + 4,
                [x, yy],
                [(x + 6.0).min(plot.x + plot.width), yy],
                palette.danger,
                1.0,
            );
        }
        if (chart.theme.preset != crate::EvaPreset::Original || chart.alarm_visible)
            && chart
                .series
                .iter()
                .any(|series| series.values[start..].iter().any(|value| *value >= limit))
        {
            let widths = chart
                .alarm_labels
                .iter()
                .map(|text| {
                    (text.chars().count() as f32 * 8.0 + 12.0)
                        .max(54.0)
                        .min((plot.width - 10.0).max(30.0))
                })
                .collect::<Vec<_>>();
            let total_width = widths.iter().sum::<f32>()
                + chart.alarm_labels.len().saturating_sub(1) as f32 * 4.0;
            let horizontal = total_width <= plot.width - 10.0;
            let mut next_x = plot.x + plot.width - total_width - 5.0;
            for (index, text) in chart.alarm_labels.iter().enumerate() {
                let box_width = widths[index];
                let box_x = if horizontal {
                    let x = next_x;
                    next_x += box_width + 4.0;
                    x
                } else {
                    plot.x + plot.width - box_width - 5.0
                };
                let box_y = plot.y + 3.0 + if horizontal { 0.0 } else { index as f32 * 20.0 };
                let bounds = ClipRect {
                    x: box_x,
                    y: box_y,
                    width: box_width,
                    height: 17.0,
                };
                output.push(item(
                    clip,
                    z + 8,
                    Primitive::RoundedRect {
                        rect: bounds,
                        radius: chart.theme.corner_radius.min(2.0),
                        color: palette.surface.mix(palette.danger, 0.14),
                    },
                ));
                output.push(item(
                    clip,
                    z + 9,
                    Primitive::RoundedBorder {
                        rect: bounds,
                        radius: chart.theme.corner_radius.min(2.0),
                        width: 1.0,
                        color: palette.danger,
                    },
                ));
                let visible_chars = ((box_width - 12.0) / 8.0).floor().max(1.0) as usize;
                typeface.label(
                    output,
                    clip,
                    z + 10,
                    [box_x + 6.0, box_y + 1.0],
                    text.chars().take(visible_chars).collect::<String>(),
                    palette.danger,
                );
            }
        }
    }
    match chart.kind {
        ChartKind::Line => {
            for series in &chart.series {
                let color = series.color.unwrap_or(palette.tone(series.tone));
                let values = &series.values[start..];
                let tangents = if chart.curve == ChartCurve::Natural {
                    monotone_tangents(values)
                } else {
                    Vec::new()
                };
                for index in 0..count - 1 {
                    let gradient = series.gradient.map(|[first, last]| {
                        [
                            first.mix(last, index as f32 / (count - 1) as f32),
                            first.mix(last, (index + 1) as f32 / (count - 1) as f32),
                        ]
                    });
                    let x0 = plot.x + plot.width * index as f32 / (count - 1) as f32;
                    let x1 = plot.x + plot.width * (index + 1) as f32 / (count - 1) as f32;
                    let a = [x0, y(values[index])];
                    let b = [x1, y(values[index + 1])];
                    match chart.curve {
                        ChartCurve::Linear => {
                            stroke(output, clip, z + 7, cubic_linear(a, b), color, gradient)
                        }
                        ChartCurve::Step => {
                            let mid = [x1, a[1]];
                            stroke(output, clip, z + 7, cubic_linear(a, mid), color, gradient);
                            stroke(
                                output,
                                clip,
                                z + 7,
                                cubic_linear(mid, b),
                                color,
                                gradient.map(|[_, end]| [end, end]),
                            );
                        }
                        ChartCurve::Natural => {
                            let dx = (x1 - x0) / 3.0;
                            let scale = -plot.height / max;
                            let left = tangents[index] * scale;
                            let right = tangents[index + 1] * scale;
                            stroke(
                                output,
                                clip,
                                z + 7,
                                [
                                    a,
                                    [x0 + dx, a[1] + left * dx / (x1 - x0)],
                                    [x1 - dx, b[1] - right * dx / (x1 - x0)],
                                    b,
                                ],
                                color,
                                gradient,
                            );
                        }
                    }
                }
                if chart.dots {
                    for (index, value) in values.iter().enumerate() {
                        let x = plot.x + plot.width * index as f32 / (count - 1) as f32;
                        let yy = y(*value);
                        let marker_color = series.gradient.map_or(color, |[first, last]| {
                            first.mix(last, index as f32 / (count - 1) as f32)
                        });
                        output.push(item(
                            clip,
                            z + 8,
                            Primitive::Ellipse {
                                rect: ClipRect {
                                    x: x - 2.5,
                                    y: yy - 2.5,
                                    width: 5.0,
                                    height: 5.0,
                                },
                                color: marker_color,
                            },
                        ));
                    }
                }
            }
        }
        ChartKind::Bar => {
            let original = chart.theme.preset == EvaPreset::Original;
            let cell = plot.width / count as f32;
            let group_width = if original {
                cell + 0.6
            } else {
                (cell * 0.72).max(2.0)
            };
            if original {
                let guides = (plot.width / 36.0).ceil() as usize;
                for index in 0..=guides {
                    let x = plot.x + index as f32 * 36.0;
                    line(
                        output,
                        clip,
                        z + 3,
                        [x, plot.y + 16.0],
                        [x, plot.y + plot.height],
                        palette.live.with_alpha(0.14),
                        1.0,
                    );
                }
                let top_ticks = (plot.width / 9.0).floor() as usize;
                for index in 0..top_ticks {
                    if index % 12 == 11 {
                        continue;
                    }
                    let x = plot.x + 4.0 + index as f32 * 9.0;
                    line(
                        output,
                        clip,
                        z + 4,
                        [x, plot.y],
                        [x, plot.y + if index % 6 == 0 { 11.0 } else { 8.0 }],
                        palette.caution,
                        1.0,
                    );
                }
            }
            for index in 0..count {
                let mut bottom = 0.0;
                let base_total = chart
                    .series
                    .iter()
                    .map(|series| series.values[start + index])
                    .sum::<f32>();
                let (total, threshold_total, strike) =
                    bar_spike_sample(chart, index, count, base_total, max);
                if strike {
                    output.push(item(
                        clip,
                        z + 9,
                        Primitive::RoundedRect {
                            rect: ClipRect {
                                x: plot.x + cell * index as f32,
                                y: plot.y,
                                width: cell,
                                height: plot.height * 0.08,
                            },
                            radius: 0.0,
                            color: palette.text.with_alpha(0.92),
                        },
                    ));
                }
                if original && chart.highlight.contains(&(start + index)) {
                    let capsule_height = 15.0;
                    let capsule_count = ((total / max) * (plot.height / capsule_height))
                        .round()
                        .max(1.0) as usize;
                    for capsule in 0..capsule_count {
                        let cap = ClipRect {
                            x: plot.x + cell * index as f32 + cell * 0.06,
                            y: plot.y + plot.height - (capsule + 1) as f32 * capsule_height + 2.0,
                            width: (cell * 0.88).max(1.0),
                            height: capsule_height - 4.0,
                        };
                        output.push(item(
                            clip,
                            z + 8,
                            Primitive::RoundedRect {
                                rect: cap,
                                radius: (capsule_height - 4.0) * 0.5,
                                color: palette.caution,
                            },
                        ));
                    }
                    continue;
                }
                for (series_index, series) in chart.series.iter().enumerate() {
                    let base_value = series.values[start + index];
                    let value = if base_total > 0.0 {
                        base_value * total / base_total
                    } else {
                        total / chart.series.len() as f32
                    };
                    let from = if chart.stacked { bottom } else { 0.0 };
                    let to = from + value;
                    let x = plot.x
                        + cell * index as f32
                        + if original {
                            -0.3
                        } else {
                            (cell - group_width) * 0.5
                        }
                        + if chart.stacked {
                            0.0
                        } else {
                            group_width * series_index as f32 / chart.series.len() as f32
                        };
                    let width = if chart.stacked {
                        group_width
                    } else {
                        group_width / chart.series.len() as f32 - 1.0
                    };
                    let top = y(to);
                    let height = (y(from) - top).max(0.0);
                    let highlighted = chart
                        .alert
                        .is_some_and(|threshold| threshold_total >= threshold)
                        || chart
                            .warn
                            .is_some_and(|threshold| threshold_total >= threshold)
                        || chart.highlight.contains(&(start + index));
                    let color = if chart
                        .alert
                        .is_some_and(|threshold| threshold_total >= threshold)
                    {
                        palette.danger
                    } else if chart
                        .warn
                        .is_some_and(|threshold| threshold_total >= threshold)
                        || chart.highlight.contains(&(start + index))
                    {
                        palette.caution
                    } else {
                        series.color.unwrap_or(palette.tone(series.tone))
                    };
                    let bar_rect = ClipRect {
                        x,
                        y: top,
                        width: width.max(1.0),
                        height,
                    };
                    let radius = if original {
                        0.0
                    } else {
                        chart.theme.corner_radius.min(3.0)
                    };
                    let primitive = if !highlighted {
                        if let Some([first, last]) = series.gradient {
                            Primitive::RoundedLinearGradient {
                                rect: bar_rect,
                                radius,
                                stops: vec![(0.0, first), (1.0, last)],
                            }
                        } else if original {
                            Primitive::RoundedLinearGradient {
                                rect: bar_rect,
                                radius: 0.0,
                                stops: vec![
                                    (0.0, color.mix(palette.text, 0.16)),
                                    (1.0, color.mix(palette.background, 0.22)),
                                ],
                            }
                        } else {
                            Primitive::RoundedRect {
                                rect: bar_rect,
                                radius,
                                color,
                            }
                        }
                    } else {
                        Primitive::RoundedRect {
                            rect: bar_rect,
                            radius,
                            color,
                        }
                    };
                    output.push(item(clip, z + 7, primitive));
                    if chart.stacked {
                        bottom = to;
                    }
                }
            }
            if original {
                let bottom_ticks = (plot.width / 6.0).floor() as usize;
                for index in 0..=bottom_ticks {
                    let x = plot.x + index as f32 * 6.0;
                    line(
                        output,
                        clip,
                        z + 8,
                        [x, plot.y + plot.height],
                        [
                            x,
                            plot.y + plot.height + if index % 5 == 0 { 8.0 } else { 4.0 },
                        ],
                        palette.live,
                        1.0,
                    );
                }
            }
        }
        ChartKind::Area => {
            let totals = (start..chart.labels.len())
                .map(|sample| {
                    chart
                        .series
                        .iter()
                        .map(|series| series.values[sample])
                        .sum::<f32>()
                })
                .collect::<Vec<_>>();
            for series_index in (0..chart.series.len()).rev() {
                let series = &chart.series[series_index];
                let values = (0..count)
                    .map(|sample| {
                        let raw = if chart.stacked {
                            chart.series[..=series_index]
                                .iter()
                                .map(|layer| layer.values[start + sample])
                                .sum::<f32>()
                        } else {
                            series.values[start + sample]
                        };
                        if chart.expanded && totals[sample] > 0.0 {
                            raw / totals[sample] * 100.0
                        } else {
                            raw
                        }
                    })
                    .collect::<Vec<_>>();
                let tangents = if chart.curve == ChartCurve::Natural {
                    monotone_tangents(&values)
                } else {
                    Vec::new()
                };
                let color = series.color.unwrap_or(palette.tone(series.tone));
                let [fill_top, fill_bottom] = series.gradient.unwrap_or([color, color]);
                let top_color = if chart.stacked {
                    fill_top
                } else {
                    fill_top.with_alpha(fill_top.3 * 0.7)
                };
                let bottom_color = if chart.stacked {
                    fill_bottom
                } else {
                    fill_bottom.with_alpha(fill_bottom.3 * 0.08)
                };
                for index in 0..count - 1 {
                    let points = area_points(&values, index, plot, max, chart.curve, &tangents);
                    let gradient = series.gradient.map(|[first, last]| {
                        [
                            first.mix(last, index as f32 / (count - 1) as f32),
                            first.mix(last, (index + 1) as f32 / (count - 1) as f32),
                        ]
                    });
                    output.push(item(
                        clip,
                        z + 6,
                        Primitive::BezierArea {
                            points,
                            baseline_y: plot.y + plot.height,
                            top_color,
                            bottom_color,
                        },
                    ));
                    stroke(output, clip, z + 7, points, color, gradient);
                    if chart.curve == ChartCurve::Step {
                        let x = points[3][0];
                        line(
                            output,
                            clip,
                            z + 7,
                            [x, points[3][1]],
                            [x, y(values[index + 1])],
                            color,
                            2.0,
                        );
                    }
                }
            }
        }
    }
    if let Some(sample) = chart.hovered_sample.filter(|sample| *sample >= start) {
        let index = sample - start;
        let x = plot.x + plot.width * index as f32 / (count - 1) as f32;
        line(
            output,
            clip,
            z + 9,
            [x, plot.y],
            [x, plot.y + plot.height],
            palette.muted.with_alpha(0.65),
            1.0,
        );
        let tooltip_width = 138.0;
        let tooltip_height = 28.0 + chart.series.len() as f32 * 17.0;
        let tooltip_x = (x + 9.0)
            .min(rect.x + rect.width - tooltip_width - 6.0)
            .max(rect.x + 6.0);
        let tooltip_y = (plot.y + 8.0).min(rect.y + rect.height - tooltip_height - 6.0);
        let tooltip = ClipRect {
            x: tooltip_x,
            y: tooltip_y,
            width: tooltip_width,
            height: tooltip_height,
        };
        output.push(item(
            clip,
            z + 10,
            Primitive::RoundedRect {
                rect: tooltip,
                radius: chart.theme.corner_radius.min(4.0),
                color: palette.surface,
            },
        ));
        output.push(item(
            clip,
            z + 11,
            Primitive::RoundedBorder {
                rect: tooltip,
                radius: chart.theme.corner_radius.min(4.0),
                width: chart.theme.border_width.max(1.0),
                color: palette.border,
            },
        ));
        typeface.draw(
            output,
            clip,
            z + 12,
            [tooltip_x + 8.0, tooltip_y + 5.0],
            chart.labels[sample].clone(),
            palette.muted,
            EvaFontRole::Mono,
            11.5,
            0.69,
        );
        let expanded_total = if chart.kind == ChartKind::Area && chart.expanded {
            let total = chart
                .series
                .iter()
                .map(|series| series.values[sample])
                .sum::<f32>();
            if total > 0.0 { total } else { 1.0 }
        } else {
            1.0
        };
        for (series_index, series) in chart.series.iter().enumerate() {
            let value = if chart.kind == ChartKind::Area && chart.expanded {
                series.values[sample] / expanded_total * 100.0
            } else {
                series.values[sample]
            };
            typeface.label(
                output,
                clip,
                z + 12,
                [
                    tooltip_x + 8.0,
                    tooltip_y + 22.0 + series_index as f32 * 17.0,
                ],
                format!("{} {}", series.label, chart.formatted_y(value)),
                series.color.unwrap_or(palette.tone(series.tone)),
            );
        }
    }
    let tick_step = source_x_tick_step(chart.kind, count, plot.width);
    for index in (0..count).step_by(tick_step) {
        let x = plot.x + plot.width * index as f32 / (count - 1) as f32;
        let tick = &chart.labels[start + index];
        let width = (plot.width * tick_step as f32 / (count - 1) as f32).clamp(20.0, 90.0);
        let label_x = (x - if index == 0 { 0.0 } else { width * 0.5 })
            .max(if chart.axes {
                plot.x + 4.0
            } else {
                rect.x + 6.0
            })
            .min(rect.x + rect.width - width - 6.0);
        typeface.draw_box(
            output,
            clip,
            z + 8,
            [label_x, plot.y + plot.height + 7.0],
            width,
            if index == 0 {
                Justify::Left
            } else {
                Justify::Center
            },
            tick.clone(),
            palette.muted,
            EvaFontRole::Mono,
            10.5,
            0.42,
        );
    }
    if chart.kind == ChartKind::Bar && !chart.annotations.tags.is_empty() {
        let mut x = rect.x + 8.0;
        let y = plot.y + plot.height + 18.0;
        for (index, tag) in chart.annotations.tags.iter().enumerate() {
            let width = header_widths.tags[index];
            let bounds = ClipRect {
                x,
                y,
                width,
                height: 22.0,
            };
            output.push(item(
                clip,
                z + 8,
                Primitive::RoundedBorder {
                    rect: bounds,
                    radius: if chart.theme.preset == EvaPreset::Original {
                        7.0
                    } else {
                        6.0
                    },
                    width: if chart.theme.preset == EvaPreset::Original {
                        2.5
                    } else {
                        1.0
                    },
                    color: if chart.theme.preset == EvaPreset::Original {
                        palette.caution
                    } else {
                        palette.border
                    },
                },
            ));
            let (role, size, spacing, color) = if chart.theme.preset == EvaPreset::Original {
                (EvaFontRole::Action, 12.0, 0.24, palette.caution)
            } else {
                (EvaFontRole::Wide, 11.5, 0.0, palette.muted)
            };
            typeface.draw(
                output,
                clip,
                z + 9,
                [x + 8.0, y + 1.0],
                tag.clone(),
                color,
                role,
                size,
                spacing,
            );
            x += width + 8.0;
        }
    }
    if chart.legend {
        let footer_rows = usize::from(chart.annotations.footer.is_some())
            + usize::from(chart.annotations.footer_note.is_some());
        for (index, series) in chart.series.iter().enumerate() {
            let x = plot.x + index as f32 * 105.0;
            let yy = rect.y + rect.height
                - match footer_rows {
                    2 => 60.0,
                    1 => 44.0,
                    _ => 22.0,
                };
            output.push(item(
                clip,
                z + 8,
                Primitive::RoundedRect {
                    rect: ClipRect {
                        x,
                        y: yy + 3.0,
                        width: 9.0,
                        height: 9.0,
                    },
                    radius: 1.0,
                    color: series.color.unwrap_or(palette.tone(series.tone)),
                },
            ));
            typeface.draw(
                output,
                clip,
                z + 8,
                [x + 14.0, yy],
                series.label.clone(),
                palette.muted,
                EvaFontRole::Mono,
                11.0,
                0.66,
            );
        }
    }
    if let Some(footer) = &chart.annotations.footer {
        typeface.draw(
            output,
            clip,
            z + 8,
            [
                rect.x + 8.0,
                rect.y + rect.height
                    - if chart.annotations.footer_note.is_some() {
                        36.0
                    } else {
                        19.0
                    },
            ],
            footer.clone(),
            palette.text,
            if chart.theme.preset == EvaPreset::Original {
                EvaFontRole::Action
            } else {
                EvaFontRole::Wide
            },
            13.0,
            if chart.theme.preset == EvaPreset::Original {
                0.26
            } else {
                0.0
            },
        );
    }
    if let Some(note) = &chart.annotations.footer_note {
        typeface.draw(
            output,
            clip,
            z + 8,
            [rect.x + 8.0, rect.y + rect.height - 18.0],
            note.clone(),
            palette.muted,
            if chart.theme.preset == EvaPreset::Original {
                EvaFontRole::Mono
            } else {
                EvaFontRole::Wide
            },
            11.5,
            0.0,
        );
    }
}

#[cfg(test)]
mod source_curve_tests {
    use super::{
        ChartHeaderMeasureCache, ChartTypeface, PaintEntityContext, bar_spike_sample,
        measured_chart_header, monotone_tangents, paint_eva_chart, source_x_tick_step,
    };
    use crate::{
        EvaFontRole, EvaPreset, EvaTheme, EvaTone,
        charts::{BarSpike, BarSpikePhase, ChartKind, ChartSeries, ChartStatusLine, EvaChart},
    };
    use bbui_layout::Rect;
    use bbui_render::{ClipRect, Primitive};
    use bbui_style::{Rgba, Theme, ThemeKind};
    use bevy_ecs::change_detection::DetectChanges;
    use bevy_ecs::prelude::World;
    use bevy_text::Justify;

    #[test]
    fn x_axis_tick_density_uses_each_published_chart_spacing() {
        assert_eq!(source_x_tick_step(ChartKind::Area, 90, 630.0), 12);
        assert_eq!(source_x_tick_step(ChartKind::Area, 24, 320.0), 6);
        assert_eq!(source_x_tick_step(ChartKind::Bar, 24, 320.0), 5);
        assert_eq!(source_x_tick_step(ChartKind::Line, 24, 320.0), 5);
        assert_eq!(source_x_tick_step(ChartKind::Area, 24, 120.0), 12);
    }

    #[test]
    fn chart_header_measurements_survive_data_updates_and_invalidate_on_text_changes() {
        let mut chart = EvaChart::new(
            ChartKind::Line,
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("LINK", vec![50.0, 75.0], EvaTone::Live)],
        )
        .unwrap();
        chart.annotations.title = Some("LINK MONITOR".into());
        chart.status = vec![ChartStatusLine::new("UNIT", "KESTREL-04", EvaTone::Live)];
        let mut world = World::new();
        let entity = world.spawn(chart).id();
        let first = measured_chart_header(&mut world, entity);
        assert!(first.title > 0.0 && first.status[0].1 > 0.0);
        let initial_tick = world
            .entity(entity)
            .get_ref::<ChartHeaderMeasureCache>()
            .unwrap()
            .last_changed();
        world
            .get_mut::<EvaChart>(entity)
            .unwrap()
            .set_values(0, vec![20.0, 30.0])
            .unwrap();
        let second = measured_chart_header(&mut world, entity);
        assert_eq!(first.title, second.title);
        assert_eq!(first.status, second.status);
        assert_eq!(
            world
                .entity(entity)
                .get_ref::<ChartHeaderMeasureCache>()
                .unwrap()
                .last_changed(),
            initial_tick
        );
        world.get_mut::<EvaChart>(entity).unwrap().annotations.title =
            Some("LONGER LINK MONITOR".into());
        let third = measured_chart_header(&mut world, entity);
        assert!(third.title > first.title);
    }

    #[test]
    fn bar_tag_measurements_follow_shaped_text_and_invalidate_on_tag_change() {
        let mut chart = EvaChart::new(
            ChartKind::Bar,
            EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark),
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("CORE", vec![50.0, 75.0], EvaTone::Live)],
        )
        .unwrap();
        chart.annotations.tags = vec!["CORE".into(), "出力".into()];
        let mut world = World::new();
        let entity = world.spawn(chart).id();
        let first = measured_chart_header(&mut world, entity);
        assert_eq!(first.tags.len(), 2);
        assert!(first.tags[0] > 16.0 && first.tags[1] > 16.0);
        world.get_mut::<EvaChart>(entity).unwrap().annotations.tags[1] = "補助出力".into();
        let second = measured_chart_header(&mut world, entity);
        assert_eq!(second.tags[0], first.tags[0]);
        assert!(second.tags[1] > first.tags[1]);
    }

    #[test]
    fn chart_range_label_measurement_updates_with_host_options() {
        let mut chart = EvaChart::new(
            ChartKind::Area,
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("LINK", vec![50.0, 75.0], EvaTone::Live)],
        )
        .unwrap();
        chart.range_options = vec![crate::charts::ChartRangeOption::new("24", 2)];
        let mut world = World::new();
        let entity = world.spawn(chart).id();
        let first = measured_chart_header(&mut world, entity);
        assert!(first.ranges[0] > 0.0);
        world.get_mut::<EvaChart>(entity).unwrap().range_options[0].label = "240".into();
        let second = measured_chart_header(&mut world, entity);
        assert!(second.ranges[0] > first.ranges[0]);
    }

    #[test]
    fn original_line_header_paints_source_sized_title_and_status_plates() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let mut chart = EvaChart::new(
            ChartKind::Line,
            theme,
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("LINK", vec![50.0, 75.0], EvaTone::Live)],
        )
        .unwrap();
        chart.annotations.title = Some("LINK MONITOR".into());
        chart.annotations.title_jp = Some("回線監視".into());
        chart.status = vec![ChartStatusLine::new("UNIT", "KESTREL-04", EvaTone::Live)];
        let mut world = World::new();
        world.insert_resource(Theme::default());
        let entity = world.spawn(chart).id();
        let rect = Rect::new(0.0, 0.0, 374.0, 265.0);
        let clip = ClipRect::from(rect);
        let mut items = Vec::new();
        paint_eva_chart(&mut PaintEntityContext {
            world: &mut world,
            entity,
            rect,
            clip,
            z: 1,
            output: &mut items,
        });
        assert!(items.iter().any(|item| matches!(
            item.primitive,
            Primitive::RoundedBorder {
                radius: 8.0,
                width: 3.0,
                ..
            }
        )));
        assert!(items.iter().any(|item| matches!(
            item.primitive,
            Primitive::RoundedBorder {
                radius: 7.0,
                width: 2.5,
                ..
            }
        )));
        assert!(items.iter().any(|item| matches!(
            &item.primitive,
            Primitive::TextWrapped { text, style: Some(style), .. }
                if text == "LINK MONITOR" && style.font.as_ref().is_some_and(|font| font.font_size == bevy_text::FontSize::Px(21.0))
        )));
    }

    #[test]
    fn narrow_original_header_uses_the_same_measured_wrap_for_plot_and_pointer() {
        let mut chart = EvaChart::new(
            ChartKind::Line,
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("LINK", vec![50.0, 75.0], EvaTone::Live)],
        )
        .unwrap();
        chart.annotations.title = Some("LINK MONITOR".into());
        chart.annotations.title_jp = Some("回線監視".into());
        chart.status = vec![ChartStatusLine::new("UNIT", "KESTREL-04", EvaTone::Live)];
        let mut world = World::new();
        let entity = world.spawn(chart).id();
        let measured = measured_chart_header(&mut world, entity);
        let chart = world.get::<EvaChart>(entity).unwrap();
        let header = world.get::<ChartHeaderMeasureCache>(entity).unwrap();
        let wide = header.original_header(chart, 374.0).unwrap();
        let narrow = header.original_header(chart, 260.0).unwrap();
        assert!(narrow.height > wide.height);
        assert!(measured.title > 0.0 && measured.status[0].1 > 0.0);
        let plot = chart.plot_bounds_with_original_header([0.0, 0.0], [260.0, 300.0], Some(narrow));
        assert_eq!(plot[1], narrow.height);
    }

    #[test]
    fn chart_text_boxes_align_shaped_glyphs_inside_explicit_widths() {
        let eva = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let ui = Theme::default();
        let typeface = ChartTypeface { eva: &eva, ui: &ui };
        let clip = ClipRect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 200.0,
        };
        let mut items = Vec::new();
        for justify in [Justify::Center, Justify::Right] {
            typeface.draw_box(
                &mut items,
                clip,
                1,
                [40.0, 10.0],
                120.0,
                justify,
                "測定 01",
                Rgba(1.0, 1.0, 1.0, 1.0),
                EvaFontRole::Mono,
                10.5,
                0.42,
            );
        }
        for (item, justify) in items.iter().zip([Justify::Center, Justify::Right]) {
            let Primitive::TextWrapped {
                origin,
                max_width,
                style: Some(style),
                ..
            } = &item.primitive
            else {
                panic!("chart label must use a retained text box");
            };
            assert_eq!(*origin, [40.0, 10.0]);
            assert_eq!(*max_width, 120.0);
            assert_eq!(style.justify, justify);
        }
    }

    #[test]
    fn sharp_natural_chart_changes_do_not_overshoot_samples() {
        let values = [0.0, 100.0, 101.0, 102.0, 10.0, 0.0];
        let tangents = monotone_tangents(&values);
        for index in 0..values.len() - 1 {
            let a = values[index];
            let b = values[index + 1];
            let p1 = a + tangents[index] / 3.0;
            let p2 = b - tangents[index + 1] / 3.0;
            for step in 0..=20 {
                let t = step as f32 / 20.0;
                let u = 1.0 - t;
                let y = u * u * u * a + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * b;
                assert!(y >= a.min(b) - 0.001 && y <= a.max(b) + 0.001);
            }
        }
    }

    #[test]
    fn source_bar_spike_strikes_at_landing_and_keeps_landed_level_in_live_phase() {
        let mut chart = EvaChart::new(
            ChartKind::Bar,
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("CORE", vec![40.0, 60.0], EvaTone::Live)],
        )
        .expect("fixed source fixture is valid");
        chart.spike = Some(BarSpike {
            scale: 2.8,
            phase: BarSpikePhase::sample_source(150.0, 2, false),
        });
        let (height, shown, strike) = bar_spike_sample(&chart, 0, 2, 40.0, 168.0);
        assert!((height - 157.92).abs() < 0.001);
        assert_eq!(height, shown);
        assert!(strike);
        chart.spike = Some(BarSpike {
            scale: 2.8,
            phase: BarSpikePhase::sample_source(216.0, 2, false),
        });
        let (height, shown, strike) = bar_spike_sample(&chart, 0, 2, 40.0, 168.0);
        assert_eq!(height, shown);
        assert!(!strike);
        chart.spike = Some(BarSpike {
            scale: 2.8,
            phase: BarSpikePhase::sample_source(341.0, 2, true),
        });
        let (height, shown, strike) = bar_spike_sample(&chart, 0, 2, 40.0, 168.0);
        assert_eq!(height, shown);
        assert!(!strike);
    }
}
