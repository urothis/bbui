//! Cards, disclosures, and state readouts assembled from native BBUI widgets.
use crate::gpu_paint::AlarmTapeMode;

use super::disclosures::{DisclosureKind, EvaDisclosure};
use super::{EvaContent, EvaFontRole, EvaPreset, EvaTheme, EvaTone, EvaVisuals, plate, rgb};
use bbui_core::UiLiveRegion;
use bbui_layout::{UiAlign, UiEdges, UiLength};
use bbui_render::{ClipRect, Primitive};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bbui_widgets::{
    AlertSeverity, DataField, NumericGrid, StatusIndicator, UiBorderEffect, UiEdgeGlow,
    UiTextEffects, UiVisualEffects, WidgetNode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CardVariant {
    #[default]
    Episode,
    Monolith,
    Vote,
}

pub fn card(
    theme: &EvaTheme,
    title: impl Into<String>,
    content: impl IntoIterator<Item = WidgetNode>,
    variant: CardVariant,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let title = title.into();
    let tone = match variant {
        CardVariant::Episode => EvaTone::Live,
        CardVariant::Monolith => EvaTone::Neutral,
        CardVariant::Vote => EvaTone::Secondary,
    };
    let mut title_style = UiInlineStyle::default();
    title_style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.accent.unwrap_or(theme.palette.tone(tone))),
    );
    title_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(
            if variant == CardVariant::Monolith {
                18.0
            } else {
                12.0
            } * theme.font_scale,
        ),
    );
    let mut children = vec![WidgetNode::label(title.clone()).with_style(title_style)];
    children.extend(content);
    plate(theme, tone, children, visuals).with_accessible_name(title)
}

pub fn collapsible(
    theme: &EvaTheme,
    id: impl Into<String>,
    title: impl Into<String>,
    expanded: bool,
    content: impl IntoIterator<Item = WidgetNode>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    collapsible_with_japanese(theme, id, "", title, expanded, content, visuals)
}

/// Source Collapsible header with a separate Japanese eyebrow and reveal label.
pub fn collapsible_with_japanese(
    theme: &EvaTheme,
    id: impl Into<String>,
    japanese: impl Into<String>,
    title: impl Into<String>,
    expanded: bool,
    content: impl IntoIterator<Item = WidgetNode>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let title = title.into();
    let mut style = UiInlineStyle::default();
    style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(visuals.background.unwrap_or(theme.palette.surface)),
    );
    style.set(
        UiStyleProperty::BorderColor,
        UiStyleValue::Color(visuals.border.unwrap_or(theme.palette.border)),
    );
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(theme.border_width),
    );
    style.set(
        UiStyleProperty::CornerRadius,
        UiStyleValue::Scalar(theme.corner_radius),
    );
    let region = WidgetNode::column(content)
        .with_role("region")
        .with_accessible_name(format!("{title} content"));
    WidgetNode::panel(title, expanded, [region])
        .with_key(id)
        .with_style(style)
        .with_padding(UiEdges {
            left: 14.0 * theme.density,
            top: 76.0 * theme.density,
            right: 14.0 * theme.density,
            bottom: 12.0 * theme.density,
        })
        .with_component(EvaDisclosure {
            theme: theme.clone(),
            visuals: visuals.clone(),
            kind: DisclosureKind::Collapsible {
                japanese: japanese.into(),
                reveal_label: "REVEAL".into(),
                conceal_label: "CONCEAL".into(),
            },
            exclusive: false,
        })
        .with_width(UiLength::Fill(1.0))
}

pub struct AccordionSection {
    pub id: String,
    pub number: String,
    pub title: String,
    pub japanese: String,
    pub expanded: bool,
    pub content: Vec<WidgetNode>,
}

/// Source numbered Accordion with optional multiple-open behavior.
pub fn accordion_with_japanese(
    theme: &EvaTheme,
    sections: impl IntoIterator<Item = AccordionSection>,
    multiple: bool,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let sections: Vec<_> = sections.into_iter().collect();
    let last = sections.len().saturating_sub(1);
    let mut seen_open = false;
    let panels = sections.into_iter().enumerate().map(|(index, section)| {
        let expanded = section.expanded && (multiple || !seen_open);
        seen_open |= expanded;
        let region = WidgetNode::column(section.content)
            .with_role("region")
            .with_accessible_name(format!("{} content", section.title));
        WidgetNode::panel(section.title, expanded, [region])
            .with_key(section.id)
            .with_padding(UiEdges {
                left: 52.0 * theme.density,
                top: 54.0 * theme.density,
                right: 14.0 * theme.density,
                bottom: 14.0 * theme.density,
            })
            .with_component(EvaDisclosure {
                theme: theme.clone(),
                visuals: visuals.clone(),
                kind: DisclosureKind::Accordion {
                    number: section.number,
                    japanese: section.japanese,
                    last: index == last,
                },
                exclusive: !multiple,
            })
            .with_width(UiLength::Fill(1.0))
    });
    let background = visuals.background.unwrap_or(theme.palette.surface);
    let border = visuals.border.unwrap_or(theme.palette.border);
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Background, UiStyleValue::Color(background));
    style.set(UiStyleProperty::BorderColor, UiStyleValue::Color(border));
    let border_effect = if visuals.gradient.len() >= 2 {
        UiBorderEffect::gradient(
            visuals.gradient.iter().copied(),
            2.0 * theme.density,
            theme.corner_radius,
        )
    } else {
        UiBorderEffect::solid(border, 2.0 * theme.density, theme.corner_radius)
    };
    WidgetNode::column(panels)
        .with_role("group")
        .with_style(style)
        .with_paint(Primitive::RoundedRect {
            rect: ClipRect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            radius: theme.corner_radius,
            color: background,
        })
        .with_visual_effects(UiVisualEffects {
            border: Some(border_effect),
            ..Default::default()
        })
        .with_gap(0.0)
        .with_width(UiLength::Fill(1.0))
}

