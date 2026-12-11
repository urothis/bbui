//! Cards, disclosures, and state readouts assembled from native BBUI widgets.

use super::{EvangelionPreset, EvangelionTheme, EvangelionTone, EvangelionVisuals, plate};
use crate::{Alert, AlertAppearance, AlertSeverity, UiTextEffects, WidgetNode};
use bbui_core::UiLiveRegion;
use bbui_layout::{UiEdges, UiLength};
use bbui_render::{ClipRect, Primitive};
use bbui_style::{ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CardVariant {
    #[default]
    Episode,
    Monolith,
    Vote,
}

pub fn card(
    theme: &EvangelionTheme,
    title: impl Into<String>,
    content: impl IntoIterator<Item = WidgetNode>,
    variant: CardVariant,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let title = title.into();
    let tone = match variant {
        CardVariant::Episode => EvangelionTone::Live,
        CardVariant::Monolith => EvangelionTone::Neutral,
        CardVariant::Vote => EvangelionTone::Secondary,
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
    theme: &EvangelionTheme,
    id: impl Into<String>,
    title: impl Into<String>,
    expanded: bool,
    content: impl IntoIterator<Item = WidgetNode>,
    visuals: &EvangelionVisuals,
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
    WidgetNode::panel(title, expanded, content)
        .with_key(id)
        .with_style(style)
        .with_padding(UiEdges::all(8.0 * theme.density))
}

pub fn accordion(
    theme: &EvangelionTheme,
    sections: impl IntoIterator<Item = (String, String, bool, Vec<WidgetNode>)>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    WidgetNode::column(sections.into_iter().map(|(id, title, expanded, content)| {
        collapsible(theme, id, title, expanded, content, visuals)
    }))
    .with_role("group")
    .with_gap(2.0 * theme.density)
    .with_width(UiLength::Fill(1.0))
}

pub fn alert(
    theme: &EvangelionTheme,
    severity: AlertSeverity,
    title: impl Into<String>,
    message: impl Into<String>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let tone = match severity {
        AlertSeverity::Info => EvangelionTone::Secondary,
        AlertSeverity::Success => EvangelionTone::Nominal,
        AlertSeverity::Warning => EvangelionTone::Caution,
        AlertSeverity::Error => EvangelionTone::Danger,
    };
    let mut appearance = AlertAppearance::default();
    appearance.card_style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(visuals.background.unwrap_or(theme.palette.surface)),
    );
    appearance.card_style.set(
        UiStyleProperty::BorderColor,
        UiStyleValue::Color(visuals.border.unwrap_or(theme.palette.tone(tone))),
    );
    appearance.card_style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(theme.border_width),
    );
    appearance.card_style.set(
        UiStyleProperty::CornerRadius,
        UiStyleValue::Scalar(theme.corner_radius),
    );
    appearance.card_paint = Some(Primitive::RoundedRect {
        rect: ClipRect {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        },
        radius: theme.corner_radius,
        color: visuals.background.unwrap_or(theme.palette.surface),
    });
    appearance.card_padding = UiEdges::all(12.0 * theme.density);
    appearance.title_style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(theme.palette.text),
    );
    appearance.message_style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(theme.palette.muted),
    );
    for (style, tone) in appearance.severity_styles.iter_mut().zip([
        EvangelionTone::Secondary,
        EvangelionTone::Nominal,
        EvangelionTone::Caution,
        EvangelionTone::Danger,
    ]) {
        style.set(
            UiStyleProperty::Foreground,
            UiStyleValue::Color(theme.palette.tone(tone)),
        );
    }
    let title = title.into();
    Alert::new(severity, message)
        .title(title)
        .view_with(&appearance)
}

pub fn badge(
    theme: &EvangelionTheme,
    text: impl Into<String>,
    tone: EvangelionTone,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let text = text.into();
    let mut style = UiInlineStyle::default();
    style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.foreground.unwrap_or(theme.palette.tone(tone))),
    );
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(11.0 * theme.font_scale),
    );
    plate(
        theme,
        tone,
        [WidgetNode::label(text.clone()).with_style(style)],
        visuals,
    )
    .with_padding(UiEdges::all(5.0 * theme.density))
    .with_height(UiLength::Px(28.0 * theme.density))
    .with_accessible_name(text)
}

