//! Cards, disclosures, and state readouts assembled from native BBUI widgets.

use super::{EvangelionTheme, EvangelionTone, EvangelionVisuals, plate};
use crate::{Alert, AlertAppearance, AlertSeverity, WidgetNode};
use bbui_core::UiLiveRegion;
use bbui_layout::{UiEdges, UiLength};
use bbui_render::{ClipRect, Primitive};
use bbui_style::{UiInlineStyle, UiStyleProperty, UiStyleValue};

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
    plate(theme, tone, children, visuals)
        .with_accessible_name(format!("{label}: {readout}"))
        .with_live_region(UiLiveRegion::polite().atomic())
}

pub use super::status_plate;