pub fn accordion(
    theme: &EvaTheme,
    sections: impl IntoIterator<Item = (String, String, bool, Vec<WidgetNode>)>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    accordion_with_japanese(
        theme,
        sections
            .into_iter()
            .enumerate()
            .map(|(index, (id, title, expanded, content))| AccordionSection {
                id,
                number: format!("{:02}", index + 1),
                title,
                japanese: String::new(),
                expanded,
                content,
            }),
        false,
        visuals,
    )
}

pub fn alert(
    theme: &EvaTheme,
    severity: AlertSeverity,
    title: impl Into<String>,
    message: impl Into<String>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let japanese = match severity {
        AlertSeverity::Info => "通知",
        AlertSeverity::Success => "正常",
        AlertSeverity::Warning => "警戒",
        AlertSeverity::Error => "警報",
    };
    alert_with_label(theme, severity, japanese, title, message, visuals)
}

/// Source Alert layout: colored rail, Japanese mark, telop title, and mono copy.
/// The Japanese mark may be replaced for a product's own terminology.
pub fn alert_with_label(
    theme: &EvaTheme,
    severity: AlertSeverity,
    japanese: impl Into<String>,
    title: impl Into<String>,
    message: impl Into<String>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let japanese = japanese.into();
    let title = title.into();
    let message = message.into();
    let fui = theme.preset != EvaPreset::Original;
    let tone = EvaTone::from(severity);
    let emergency = severity == AlertSeverity::Error;
    let accent = visuals.accent.unwrap_or(theme.palette.tone(tone));
    let background = visuals.background.unwrap_or(if fui {
        theme.palette.raised
    } else {
        theme.palette.surface
    });
    let border = visuals.border.unwrap_or(if fui {
        if emergency {
            theme.palette.danger.with_alpha(0.32)
        } else {
            Rgba::TRANSPARENT
        }
    } else {
        accent
    });
    let mut card_style = UiInlineStyle::default();
    card_style.set(UiStyleProperty::Background, UiStyleValue::Color(background));
    card_style.set(UiStyleProperty::BorderColor, UiStyleValue::Color(border));
    card_style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(theme.border_width.max(1.0)),
    );
    card_style.set(
        UiStyleProperty::CornerRadius,
        UiStyleValue::Scalar(theme.corner_radius),
    );
    let mut rail_style = UiInlineStyle::default();
    rail_style.set(UiStyleProperty::Background, UiStyleValue::Color(accent));
    rail_style.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(1));
    let mut jp_style = UiInlineStyle::default();
    jp_style.set(UiStyleProperty::Foreground, UiStyleValue::Color(accent));
    jp_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(18.0 * theme.font_scale),
    );
    let mut title_style = UiInlineStyle::default();
    title_style.set(UiStyleProperty::Foreground, UiStyleValue::Color(accent));
    title_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(15.0 * theme.font_scale),
    );
    let mut message_style = UiInlineStyle::default();
    message_style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.foreground.unwrap_or(theme.palette.muted)),
    );
    message_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.0 * theme.font_scale),
    );
    let rail = WidgetNode::column([])
        .with_key("alert:rail")
        .with_style(rail_style)
        .with_width(UiLength::Px(
            if fui {
                2.0
            } else if emergency {
                22.0
            } else {
                10.0
            } * theme.density,
        ))
        .with_role("presentation")
        .with_paint(Primitive::RoundedRect {
            rect: ClipRect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            radius: 0.0,
            color: accent,
        });
    let rail = if emergency {
        rail.with_paint(crate::gpu_paint::primitive(
            crate::gpu_paint::EvaGpuPaint::AlarmTape {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
                mode: if fui {
                    AlarmTapeMode::HatchThin
                } else {
                    AlarmTapeMode::HatchWide
                },
                color: accent,
                field: if fui {
                    Rgba::TRANSPARENT
                } else {
                    theme.palette.background
                },
                phase: 0.0,
            },
        ))
        .with_component(crate::gpu_paint::EvaDirectPaint)
    } else {
        rail
    };
    let header = WidgetNode::row([
        WidgetNode::label(japanese)
            .with_key("alert:jp")
            .with_style(jp_style)
            .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
            .with_label_horizontal_scale(0.76),
        WidgetNode::label(title.clone())
            .with_key("alert:title")
            .with_style(title_style)
            .with_letter_spacing(if fui { 0.55 } else { 0.9 } * theme.font_scale)
            .with_font_face(theme.typography.face(EvaFontRole::Action).clone()),
    ])
    .with_gap(10.0 * theme.density);
    let body = WidgetNode::column([
        header,
        WidgetNode::label(message.clone())
            .with_key("alert:description")
            .with_style(message_style)
            .with_font_face(theme.typography.face(EvaFontRole::Mono).clone())
            .with_live_region(severity.live_region()),
    ])
    .with_padding(UiEdges {
        left: 14.0 * theme.density,
        right: 14.0 * theme.density,
        top: 11.0 * theme.density,
        bottom: 11.0 * theme.density,
    })
    .with_gap(4.0 * theme.density)
    .with_width(UiLength::Fill(1.0));
    let mut node = WidgetNode::row([rail, body])
        .with_role("alert")
        .with_accessible_name(format!("{title}: {message}"))
        .with_style(card_style)
        .with_width(UiLength::Fill(1.0));
    if !visuals.gradient.is_empty() {
        node = node.with_visual_effects(UiVisualEffects::default().with_border(
            UiBorderEffect::gradient(
                visuals.gradient.iter().copied(),
                theme.border_width.max(1.0),
                theme.corner_radius,
            ),
        ));
    }
    node
}