pub fn stat_tile(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    value: impl Into<String>,
    unit: Option<&str>,
    caption: Option<&str>,
    tone: EvangelionTone,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let label = label.into();
    let value = value.into();
    let mut children = Vec::with_capacity(3);
    let accent = visuals.accent.unwrap_or(theme.palette.tone(tone));
    let mut heading = UiInlineStyle::default();
    heading.set(UiStyleProperty::Foreground, UiStyleValue::Color(accent));
    heading.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(11.0 * theme.font_scale),
    );
    children.push(WidgetNode::label(label.clone()).with_style(heading));
    let mut number = UiInlineStyle::default();
    number.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(theme.palette.text),
    );
    number.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(24.0 * theme.font_scale),
    );
    let readout = unit.map_or_else(|| value.clone(), |unit| format!("{value} {unit}"));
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
    pub label: Option<String>,
    pub label_jp: Option<String>,
    pub value: Option<String>,
    pub unit: Option<String>,
    pub caption: Option<String>,
    pub tone: EvangelionTone,
    /// Opt-in motion for `visuals.gradient`; omitted keeps a glyph gradient static.
    pub gradient_cycle_seconds: Option<f32>,
}

/// Source-shaped stat readout, without a frame or an unsolicited live region.
pub fn stat_tile_with(
    theme: &EvangelionTheme,
    options: &StatTileOptions,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let original = theme.preset == EvangelionPreset::Original;
    let mut lines = Vec::with_capacity(3);
    if options.label.is_some() || options.label_jp.is_some() {
        let mut heading = Vec::with_capacity(2);
        if let Some(label) = &options.label {
            heading.push(WidgetNode::label(label.clone()).with_style(readout_text(
                if original {
                    theme.palette.live
                } else {
                    theme.palette.muted
                },
                if original { 12.0 } else { 10.0 } * theme.font_scale,
            )));
        }
        if let Some(jp) = &options.label_jp {
            heading.push(WidgetNode::label(jp.clone()).with_style(readout_text(
                theme.palette.muted,
                if original { 10.0 } else { 9.0 } * theme.font_scale,
            )));
        }
        lines.push(
            WidgetNode::inline(heading)
                .with_gap(5.0 * theme.density)
                .with_height(UiLength::Px(18.0 * theme.density)),
        );
    }
    if options.value.is_some() || options.unit.is_some() {
        let mut value = Vec::with_capacity(2);
        let value_color = visuals.accent.unwrap_or(match options.tone {
            EvangelionTone::Neutral => theme.palette.text,
            tone => sync_readout_color(theme, tone),
        });
        if let Some(readout) = &options.value {
            let mut value_node = WidgetNode::label(readout.clone()).with_style(readout_text(
                value_color,
                if original { 40.0 } else { 30.0 } * theme.font_scale,
            ));
            if let [first, second, third, fourth, ..] = visuals.gradient.as_slice() {
                value_node = value_node.with_text_effects(
                    UiTextEffects::gradient([*first, *second, *third, *fourth])
                        .with_cycle(options.gradient_cycle_seconds.unwrap_or(0.0)),
                );
            }
            value.push(value_node.with_height(UiLength::Px(
                if original { 48.0 } else { 38.0 } * theme.density,
            )));
        }
        if let Some(unit) = &options.unit {
            value.push(WidgetNode::label(unit.clone()).with_style(readout_text(
                theme.palette.muted,
                if original { 15.0 } else { 12.0 } * theme.font_scale,
            )));
        }
        lines.push(
            WidgetNode::inline(value)
                .with_gap(2.0 * theme.density)
                .with_height(UiLength::Px(
                    if original { 48.0 } else { 38.0 } * theme.density,
                )),
        );
    }
    if let Some(caption) = &options.caption {
        lines.push(
            WidgetNode::label(caption.clone())
                .with_style(readout_text(
                    theme.palette.muted,
                    if original { 11.0 } else { 10.0 } * theme.font_scale,
                ))
                .with_height(UiLength::Px(14.0 * theme.density)),
        );
    }
    let name = [
        options.label.as_deref(),
        options.label_jp.as_deref(),
        options.value.as_deref(),
        options.unit.as_deref(),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" ");
    WidgetNode::column(lines)
        .with_gap(if original { 2.0 } else { 4.0 } * theme.density)
        .with_padding(UiEdges {
            left: if original { 12.0 } else { 16.0 } * theme.density,
            top: if original { 8.0 } else { 12.0 } * theme.density,
            right: if original { 12.0 } else { 16.0 } * theme.density,
            bottom: if original { 9.0 } else { 12.0 } * theme.density,
        })
        .with_accessible_name(name)
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatusPlateOptions {
    pub tone: EvangelionTone,
    /// `None` uses the tone's published default word.
    pub label: Option<String>,
    /// Hide the default word, including when `label` is absent.
    pub hide_label: bool,
    pub label_jp: Option<String>,
    pub live: bool,
}

impl Default for StatusPlateOptions {
    fn default() -> Self {
        Self {
            tone: EvangelionTone::Neutral,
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
    style
}

fn sync_readout_color(theme: &EvangelionTheme, tone: EvangelionTone) -> bbui_style::Rgba {
    if theme.preset == EvangelionPreset::Mono && tone == EvangelionTone::Caution {
        theme.palette.caution.mix(theme.palette.background, 0.1)
    } else {
        theme.palette.tone(tone)
    }
}

/// A one-line state plate with source default words and opt-out live status.
pub fn status_plate_with(
    theme: &EvangelionTheme,
    options: &StatusPlateOptions,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let original = theme.preset == EvangelionPreset::Original;
    let word = if options.hide_label {
        None
    } else {
        Some(options.label.clone().unwrap_or_else(|| match options.tone {
            EvangelionTone::Nominal => "NOMINAL".into(),
            EvangelionTone::Caution => "WARNING".into(),
            EvangelionTone::Danger => "ALERT".into(),
            _ => "STANDBY".into(),
        }))
    };
    let accent = visuals.accent.unwrap_or(match options.tone {
        EvangelionTone::Neutral => theme.palette.muted,
        tone => sync_readout_color(theme, tone),
    });
    let ink = if options.tone == EvangelionTone::Danger {
        if original && theme.kind == ThemeKind::Dark {
            theme.palette.danger.mix(theme.palette.background, 0.75)
        } else {
            theme.palette.background
        }
    } else {
        accent
    };
    let mut pieces = Vec::with_capacity(2);
    if let Some(label) = &word {
        pieces.push(WidgetNode::label(label.clone()).with_style(readout_text(
            ink,
            if original { 15.0 } else { 10.0 } * theme.font_scale,
        )));
    }
    if let Some(jp) = &options.label_jp {
        pieces.push(WidgetNode::label(jp.clone()).with_style(readout_text(
            ink,
            if original { 13.0 } else { 11.0 } * theme.font_scale,
        )));
    }
    let mut appearance = visuals.clone();
    appearance.border.get_or_insert(
        if !original
            && matches!(
                options.tone,
                EvangelionTone::Neutral | EvangelionTone::Nominal
            )
        {
            theme.palette.border
        } else if !original && options.tone == EvangelionTone::Caution {
            accent.mix(theme.palette.background, 0.35)
        } else {
            accent
        },
    );
    appearance
        .background
        .get_or_insert(if options.tone == EvangelionTone::Danger {
            accent
        } else {
            theme.palette.background.with_alpha(0.0)
        });
    let name = [word.as_deref(), options.label_jp.as_deref()]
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
    })
    .with_accessible_name(name);
    if options.live {
        node = node
            .with_role("status")
            .with_live_region(UiLiveRegion::polite());
    }
    node
}

pub use super::status_plate;

#[cfg(test)]
mod source_readout_tests {
    use super::*;
    use crate::evangelion::EvangelionPreset;
    use bbui_style::ThemeKind;

    #[test]
    fn stat_tile_accepts_optional_source_fields_without_announcing_every_value() {
        let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
        let node = stat_tile_with(
            &theme,
            &StatTileOptions {
                label_jp: Some("同期".into()),
                unit: Some("%".into()),
                caption: Some(String::new()),
                ..Default::default()
            },
            &EvangelionVisuals::default(),
        );
        assert_eq!(node.children.len(), 3);
        assert_eq!(node.accessible_name.as_deref(), Some("同期 %"));
        assert!(node.live_region.is_none());
    }

    #[test]
    fn status_plate_uses_source_default_and_can_disable_announcements() {
        let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
        let options = StatusPlateOptions {
            tone: EvangelionTone::Danger,
            ..Default::default()
        };
        let node = status_plate_with(&theme, &options, &EvangelionVisuals::default());
        assert_eq!(node.accessible_name.as_deref(), Some("ALERT"));
        assert_eq!(node.role.as_deref(), Some("status"));
        assert!(node.live_region.is_some());
        let static_node = status_plate_with(
            &theme,
            &StatusPlateOptions {
                live: false,
                ..options
            },
            &EvangelionVisuals::default(),
        );
        assert!(static_node.live_region.is_none());
    }
}
