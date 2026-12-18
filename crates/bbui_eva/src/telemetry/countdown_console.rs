//! Host-controlled composition of the published countdown chassis and its controls.
use crate::gpu_paint::AlarmTapeMode;

use super::*;
use bbui_layout::UiLayoutNode;
use bbui_render::{ClipRect, Primitive};
use bbui_style::ThemeKind;
use bbui_widgets::{
    ChoiceTabs, ChoiceTabsCorners, ChoiceTabsVariant, UiBorderEffect, UiVisualEffects,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CountdownTempo {
    Stop,
    Slow,
    #[default]
    Normal,
    Racing,
    Danger,
}

impl CountdownTempo {
    const ALL: [Self; 5] = [
        Self::Stop,
        Self::Slow,
        Self::Normal,
        Self::Racing,
        Self::Danger,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Stop => "STOP",
            Self::Slow => "SLOW",
            Self::Normal => "NORMAL",
            Self::Racing => "RACING",
            Self::Danger => "DANGER",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Stop => 0,
            Self::Slow => 1,
            Self::Normal => 2,
            Self::Racing => 3,
            Self::Danger => 4,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

/// Select this when the host's available console width is too narrow for two
/// panels. Layout changes are host-driven and need only be reconciled on resize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CountdownConsoleLayout {
    #[default]
    Wide,
    Stacked,
}

impl CountdownConsoleLayout {
    pub fn for_width(available_width: f32) -> Self {
        if available_width < 620.0 {
            Self::Stacked
        } else {
            Self::Wide
        }
    }
}

/// The host owns the clock and selected controls. Tempo changes emit a native
/// single-choice value event; power buttons emit activation events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountdownConsoleOptions {
    pub reading: CountdownReading,
    pub tempo: CountdownTempo,
    pub layout: CountdownConsoleLayout,
    pub label_en: String,
    pub label_jp: String,
}

impl CountdownConsoleOptions {
    pub fn new(reading: CountdownReading, tempo: CountdownTempo) -> Self {
        Self {
            reading,
            tempo,
            layout: CountdownConsoleLayout::Wide,
            label_en: "ACTIVE TIME REMAINING".into(),
            label_jp: "活動限界まで".into(),
        }
    }
}

fn unit_rect() -> ClipRect {
    ClipRect {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    }
}

fn power_box(
    theme: &EvaTheme,
    power: CountdownPower,
    selected: bool,
    accent: Rgba,
    dim: Rgba,
    background: Rgba,
) -> WidgetNode {
    let (key, japanese, english) = match power {
        CountdownPower::Internal => ("countdown-power-internal", "内部", "INTERNAL"),
        CountdownPower::External => ("countdown-power-external", "外部", "EXTERNAL"),
        CountdownPower::Off => ("countdown-power-off", "停止", "OFF"),
    };
    let color = if selected { accent } else { dim };
    let text_column = WidgetNode::column([
        WidgetNode::label(japanese)
            .with_style(text(color, 32.0 * theme.font_scale))
            .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
            .with_hit_test_excluded()
            .with_height(UiLength::Px(33.0 * theme.density)),
        WidgetNode::label(english)
            .with_style(text(color, 13.0 * theme.font_scale))
            .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
            .with_letter_spacing(1.56 * theme.font_scale)
            .with_hit_test_excluded()
            .with_height(UiLength::Px(16.0 * theme.density)),
    ])
    .with_gap(5.0 * theme.density)
    .with_padding(UiEdges {
        left: 10.0 * theme.density,
        right: 0.0,
        top: 7.0 * theme.density,
        bottom: 0.0,
    })
    .with_width(UiLength::Fill(1.0));
    let stripes = WidgetNode::row([])
        .with_paint(crate::gpu_paint::primitive(
            crate::gpu_paint::EvaGpuPaint::AlarmTape {
                rect: unit_rect(),
                mode: AlarmTapeMode::HatchWide,
                color: if selected { accent } else { background },
                field: background,
                phase: 0.0,
            },
        ))
        .with_component(crate::gpu_paint::EvaDirectPaint)
        .with_hit_test_excluded()
        .with_width(UiLength::Fill(0.34))
        .with_height(UiLength::Fill(1.0));
    let mut style = text(color, 13.0 * theme.font_scale);
    style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(Rgba::TRANSPARENT),
    );
    WidgetNode::button("")
        .with_key(key)
        .with_accessible_name(format!("{japanese} {english}"))
        .with_toggle_pressed(selected)
        .with_layout(UiLayoutNode::row(0.0))
        .with_style(style)
        .with_paint(Primitive::RoundedRect {
            rect: unit_rect(),
            radius: 0.0,
            color: background,
        })
        .with_visual_effects(
            UiVisualEffects::default().with_border(UiBorderEffect::solid(
                color,
                1.5 * theme.density,
                0.0,
            )),
        )
        .with_child(text_column)
        .with_child(stripes)
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(67.0 * theme.density))
}