pub fn badge(
    theme: &EvaTheme,
    text: impl Into<String>,
    tone: EvaTone,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let variant = match tone {
        EvaTone::Nominal => BadgeVariant::Mint,
        EvaTone::Danger => BadgeVariant::Emergency,
        EvaTone::Secondary => BadgeVariant::Blue,
        _ => BadgeVariant::Default,
    };
    badge_variant(theme, text, variant, visuals)
}

/// The six treatments in the published `eu-badge` stylesheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeVariant {
    #[default]
    Default,
    Blue,
    Mint,
    Emergency,
    RedPlate,
    Monolith,
}

/// A single badge surface. Modern and Mono use the source's bare FUI text treatment.
pub fn badge_variant(
    theme: &EvaTheme,
    text: impl Into<String>,
    variant: BadgeVariant,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let text = text.into();
    let fui = theme.preset != EvaPreset::Original;
    let source_blue = match (theme.preset, theme.kind) {
        (EvaPreset::Original, ThemeKind::Light) => rgb(0x315f9d),
        (EvaPreset::Modern, ThemeKind::Light) => rgb(0x405494),
        (EvaPreset::Mono, ThemeKind::Light) => rgb(0x565656),
        _ => theme.palette.secondary,
    };
    let source_accent = match variant {
        BadgeVariant::Default => theme.palette.live,
        BadgeVariant::Blue => source_blue,
        BadgeVariant::Mint => theme.palette.nominal,
        BadgeVariant::Emergency | BadgeVariant::RedPlate => theme.palette.danger,
        BadgeVariant::Monolith => rgb(0xe6e4de),
    };
    let accent = visuals.accent.unwrap_or(source_accent);
    let border = visuals.border.unwrap_or(accent);
    let background = visuals.background.unwrap_or(match (fui, variant) {
        (true, _) => Rgba::TRANSPARENT,
        (_, BadgeVariant::Blue) => rgb(0x3a72d8).with_alpha(0.16),
        (_, BadgeVariant::RedPlate) => accent,
        (_, BadgeVariant::Monolith) => rgb(0x050505),
        _ => theme.palette.surface,
    });
    let source_foreground = match (fui, variant) {
        (true, BadgeVariant::Default) => theme.palette.live,
        (true, BadgeVariant::Blue) if theme.kind == ThemeKind::Light => source_blue,
        (true, BadgeVariant::Blue) => match theme.preset {
            EvaPreset::Modern => rgb(0x8f9bdc),
            EvaPreset::Mono => rgb(0xb4b4b4),
            EvaPreset::Original => source_blue,
        },
        (true, BadgeVariant::Mint) => theme.palette.muted,
        (true, BadgeVariant::Emergency | BadgeVariant::RedPlate) => theme.palette.danger,
        (true, BadgeVariant::Monolith) => theme.palette.text,
        (false, BadgeVariant::Blue) if theme.kind == ThemeKind::Dark => rgb(0x7cc0ff),
        (false, BadgeVariant::RedPlate) if theme.kind == ThemeKind::Dark => rgb(0x4a0700),
        (false, BadgeVariant::RedPlate) => rgb(0xffffff),
        (false, BadgeVariant::Monolith) => rgb(0xe6e4de),
        _ => accent,
    };
    let foreground = visuals.foreground.unwrap_or(
        if visuals.accent.is_some() && variant != BadgeVariant::RedPlate {
            accent
        } else {
            source_foreground
        },
    );
    let outlined = !fui || visuals.border.is_some() || !visuals.gradient.is_empty();
    let border_width = if outlined { 1.5 * theme.density } else { 0.0 };
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(foreground));
    style.set(UiStyleProperty::Background, UiStyleValue::Color(background));
    style.set(UiStyleProperty::BorderColor, UiStyleValue::Color(border));
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(border_width),
    );
    style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(0.0));
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(if fui { 10.0 } else { 12.0 } * theme.font_scale),
    );
    let mut effects = UiVisualEffects::default();
    if outlined {
        effects.border = Some(if visuals.gradient.is_empty() {
            UiBorderEffect::solid(border, border_width, 0.0)
        } else {
            UiBorderEffect::gradient(visuals.gradient.iter().copied(), border_width, 0.0)
        });
    }
    let source_emergency_glow = variant == BadgeVariant::Emergency
        && theme.preset == EvaPreset::Original
        && theme.kind == ThemeKind::Dark;
    if let Some(strength) = visuals
        .glow_strength
        .or((theme.glow_strength > 0.0).then_some(theme.glow_strength))
        .or(source_emergency_glow.then_some(0.55))
        .filter(|strength| *strength > 0.0)
    {
        effects.edge_glow = Some(
            UiEdgeGlow::solid(accent, if source_emergency_glow { 14.0 } else { 8.0 }, 0.0)
                .with_strength(strength.clamp(0.0, 1.0)),
        );
    }
    let mut node = WidgetNode::label(text.to_uppercase())
        .with_style(style)
        .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
        .with_letter_spacing(if fui { 1.0 } else { 0.96 } * theme.font_scale)
        .with_padding(if fui && !outlined {
            UiEdges::all(0.0)
        } else {
            UiEdges::horizontal_vertical(8.0 * theme.density, 4.0 * theme.density)
        })
        .with_accessible_name(text);
    if background != Rgba::TRANSPARENT {
        node = node.with_paint(Primitive::RoundedRect {
            rect: ClipRect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            radius: 0.0,
            color: background,
        });
    }
    if effects.border.is_some() || effects.edge_glow.is_some() {
        node = node.with_visual_effects(effects);
    }
    node
}

pub fn stat_tile(
    theme: &EvaTheme,
    label: impl Into<String>,
    value: impl Into<String>,
    unit: Option<&str>,
    caption: Option<&str>,
    tone: EvaTone,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let label = label.into();
    let value = value.into();
    data_field(
        theme,
        DataField {
            label: &label,
            value: &value,
            unit,
        },
        caption,
        tone,
        visuals,
    )
}

pub fn data_field(
    theme: &EvaTheme,
    field: DataField<'_>,
    caption: Option<&str>,
    tone: EvaTone,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let label = field.label;
    let mut children = Vec::with_capacity(3);
    let accent = visuals.accent.unwrap_or(theme.palette.tone(tone));
    let mut heading = UiInlineStyle::default();
    heading.set(UiStyleProperty::Foreground, UiStyleValue::Color(accent));
    heading.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(11.0 * theme.font_scale),
    );
    children.push(WidgetNode::label(label).with_style(heading));
    let mut number = UiInlineStyle::default();
    number.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(theme.palette.text),
    );
    number.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(24.0 * theme.font_scale),
    );
    let readout = field.readout();
    children.push(WidgetNode::label(readout.clone()).with_style(number));
    if let Some(caption) = caption {
        let mut style = UiInlineStyle::default();
        style.set(
            UiStyleProperty::Foreground,
            UiStyleValue::Color(theme.palette.muted),
        );
        style.set(
            UiStyleProperty::FontSize,
            UiStyleValue::Scalar(11.0 * theme.font_scale),
        );
        children.push(WidgetNode::label(caption).with_style(style));
    }
    plate(theme, tone, children, visuals).with_accessible_name(format!("{label}: {readout}"))
}

/// Published Stat Tile fields. Each field is optional, including the label and value.
/// Use `Some("")` for `caption` to reserve its source-sized line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StatTileOptions {
    pub label: Option<EvaContent>,
    pub label_jp: Option<EvaContent>,
    pub value: Option<EvaContent>,
    pub unit: Option<EvaContent>,
    pub caption: Option<EvaContent>,
    pub tone: EvaTone,
    /// Opt-in motion for `visuals.gradient`; omitted keeps a glyph gradient static.
    pub gradient_cycle_seconds: Option<f32>,
}