/// Full source-style countdown console. Native keyed buttons report tempo and
/// power requests; the host owns their selected state and advances the reading.
pub fn countdown_console(
    theme: &EvaTheme,
    options: &CountdownConsoleOptions,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let original_dark =
        theme.preset == super::super::EvaPreset::Original && theme.kind == ThemeKind::Dark;
    let source_accent = match options.reading.power {
        CountdownPower::Internal => {
            if original_dark {
                super::super::rgb(0xff2218)
            } else {
                theme.palette.danger
            }
        }
        CountdownPower::External => {
            if original_dark {
                super::super::rgb(0xf8ee18)
            } else {
                theme.palette.nominal
            }
        }
        CountdownPower::Off => theme.palette.muted,
    };
    let accent = visuals.accent.unwrap_or(source_accent);
    let background = visuals.background.unwrap_or(if original_dark {
        super::super::rgb(0x030203)
    } else {
        theme.palette.surface
    });
    let label_ink = visuals.foreground.unwrap_or(accent);
    let dim = if original_dark {
        match options.reading.power {
            CountdownPower::External => super::super::rgb(0x4c420c),
            _ => super::super::rgb(0x4c1412),
        }
    } else {
        accent.mix(background, 0.6)
    };
    let stops = if visuals.gradient.len() >= 2 {
        let last = (visuals.gradient.len() - 1) as f32;
        visuals
            .gradient
            .iter()
            .enumerate()
            .map(|(i, color)| (i as f32 / last, *color))
            .collect()
    } else if original_dark && options.reading.power == CountdownPower::External {
        vec![
            (0.0, super::super::rgb(0xff7a14)),
            (0.5, accent),
            (1.0, super::super::rgb(0x38f078)),
        ]
    } else if original_dark {
        vec![
            (0.0, super::super::rgb(0xff281e)),
            (1.0, super::super::rgb(0xe81912)),
        ]
    } else {
        vec![(0.0, accent), (1.0, accent.mix(background, 0.3))]
    };
    let beam = WidgetNode::row([])
        .with_paint(Primitive::LinearGradient {
            rect: unit_rect(),
            stops: stops.clone(),
        })
        .with_hit_test_excluded()
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(12.0 * theme.density));
    let heading = WidgetNode::inline([
        WidgetNode::label(options.label_jp.clone())
            .with_style(text(label_ink, 18.0 * theme.font_scale))
            .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
            .with_label_horizontal_scale(0.75)
            .with_height(UiLength::Px(22.0 * theme.density)),
        WidgetNode::label(options.label_en.clone())
            .with_style(text(label_ink, 13.0 * theme.font_scale))
            .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
            .with_letter_spacing(1.04 * theme.font_scale)
            .with_height(UiLength::Px(17.0 * theme.density)),
    ])
    .with_gap(8.0 * theme.density)
    .with_height(UiLength::Px(22.0 * theme.density));
    let off = background.mix(accent, 0.09);
    let mut digits = WidgetNode::row([])
        .with_key("countdown-console-digits")
        .with_accessible_name(options.reading.display_value())
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(108.0 * theme.density));
    digits = digits.with_component(countdown_digits(
        options.reading,
        accent,
        off,
        visuals.glow_strength.unwrap_or(theme.glow_strength),
    ));
    let lamp_background = if original_dark {
        super::super::rgb(0x060203)
    } else {
        background
    };
    // The published lamp selection stays crimson even when external power
    // shifts the chassis and beam to yellow/green.
    let lamp_accent = visuals.accent.unwrap_or(if original_dark {
        super::super::rgb(0xff2218)
    } else {
        theme.palette.danger
    });
    let mut lamp_style = text(lamp_accent, 10.0 * theme.font_scale);
    lamp_style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(lamp_background),
    );
    lamp_style.set(
        UiStyleProperty::AccentColor,
        UiStyleValue::Color(lamp_accent),
    );
    let lamps = WidgetNode::choice_tabs(
        ChoiceTabs::new(
            CountdownTempo::ALL.map(CountdownTempo::label),
            options.tempo.index(),
        )
        .with_variant(ChoiceTabsVariant::Outline)
        .with_corners(ChoiceTabsCorners::Square)
        .with_treatment(bbui_widgets::ChoiceTabsTreatment::LampBars)
        .with_animated_selection(false),
    )
    .with_key("countdown-tempo")
    .with_role("eva-countdown-tempo")
    .with_accessible_name("Countdown drain tempo")
    .with_style(lamp_style)
    .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
    .with_paint(Primitive::LinearGradient {
        rect: unit_rect(),
        stops,
    })
    .with_width(UiLength::Fill(1.0))
    .with_height(UiLength::Px(43.0 * theme.density));
    let left = WidgetNode::column([heading, digits, lamps])
        .with_gap(8.0 * theme.density)
        .with_width(UiLength::Fill(
            if options.layout == CountdownConsoleLayout::Wide {
                1.45
            } else {
                1.0
            },
        ));
    let power_background = if original_dark {
        super::super::rgb(0x050203)
    } else {
        background
    };
    let right = WidgetNode::column([
        power_box(
            theme,
            CountdownPower::Internal,
            options.reading.power == CountdownPower::Internal,
            accent,
            dim,
            power_background,
        ),
        WidgetNode::column([
            WidgetNode::label("主電源供給システム")
                .with_style(text(label_ink, 14.0 * theme.font_scale))
                .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
                .with_height(UiLength::Px(17.0 * theme.density)),
            WidgetNode::label("MAIN ENERGY SUPPLY SYSTEM")
                .with_style(text(label_ink, 9.0 * theme.font_scale))
                .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
                .with_letter_spacing(0.72 * theme.font_scale)
                .with_height(UiLength::Px(13.0 * theme.density)),
        ])
        .with_gap(1.0 * theme.density)
        .with_padding(UiEdges {
            left: 8.0 * theme.density,
            right: 8.0 * theme.density,
            top: 5.0 * theme.density,
            bottom: 5.0 * theme.density,
        })
        .with_visual_effects(
            UiVisualEffects::default().with_border(UiBorderEffect::solid(accent, 1.0, 0.0)),
        )
        .with_height(UiLength::Px(41.0 * theme.density)),
        power_box(
            theme,
            CountdownPower::External,
            options.reading.power == CountdownPower::External,
            accent,
            dim,
            power_background,
        ),
    ])
    .with_gap(6.0 * theme.density)
    .with_width(UiLength::Fill(1.0));
    // The published page stacks these panels below its responsive breakpoint.
    // The host selects the layout when its container width changes; idle frames
    // do no breakpoint work or tree reconciliation.
    let body = match options.layout {
        CountdownConsoleLayout::Wide => WidgetNode::row([left, right]),
        CountdownConsoleLayout::Stacked => WidgetNode::column([left, right]),
    }
    .with_gap(10.0 * theme.density)
    .with_padding(UiEdges::all(12.0 * theme.density))
    .with_width(UiLength::Fill(1.0))
    .with_height(UiLength::Px(
        if options.layout == CountdownConsoleLayout::Wide {
            205.0
        } else {
            410.0
        } * theme.density,
    ));
    let border = visuals.border.unwrap_or(accent);
    let border_effect = if visuals.gradient.len() >= 2 {
        UiBorderEffect::gradient(visuals.gradient.iter().copied(), 2.0 * theme.density, 0.0)
    } else {
        UiBorderEffect::solid(border, 2.0 * theme.density, 0.0)
    };
    let mut layout = UiLayoutNode::column(0.0);
    layout.max_size[0] = Some(680.0 * theme.density);
    WidgetNode::column([beam, body])
        .with_role("group")
        .with_accessible_name("Active time remaining countdown console")
        .with_layout(layout)
        .with_paint(Primitive::RoundedRect {
            rect: unit_rect(),
            radius: 0.0,
            color: background,
        })
        .with_visual_effects(UiVisualEffects::default().with_border(border_effect))
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(
            if options.layout == CountdownConsoleLayout::Wide {
                217.0
            } else {
                422.0
            } * theme.density,
        ))
}