/// Source-shaped stat readout, without a frame or an unsolicited live region.
pub fn stat_tile_with(
    theme: &EvaTheme,
    options: &StatTileOptions,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let original = theme.preset == EvaPreset::Original;
    let label_face = theme.typography.face(if original {
        EvaFontRole::Action
    } else {
        EvaFontRole::Wide
    });
    let mut lines = Vec::with_capacity(3);
    if options.label.is_some() || options.label_jp.is_some() {
        let mut heading = Vec::with_capacity(2);
        if let Some(label) = &options.label {
            heading.push(label.styled_node(|text| {
                WidgetNode::label(text)
                    .with_style(readout_text(
                        visuals.foreground.unwrap_or(if original {
                            theme.palette.live
                        } else {
                            theme.palette.muted
                        }),
                        if original { 12.0 } else { 10.0 } * theme.font_scale,
                    ))
                    .with_font_face(label_face.clone())
                    .with_letter_spacing(
                        if original { 12.0 * 0.08 } else { 10.0 * 0.12 } * theme.font_scale,
                    )
            }));
        }
        if let Some(jp) = &options.label_jp {
            heading.push(jp.styled_node(|text| {
                WidgetNode::label(text)
                    .with_style(readout_text(
                        visuals.foreground.unwrap_or(theme.palette.muted),
                        if original { 10.0 } else { 9.0 } * theme.font_scale,
                    ))
                    .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
                    .with_letter_spacing(
                        if original { 10.0 * 0.08 } else { 9.0 * 0.12 } * theme.font_scale,
                    )
            }));
        }
        lines.push(
            WidgetNode::inline(heading)
                .with_gap(5.0 * theme.density)
                .with_height(UiLength::Px(14.0 * theme.density)),
        );
    }
    if options.value.is_some() || options.unit.is_some() {
        let mut value = Vec::with_capacity(2);
        let value_color = visuals
            .foreground
            .or(visuals.accent)
            .unwrap_or(match options.tone {
                EvaTone::Neutral => theme.palette.text,
                tone => sync_readout_color(theme, tone),
            });
        if let Some(readout) = &options.value {
            let mut style = readout_text(
                value_color,
                if original { 40.0 } else { 30.0 } * theme.font_scale,
            );
            if !original {
                style.set(UiStyleProperty::LineHeight, UiStyleValue::Scalar(1.05));
            }
            let mut value_node = readout.styled_node(|text| {
                WidgetNode::label(text)
                    .with_style(style)
                    .with_font_face(theme.typography.face(EvaFontRole::Display).clone())
                    .with_letter_spacing(
                        if original { 40.0 * 0.01 } else { 30.0 * -0.02 } * theme.font_scale,
                    )
            });
            if matches!(readout, EvaContent::Text(_))
                && let [first, second, third, fourth, ..] = visuals.gradient.as_slice()
            {
                value_node = value_node.with_text_effects(
                    UiTextEffects::gradient([*first, *second, *third, *fourth])
                        .with_cycle(options.gradient_cycle_seconds.unwrap_or(0.0)),
                );
            }
            value.push(value_node.with_height(UiLength::Px(
                if original { 42.0 } else { 36.0 } * theme.density,
            )));
        }
        if let Some(unit) = &options.unit {
            value.push(unit.styled_node(|text| {
                WidgetNode::label(text)
                    .with_style(readout_text(
                        visuals.foreground.unwrap_or(theme.palette.muted),
                        if original { 15.0 } else { 12.0 } * theme.font_scale,
                    ))
                    .with_font_face(label_face.clone())
            }));
        }
        lines.push(
            WidgetNode::inline(value)
                .with_align_items(UiAlign::Baseline)
                .with_gap(2.0 * theme.density)
                .with_height(UiLength::Px(
                    if original { 42.0 } else { 36.0 } * theme.density,
                )),
        );
    }
    if let Some(caption) = &options.caption {
        lines.push(caption.styled_node(|text| {
            WidgetNode::label(text)
                .with_style(readout_text(
                    visuals.foreground.unwrap_or(theme.palette.muted),
                    if original { 11.0 } else { 10.0 } * theme.font_scale,
                ))
                .with_font_face(theme.typography.face(EvaFontRole::Mono).clone())
                .with_height(UiLength::Px(12.0 * theme.density))
        }));
    }
    let name = [
        options.label.as_ref().and_then(EvaContent::as_text),
        options.label_jp.as_ref().and_then(EvaContent::as_text),
        options.value.as_ref().and_then(EvaContent::as_text),
        options.unit.as_ref().and_then(EvaContent::as_text),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" ");
    let node = WidgetNode::column(lines)
        .with_gap(if original { 2.0 } else { 4.0 } * theme.density)
        .with_padding(UiEdges {
            left: if original { 12.0 } else { 16.0 } * theme.density,
            top: if original { 8.0 } else { 12.0 } * theme.density,
            right: if original { 12.0 } else { 16.0 } * theme.density,
            bottom: if original { 9.0 } else { 12.0 } * theme.density,
        });
    if name.is_empty() {
        node
    } else {
        node.with_accessible_name(name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatusPlateOptions {
    pub tone: EvaTone,
    /// `None` uses the tone's published default word.
    pub label: Option<EvaContent>,
    /// Hide the default word, including when `label` is absent.
    pub hide_label: bool,
    pub label_jp: Option<EvaContent>,
    pub live: bool,
}

impl Default for StatusPlateOptions {
    fn default() -> Self {
        Self {
            tone: EvaTone::Neutral,
            label: None,
            hide_label: false,
            label_jp: None,
            live: true,
        }
    }
}

fn readout_text(color: bbui_style::Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style.set(UiStyleProperty::LineHeight, UiStyleValue::Scalar(1.0));
    style
}

fn sync_readout_color(theme: &EvaTheme, tone: EvaTone) -> bbui_style::Rgba {
    if theme.preset == EvaPreset::Mono && tone == EvaTone::Caution {
        theme.palette.caution.mix(theme.palette.background, 0.1)
    } else {
        theme.palette.tone(tone)
    }
}

/// A one-line state plate with source default words and opt-out live status.
pub fn status_plate_with(
    theme: &EvaTheme,
    options: &StatusPlateOptions,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let original = theme.preset == EvaPreset::Original;
    let label_face = theme.typography.face(if original {
        EvaFontRole::Action
    } else {
        EvaFontRole::Wide
    });
    let word = if options.hide_label {
        None
    } else {
        Some(options.label.clone().unwrap_or_else(|| {
            EvaContent::from(match options.tone {
                EvaTone::Nominal => "NOMINAL",
                EvaTone::Caution => "WARNING",
                EvaTone::Danger => "ALERT",
                _ => "STANDBY",
            })
        }))
    };
    let accent = visuals.accent.unwrap_or(match options.tone {
        EvaTone::Neutral => theme.palette.muted,
        tone => sync_readout_color(theme, tone),
    });
    let ink = visuals
        .foreground
        .unwrap_or(if options.tone == EvaTone::Danger {
            if original && theme.kind == ThemeKind::Dark {
                rgb(0x3a0603)
            } else {
                theme.palette.background
            }
        } else {
            accent
        });
    let mut pieces = Vec::with_capacity(2);
    if let Some(label) = &word {
        pieces.push(label.styled_node(|text| {
            WidgetNode::label(text)
                .with_style(readout_text(
                    ink,
                    if original { 15.0 } else { 10.0 } * theme.font_scale,
                ))
                .with_font_face(label_face.clone())
                .with_letter_spacing(1.2 * theme.font_scale)
        }));
    }
    if let Some(jp) = &options.label_jp {
        pieces.push(jp.styled_node(|text| {
            WidgetNode::label(text)
                .with_style(readout_text(
                    ink,
                    if original { 13.0 } else { 11.0 } * theme.font_scale,
                ))
                .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
                .with_letter_spacing(
                    if original { 13.0 * 0.08 } else { 11.0 * 0.12 } * theme.font_scale,
                )
        }));
    }
    let mut appearance = visuals.clone();
    appearance.border.get_or_insert(
        if !original && matches!(options.tone, EvaTone::Neutral | EvaTone::Nominal) {
            theme.palette.border
        } else if !original && options.tone == EvaTone::Caution {
            accent.mix(theme.palette.background, 0.35)
        } else {
            accent
        },
    );
    appearance
        .background
        .get_or_insert(if options.tone == EvaTone::Danger {
            accent
        } else {
            theme.palette.background.with_alpha(0.0)
        });
    let name = [
        word.as_ref().and_then(EvaContent::as_text),
        options.label_jp.as_ref().and_then(EvaContent::as_text),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ");
    let mut node = plate(
        &theme
            .clone()
            .with_border_width(if original { 2.0 } else { 1.0 } * theme.border_width),
        options.tone,
        [WidgetNode::inline(pieces).with_gap(6.0 * theme.density)],
        &appearance,
    )
    .with_padding(UiEdges {
        left: if original { 10.0 } else { 9.0 } * theme.density,
        top: 5.0 * theme.density,
        right: if original { 10.0 } else { 9.0 } * theme.density,
        bottom: if original { 4.0 } else { 5.0 } * theme.density,
    });
    if !name.is_empty() {
        node = node.with_accessible_name(name);
    }
    if options.live {
        node = node
            .with_role("status")
            .with_live_region(UiLiveRegion::polite());
    }
    node
}

pub fn numeric_grid<const R: usize, const F: usize>(
    theme: &EvaTheme,
    grid: &NumericGrid<'_, R, F>,
) -> WidgetNode {
    grid.view(8. * theme.density, "  ", |line| {
        WidgetNode::label(line)
            .with_style(readout_text(theme.palette.text, 12. * theme.font_scale))
            .with_font_face(theme.typography.face(EvaFontRole::Mono).clone())
    })
}

pub fn status_indicator(
    theme: &EvaTheme,
    status: StatusIndicator<'_>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    status.apply(status_plate_with(
        theme,
        &StatusPlateOptions {
            tone: EvaTone::from(status.severity),
            label: Some(status.label.to_owned().into()),
            live: false,
            ..Default::default()
        },
        visuals,
    ))
}

pub use super::status_plate;

#[cfg(test)]
mod source_readout_tests {
    use super::*;
    use bbui_style::ThemeKind;

    #[test]
    fn source_readout_slots_accept_native_widgets_without_turning_them_into_text() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let value = WidgetNode::button("Inspect").with_key("inspect-action");
        let tile = stat_tile_with(
            &theme,
            &StatTileOptions {
                label: Some("SYSTEM".into()),
                value: Some(value.into()),
                ..Default::default()
            },
            &EvaVisuals::default(),
        );
        assert_eq!(tile.accessible_name.as_deref(), Some("SYSTEM"));
        assert_eq!(
            tile.children[1].children[0].key.as_deref(),
            Some("inspect-action")
        );

        let plate = status_plate_with(
            &theme,
            &StatusPlateOptions {
                label: Some(WidgetNode::button("Acknowledge").into()),
                ..Default::default()
            },
            &EvaVisuals::default(),
        );
        assert_eq!(plate.children[0].children.len(), 1);
        assert!(matches!(
            plate.children[0].children[0].spec,
            bbui_widgets::WidgetSpec::Button { .. }
        ));

        let unlabeled = stat_tile_with(
            &theme,
            &StatTileOptions {
                value: Some(WidgetNode::button("Inspect only").into()),
                ..Default::default()
            },
            &EvaVisuals::default(),
        );
        assert!(unlabeled.accessible_name.is_none());
    }

    #[test]
    fn alert_uses_source_rail_and_live_description() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let node = alert(
            &theme,
            AlertSeverity::Error,
            "Emergency",
            "Pilot evacuation in progress",
            &EvaVisuals::default(),
        );
        assert_eq!(node.role.as_deref(), Some("alert"));
        assert_eq!(node.children[0].key.as_deref(), Some("alert:rail"));
        assert_eq!(
            node.children[0].layout.unwrap().size.width,
            UiLength::Px(22.0)
        );
        assert!(matches!(
            node.children[0]
                .component::<bbui_render::UiPaint>()
                .and_then(|paint| crate::gpu_paint::recipe(&paint.0)),
            Some(crate::gpu_paint::EvaGpuPaint::AlarmTape {
                mode: AlarmTapeMode::HatchWide,
                ..
            })
        ));
        assert!(matches!(
            &node.children[1].children[0].children[0].spec,
            bbui_widgets::WidgetSpec::Label { text, .. } if text == "警報"
        ));
        assert_eq!(
            node.children[1].children[1].live_region,
            Some(AlertSeverity::Error.live_region())
        );
    }

    #[test]
    fn collapsible_keeps_header_space_above_revealed_content() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let node = collapsible(
            &theme,
            "diagnostics",
            "DIAGNOSTICS",
            true,
            [WidgetNode::label("Content")],
            &EvaVisuals::default(),
        );
        assert_eq!(node.layout.map(|layout| layout.padding.top), Some(76.0));
        assert_eq!(node.layout.map(|layout| layout.padding.left), Some(14.0));
        let disclosure = node.component::<EvaDisclosure>().unwrap();
        assert_eq!(disclosure.header_height(), 64.0);
        assert!(matches!(
            disclosure.kind,
            DisclosureKind::Collapsible { .. }
        ));
    }

    #[test]
    fn accordion_single_mode_normalizes_initially_open_sections() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let sections = || {
            (0..2).map(|index| AccordionSection {
                id: format!("section-{index}"),
                number: format!("0{}", index + 1),
                title: format!("Section {index}"),
                japanese: String::new(),
                expanded: true,
                content: vec![],
            })
        };
        let single = accordion_with_japanese(&theme, sections(), false, &EvaVisuals::default());
        let multiple = accordion_with_japanese(&theme, sections(), true, &EvaVisuals::default());
        let expanded = |node: &WidgetNode| {
            node.children
                .iter()
                .map(|child| match &child.spec {
                    bbui_widgets::WidgetSpec::Panel { expanded, .. } => *expanded,
                    _ => panic!("accordion children must be panels"),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(expanded(&single), vec![true, false]);
        assert_eq!(expanded(&multiple), vec![true, true]);
    }

    #[test]
    fn source_badges_are_single_surfaces_with_distinct_variants() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let visuals = EvaVisuals::default();
        let variants = [
            BadgeVariant::Default,
            BadgeVariant::Blue,
            BadgeVariant::Mint,
            BadgeVariant::Emergency,
            BadgeVariant::RedPlate,
            BadgeVariant::Monolith,
        ];
        for variant in variants {
            let node = badge_variant(&theme, "sync state", variant, &visuals);
            assert!(node.children.is_empty(), "{variant:?} added a nested box");
            assert_eq!(node.accessible_name.as_deref(), Some("sync state"));
            assert_eq!(node.letter_spacing, Some(0.96));
            assert_eq!(
                node.style
                    .as_ref()
                    .and_then(|style| style.0.get(&UiStyleProperty::FontSize)),
                Some(&UiStyleValue::Scalar(12.0)),
            );
            assert!(
                node.visual_effects
                    .as_ref()
                    .and_then(|effects| effects.border.as_ref())
                    .is_some()
            );
        }
        let emergency = badge_variant(&theme, "ALERT", BadgeVariant::Emergency, &visuals);
        assert!(
            emergency
                .visual_effects
                .as_ref()
                .and_then(|effects| effects.edge_glow.as_ref())
                .is_some()
        );
        let no_glow = badge_variant(
            &theme,
            "ALERT",
            BadgeVariant::Emergency,
            &EvaVisuals {
                glow_strength: Some(0.0),
                ..Default::default()
            },
        );
        assert!(
            no_glow
                .visual_effects
                .as_ref()
                .and_then(|effects| effects.edge_glow.as_ref())
                .is_none()
        );
        let light = EvaTheme::new(EvaPreset::Original, ThemeKind::Light);
        let light_emergency = badge_variant(&light, "ALERT", BadgeVariant::Emergency, &visuals);
        assert!(
            light_emergency
                .visual_effects
                .as_ref()
                .and_then(|effects| effects.edge_glow.as_ref())
                .is_none()
        );
        let themed = theme.clone().with_glow_strength(0.4);
        let themed_blue = badge_variant(&themed, "READY", BadgeVariant::Blue, &visuals);
        assert!(
            themed_blue
                .visual_effects
                .as_ref()
                .and_then(|effects| effects.edge_glow.as_ref())
                .is_some()
        );
        let red = badge_variant(&theme, "DANGER", BadgeVariant::RedPlate, &visuals);
        assert_eq!(
            red.style
                .as_ref()
                .and_then(|style| style.0.get(&UiStyleProperty::Background)),
            Some(&UiStyleValue::Color(theme.palette.danger)),
        );
        let custom = badge_variant(
            &theme,
            "CUSTOM",
            BadgeVariant::Mint,
            &EvaVisuals {
                background: Some(rgb(0x123456)),
                gradient: vec![rgb(0x123456), rgb(0xabcdef)],
                ..Default::default()
            },
        );
        assert_eq!(
            custom
                .style
                .as_ref()
                .and_then(|style| style.0.get(&UiStyleProperty::Background)),
            Some(&UiStyleValue::Color(rgb(0x123456))),
        );
        assert!(
            custom
                .visual_effects
                .as_ref()
                .and_then(|effects| effects.border.as_ref())
                .is_some()
        );
        let recolored = badge_variant(
            &theme,
            "CUSTOM",
            BadgeVariant::Mint,
            &EvaVisuals {
                accent: Some(rgb(0x123456)),
                ..Default::default()
            },
        );
        assert_eq!(
            recolored
                .style
                .as_ref()
                .and_then(|style| style.0.get(&UiStyleProperty::Foreground)),
            Some(&UiStyleValue::Color(rgb(0x123456))),
        );
        let red_recolored = badge_variant(
            &theme,
            "CUSTOM",
            BadgeVariant::RedPlate,
            &EvaVisuals {
                accent: Some(rgb(0x123456)),
                ..Default::default()
            },
        );
        assert_eq!(
            red_recolored
                .style
                .as_ref()
                .and_then(|style| style.0.get(&UiStyleProperty::Background)),
            Some(&UiStyleValue::Color(rgb(0x123456))),
        );
        for preset in [EvaPreset::Modern, EvaPreset::Mono] {
            let theme = EvaTheme::new(preset, ThemeKind::Dark);
            for variant in variants {
                let bare = badge_variant(&theme, "READY", variant, &visuals);
                assert!(
                    bare.component::<bbui_render::UiPaint>().is_none(),
                    "{preset:?} {variant:?} has a fill"
                );
                assert!(
                    bare.visual_effects.is_none(),
                    "{preset:?} {variant:?} has an outline"
                );
                assert_eq!(
                    bare.style
                        .as_ref()
                        .and_then(|style| style.0.get(&UiStyleProperty::BorderWidth)),
                    Some(&UiStyleValue::Scalar(0.0)),
                );
                assert_eq!(bare.letter_spacing, Some(1.0));
                assert_eq!(
                    bare.style
                        .as_ref()
                        .and_then(|style| style.0.get(&UiStyleProperty::FontSize)),
                    Some(&UiStyleValue::Scalar(10.0)),
                );
            }
            let light = EvaTheme::new(preset, ThemeKind::Light);
            let blue = badge_variant(&light, "READY", BadgeVariant::Blue, &visuals);
            let expected = if preset == EvaPreset::Modern {
                rgb(0x405494)
            } else {
                rgb(0x565656)
            };
            assert_eq!(
                blue.style
                    .as_ref()
                    .and_then(|style| style.0.get(&UiStyleProperty::Foreground)),
                Some(&UiStyleValue::Color(expected)),
            );
        }
    }

    #[test]
    fn stat_tile_accepts_optional_source_fields_without_announcing_every_value() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let node = stat_tile_with(
            &theme,
            &StatTileOptions {
                label_jp: Some("同期".into()),
                unit: Some("%".into()),
                caption: Some(String::new().into()),
                ..Default::default()
            },
            &EvaVisuals::default(),
        );
        assert_eq!(node.children.len(), 3);
        assert_eq!(node.accessible_name.as_deref(), Some("同期 %"));
        assert!(node.live_region.is_none());
    }

    #[test]
    fn sync_readouts_use_published_tracking_and_number_line_height() {
        for (preset, label_spacing, value_spacing, value_line_height, plate_jp_spacing) in [
            (EvaPreset::Original, 0.96, 0.4, 1.0, 1.04),
            (EvaPreset::Modern, 1.2, -0.6, 1.05, 1.32),
        ] {
            let theme = EvaTheme::new(preset, ThemeKind::Dark);
            let stat = stat_tile_with(
                &theme,
                &StatTileOptions {
                    label: Some("SYNC RATIO".into()),
                    label_jp: Some("同期".into()),
                    value: Some("74.2".into()),
                    ..Default::default()
                },
                &EvaVisuals::default(),
            );
            let label = &stat.children[0].children[0];
            let value = &stat.children[1].children[0];
            assert!((label.letter_spacing.unwrap() - label_spacing).abs() < 0.001);
            assert!((value.letter_spacing.unwrap() - value_spacing).abs() < 0.001);
            assert_eq!(
                value
                    .style
                    .as_ref()
                    .and_then(|style| style.0.get(&UiStyleProperty::LineHeight)),
                Some(&UiStyleValue::Scalar(value_line_height)),
            );

            let plate = status_plate_with(
                &theme,
                &StatusPlateOptions {
                    label_jp: Some("警報".into()),
                    ..Default::default()
                },
                &EvaVisuals::default(),
            );
            let label = &plate.children[0].children[0];
            let japanese = &plate.children[0].children[1];
            assert!((label.letter_spacing.unwrap() - 1.2).abs() < 0.001);
            assert!((japanese.letter_spacing.unwrap() - plate_jp_spacing).abs() < 0.001);
        }
    }

    #[test]
    fn readout_foreground_override_reaches_child_text_and_alert_uses_source_ink() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let foreground = rgb(0x527fa1);
        let visuals = EvaVisuals {
            foreground: Some(foreground),
            accent: Some(rgb(0xe31c18)),
            ..Default::default()
        };
        let stat = stat_tile_with(
            &theme,
            &StatTileOptions {
                label: Some("SYNC".into()),
                label_jp: Some("同期".into()),
                value: Some("74".into()),
                unit: Some("%".into()),
                caption: Some("STABLE".into()),
                ..Default::default()
            },
            &visuals,
        );
        for node in [
            &stat.children[0].children[0],
            &stat.children[0].children[1],
            &stat.children[1].children[0],
            &stat.children[1].children[1],
            &stat.children[2],
        ] {
            assert_eq!(
                node.style
                    .as_ref()
                    .and_then(|style| style.0.get(&UiStyleProperty::Foreground)),
                Some(&UiStyleValue::Color(foreground)),
            );
        }
        let options = StatusPlateOptions {
            tone: EvaTone::Danger,
            label_jp: Some("警報".into()),
            ..Default::default()
        };
        let plate = status_plate_with(&theme, &options, &visuals);
        for node in &plate.children[0].children {
            assert_eq!(
                node.style
                    .as_ref()
                    .and_then(|style| style.0.get(&UiStyleProperty::Foreground)),
                Some(&UiStyleValue::Color(foreground)),
            );
        }
        let default_plate = status_plate_with(&theme, &options, &EvaVisuals::default());
        assert_eq!(
            default_plate.children[0].children[0]
                .style
                .as_ref()
                .and_then(|style| style.0.get(&UiStyleProperty::Foreground)),
            Some(&UiStyleValue::Color(rgb(0x3a0603))),
        );
    }

    #[test]
    fn mounted_stat_value_and_unit_share_shaped_text_baseline() {
        use bbui_core::{CorePlugin, UiChildren, UiNode};
        use bbui_layout::{
            LayoutPlugin, Rect, UiBaseline, UiLayoutNode, UiLayoutResult, UiLayoutRoot,
        };
        use bbui_style::StylePlugin;
        use bbui_text::TextPlugin;
        use bbui_widgets::{WidgetPlugin, WidgetTree};
        use bevy::app::App;

        let mut app = App::new();
        app.add_plugins((
            CorePlugin,
            StylePlugin,
            LayoutPlugin,
            TextPlugin,
            WidgetPlugin,
            crate::runtime::EvaPlugin,
        ));
        let window = app.world_mut().spawn_empty().id();
        let root = app
            .world_mut()
            .spawn((
                UiNode,
                UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 320.0, 120.0), 1.0),
                UiLayoutNode::column(0.0),
            ))
            .id();
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let tile = WidgetTree::new(stat_tile_with(
            &theme,
            &StatTileOptions {
                value: Some("89.2".into()),
                unit: Some("%".into()),
                ..Default::default()
            },
            &EvaVisuals::default(),
        ))
        .spawn(app.world_mut(), Some(root))
        .unwrap();
        app.update();
        let row = app.world().get::<UiChildren>(tile).unwrap().0[0];
        let children = &app.world().get::<UiChildren>(row).unwrap().0;
        let (value, unit) = (children[0], children[1]);
        let baseline_y = |entity| {
            app.world().get::<UiLayoutResult>(entity).unwrap().rect.y
                + app.world().get::<UiBaseline>(entity).unwrap().0
        };
        assert!((baseline_y(value) - baseline_y(unit)).abs() < 0.01);
        assert!(
            app.world().get::<UiLayoutResult>(unit).unwrap().rect.y
                > app.world().get::<UiLayoutResult>(value).unwrap().rect.y
        );
    }

    #[test]
    fn status_plate_uses_source_default_and_can_disable_announcements() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let options = StatusPlateOptions {
            tone: EvaTone::Danger,
            ..Default::default()
        };
        let node = status_plate_with(&theme, &options, &EvaVisuals::default());
        assert_eq!(node.accessible_name.as_deref(), Some("ALERT"));
        assert_eq!(node.role.as_deref(), Some("status"));
        assert!(node.live_region.is_some());
        let static_node = status_plate_with(
            &theme,
            &StatusPlateOptions {
                live: false,
                ..options
            },
            &EvaVisuals::default(),
        );
        assert!(static_node.live_region.is_none());
    }
}
