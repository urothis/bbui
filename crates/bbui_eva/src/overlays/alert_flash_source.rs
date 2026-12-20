use super::*;
use crate::gpu_paint::AlarmTapeMode;
use bbui_core::{UiKey, UiModalScopes};
use bbui_layout::UiLayoutResult;
use bbui_render::UiPaint;
use bevy::ecs::world::World;
use bevy::prelude::{Children, Component, Entity, Window};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlertFlashVariant {
    #[default]
    Emergency,
    Danger,
    Alert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlertFlashAlign {
    #[default]
    Marquee,
    Center,
}

/// Host-owned presentation snapshot. The host passes its viewport size and an
/// elapsed time only while the flash is open; BBUI never schedules idle frames.
#[derive(Debug, Clone, PartialEq)]
pub struct AlertFlashOptions {
    pub variant: AlertFlashVariant,
    pub open: bool,
    pub word: Option<String>,
    pub jp: Option<String>,
    pub tag: Option<String>,
    pub speed: Option<f32>,
    pub align: AlertFlashAlign,
    pub rate: Option<f32>,
    pub duration: Option<Duration>,
    pub contained: bool,
    pub viewport: [f32; 2],
    pub elapsed: Duration,
    pub reduced_motion: bool,
    /// Opt-in glyph gradient cycle. A `visuals.gradient` override is static by default.
    pub gradient_cycle_seconds: Option<f32>,
}

impl AlertFlashOptions {
    pub fn new(variant: AlertFlashVariant, viewport: [f32; 2]) -> Self {
        Self {
            variant,
            open: true,
            word: None,
            jp: None,
            tag: None,
            speed: None,
            align: AlertFlashAlign::Marquee,
            rate: None,
            duration: None,
            contained: false,
            viewport,
            elapsed: Duration::ZERO,
            reduced_motion: false,
            gradient_cycle_seconds: None,
        }
    }

    /// A source `onDone` request. The host closes the view and emits its event.
    pub fn completion_due(&self) -> bool {
        self.open
            && self
                .duration
                .is_some_and(|duration| !duration.is_zero() && self.elapsed >= duration)
    }

    /// The source handles Escape only for a full-window flash.
    pub fn escape_requests_completion(&self) -> bool {
        self.open && !self.contained
    }

    pub fn frame(&self) -> AlertFlashFrame {
        let defaults = self.variant.defaults();
        let speed = self.speed.unwrap_or(defaults.speed);
        let speed = if speed.is_finite() {
            speed.max(0.0)
        } else {
            0.0
        };
        let rate = self.rate.unwrap_or(defaults.rate);
        let rate = if rate.is_finite() {
            rate.clamp(0.2, 3.0)
        } else {
            defaults.rate
        };
        let seconds = self.elapsed.as_secs_f32();
        let still = self.reduced_motion || self.align == AlertFlashAlign::Center || speed == 0.0;
        let scroll = if still {
            0.0
        } else {
            (seconds * speed).fract()
        };
        let blink = if self.reduced_motion || (seconds * rate).fract() < 0.5 {
            1.0
        } else {
            0.06
        };
        let fade = if self.reduced_motion {
            1.0
        } else {
            let t = (seconds * rate * 0.5).fract();
            if t <= 0.42 {
                1.0
            } else if t < 0.55 {
                1.0 - MotionCurve::EaseInOut.sample((t - 0.42) / 0.13)
            } else if t <= 0.88 {
                0.0
            } else {
                MotionCurve::EaseInOut.sample((t - 0.88) / 0.12)
            }
        };
        AlertFlashFrame {
            scroll,
            drift: if still {
                0.0
            } else {
                (seconds * speed * 0.25).fract()
            },
            blink,
            fade,
        }
    }
}

impl AlertFlashVariant {
    fn defaults(self) -> AlertFlashDefaults {
        match self {
            Self::Emergency => AlertFlashDefaults {
                word: "EMERGENCY",
                jp: "非常事態",
                tag: "EMERGENCY",
                speed: 0.55,
                rate: 2.0,
            },
            Self::Danger => AlertFlashDefaults {
                word: "DANGER",
                jp: "危険",
                tag: "ALERT",
                speed: 0.18,
                rate: 2.0,
            },
            Self::Alert => AlertFlashDefaults {
                word: "ALERT",
                jp: "警報",
                tag: "CAUTION",
                speed: 0.3,
                rate: 1.0,
            },
        }
    }
}

struct AlertFlashDefaults {
    word: &'static str,
    jp: &'static str,
    tag: &'static str,
    speed: f32,
    rate: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlertFlashFrame {
    pub scroll: f32,
    pub drift: f32,
    pub blink: f32,
    pub fade: f32,
}

#[derive(Clone, Copy)]
struct FlashColors {
    ground: Rgba,
    red: Rgba,
    red_deep: Rgba,
    word: Rgba,
    rule: Rgba,
    field: Rgba,
    field_alert: Rgba,
    ink: Rgba,
}

fn source_rgb(hex: u32) -> Rgba {
    Rgba(
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
        1.0,
    )
}

fn flash_colors(theme: &EvaTheme, visuals: &EvaVisuals) -> FlashColors {
    let mut colors = match (theme.preset, theme.kind) {
        (EvaPreset::Original, ThemeKind::Dark) => FlashColors {
            ground: source_rgb(0x000000),
            red: source_rgb(0xe3241b),
            red_deep: source_rgb(0x6f0d08),
            word: source_rgb(0xff7a22),
            rule: source_rgb(0xff7a22),
            field: source_rgb(0xd9261c),
            // Episode 13's ALERT takeover is saturated red, not the library's
            // orange-red reinterpretation.
            field_alert: source_rgb(0xff0804),
            ink: source_rgb(0x0d0302),
        },
        (EvaPreset::Modern, ThemeKind::Dark) => FlashColors {
            ground: source_rgb(0x09090b),
            red: source_rgb(0xe0361c),
            red_deep: source_rgb(0x7a2213),
            word: source_rgb(0xd5b465),
            rule: source_rgb(0xd5b465),
            field: source_rgb(0xe0361c),
            field_alert: source_rgb(0x09090b),
            ink: source_rgb(0x09090b),
        },
        (EvaPreset::Mono, ThemeKind::Dark) => FlashColors {
            ground: source_rgb(0x0a0a0a),
            red: source_rgb(0xd4d4d4),
            red_deep: source_rgb(0x525252),
            word: source_rgb(0xfafafa),
            rule: source_rgb(0xa3a3a3),
            field: source_rgb(0xe5e5e5),
            field_alert: source_rgb(0x0a0a0a),
            ink: source_rgb(0x0a0a0a),
        },
        _ => FlashColors {
            ground: theme.palette.background,
            red: theme.palette.danger,
            red_deep: theme.palette.danger.mix(theme.palette.background, 0.45),
            word: theme.palette.caution,
            rule: theme.palette.caution,
            field: theme.palette.danger,
            field_alert: theme.palette.surface,
            ink: theme.palette.text,
        },
    };
    if theme.preset != EvaPreset::Original {
        colors.field_alert = colors.ground;
    }
    if theme.kind == ThemeKind::Dark {
        let stock = EvaPalette::preset(theme.preset, theme.kind);
        if theme.palette.background != stock.background {
            colors.ground = theme.palette.background;
            colors.ink = theme.palette.background;
            if theme.preset != EvaPreset::Original {
                colors.field_alert = theme.palette.background;
            }
        }
        if theme.palette.danger != stock.danger {
            colors.red = theme.palette.danger;
            colors.field = theme.palette.danger;
            if theme.preset == EvaPreset::Original {
                colors.field_alert = theme.palette.danger.mix(theme.palette.caution, 0.2);
            }
        }
        if theme.palette.background != stock.background || theme.palette.danger != stock.danger {
            colors.red_deep = colors.red.mix(colors.ground, 0.45);
        }
        if theme.palette.caution != stock.caution {
            colors.word = theme.palette.caution;
            colors.rule = theme.palette.caution;
        }
        if theme.palette.border != stock.border {
            colors.rule = theme.palette.border;
        }
        if theme.palette.text != stock.text {
            colors.ink = theme.palette.text;
        }
    }
    if let Some(color) = visuals.background {
        colors.ground = color;
        colors.field_alert = color;
    }
    if let Some(color) = visuals.accent {
        colors.red = color;
        colors.field = color;
    }
    if let Some(color) = visuals.foreground {
        colors.word = color;
        colors.ink = color;
    }
    if let Some(color) = visuals.border {
        colors.rule = color;
    }
    if visuals.background.is_some() || visuals.accent.is_some() {
        colors.red_deep = colors.red.mix(colors.ground, 0.45);
    }
    if theme.preset == EvaPreset::Original && visuals.accent.is_some() {
        colors.field_alert = colors.red.mix(colors.word, 0.2);
    }
    colors
}

fn block(color: Rgba, width: f32, height: f32) -> WidgetNode {
    WidgetNode::column([])
        .with_paint(Primitive::RoundedRect {
            rect: ClipRect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            radius: 0.0,
            color,
        })
        .with_width(UiLength::Px(width))
        .with_height(UiLength::Px(height))
        .with_role("presentation")
}

fn label_style(theme: &EvaTheme, color: Rgba, size: f32, opacity: f32) -> UiInlineStyle {
    let mut style = colored_style(theme, color, Rgba::TRANSPARENT, Rgba::TRANSPARENT);
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style.set(UiStyleProperty::Opacity, UiStyleValue::Scalar(opacity));
    style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(0.0));
    style
}

fn plate_padding(height: f32, border: f32) -> UiEdges {
    // The source's 1.4/0.6/0.8 cqh padding includes space for its inset border.
    UiEdges {
        left: height * (0.014 + border),
        right: height * (0.014 + border),
        top: height * (0.006 + border),
        bottom: height * (0.008 + border),
    }
}

fn centered(children: impl IntoIterator<Item = WidgetNode>, width: f32, height: f32) -> WidgetNode {
    let mut layout = UiLayoutNode::row(0.0);
    layout.align_items = UiAlign::Center;
    layout.justify_content = UiJustify::Center;
    layout.clip_contents = true;
    WidgetNode::row(children)
        .with_layout(layout)
        .with_width(UiLength::Px(width))
        .with_height(UiLength::Px(height))
}

fn tape(
    mode: AlarmTapeMode,
    color: Rgba,
    field: Rgba,
    phase: f32,
    width: f32,
    height: f32,
) -> WidgetNode {
    block(Rgba::TRANSPARENT, width, height)
        .with_paint(crate::gpu_paint::primitive(
            crate::gpu_paint::EvaGpuPaint::AlarmTape {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width,
                    height,
                },
                mode,
                color,
                field,
                phase,
            },
        ))
        .with_component(crate::gpu_paint::EvaDirectPaint)
}

struct WordTrackSpec {
    color: Rgba,
    size: f32,
    gap: f32,
    width: f32,
    height: f32,
    frame: AlertFlashFrame,
    align: AlertFlashAlign,
    opacity: f32,
    effect: Option<UiTextEffects>,
}

fn word_effect(visuals: &EvaVisuals, options: &AlertFlashOptions) -> Option<UiTextEffects> {
    if visuals.gradient.len() < 2 || !visuals.gradient.iter().all(|color| color.is_finite()) {
        return None;
    }
    let last = *visuals.gradient.last()?;
    let colors = [
        visuals.gradient[0],
        *visuals.gradient.get(1).unwrap_or(&last),
        *visuals.gradient.get(2).unwrap_or(&last),
        *visuals.gradient.get(3).unwrap_or(&last),
    ];
    let cycle = if options.reduced_motion {
        0.0
    } else {
        options
            .gradient_cycle_seconds
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
            .unwrap_or(0.0)
    };
    let glow = visuals.glow_strength.unwrap_or(0.0).clamp(0.0, 1.0);
    Some(
        UiTextEffects::gradient(colors)
            .with_cycle(cycle)
            .with_glow(4.0, glow),
    )
}

fn word_track(theme: &EvaTheme, word: &str, spec: WordTrackSpec) -> WidgetNode {
    let WordTrackSpec {
        color,
        size,
        gap,
        width,
        height,
        frame,
        align,
        opacity,
        effect,
    } = spec;
    let face = if theme.preset == EvaPreset::Original {
        theme.typography.display.clone()
    } else {
        theme.typography.wide.clone()
    };
    if align == AlertFlashAlign::Center {
        let label = WidgetNode::label(word)
            .with_key("flash:word:0")
            .with_style(label_style(theme, color, size, opacity))
            .with_font_face(face)
            .with_height(UiLength::Px(size * 1.1))
            .with_role("presentation");
        return centered(
            [if let Some(effect) = effect {
                label.with_text_effects(effect)
            } else {
                label
            }],
            width,
            height,
        );
    }
    let advance = (word.chars().count() as f32 * size * 0.52 + gap).max(1.0);
    let mut layout = UiLayoutNode::row(gap);
    layout.align_items = UiAlign::Center;
    layout.translation[0] = -frame.scroll * advance;
    let words = (0..6).map(|index| {
        let label = WidgetNode::label(word)
            .with_key(format!("flash:word:{index}"))
            .with_style(label_style(theme, color, size, opacity))
            .with_font_face(face.clone())
            .with_height(UiLength::Px(size * 1.1))
            .with_role("presentation");
        if let Some(effect) = &effect {
            label.with_text_effects(effect.clone())
        } else {
            label
        }
    });
    centered(
        [WidgetNode::row(words)
            .with_key("flash:track")
            .with_layout(layout)
            .with_style(UiInlineStyle::default())
            .with_height(UiLength::Px(size * 1.1))],
        width,
        height,
    )
}

fn emergency(
    theme: &EvaTheme,
    options: &AlertFlashOptions,
    colors: FlashColors,
    word: &str,
    jp: &str,
    effect: Option<UiTextEffects>,
) -> WidgetNode {
    let frame = options.frame();
    let [width, height] = options.viewport;
    let row_height = height / 3.1;
    let band_height = row_height * 1.1;
    let plate_ground = if theme.kind == ThemeKind::Light {
        colors.ground
    } else {
        colors.ink
    };
    let make_row = |mode| {
        let plate_font_size = height * 0.06 * theme.font_scale;
        let mut plate_layout = UiLayoutNode::row(height * 0.032);
        plate_layout.align_items = UiAlign::Center;
        plate_layout.justify_content = UiJustify::Center;
        plate_layout.translation[0] = -width * 0.25 * frame.drift;
        let plates = (0..8).map(|index| {
            let mut style = label_style(theme, colors.red, plate_font_size, 1.0);
            style.set(
                UiStyleProperty::Background,
                UiStyleValue::Color(plate_ground),
            );
            style.set(
                UiStyleProperty::BorderColor,
                UiStyleValue::Color(colors.red_deep),
            );
            style.set(
                UiStyleProperty::BorderWidth,
                UiStyleValue::Scalar(height * 0.0045),
            );
            WidgetNode::column([WidgetNode::label(jp)
                .with_font_face(theme.typography.mincho.clone())
                .with_label_horizontal_scale(0.76)
                .with_role("centered-label")
                .with_height(UiLength::Px(plate_font_size))
                .with_style(label_style(theme, colors.red, plate_font_size, 1.0))])
            .with_key(format!("flash:plate:{index}"))
            .with_style(style)
            .with_padding(plate_padding(height, 0.0045))
            .with_role("box")
        });
        WidgetNode::overlay([
            tape(
                mode,
                colors.red.with_alpha(frame.blink),
                colors.ground,
                frame.scroll,
                width,
                row_height,
            )
            .with_key(if mode == AlarmTapeMode::ChevronUp {
                "flash:tape:top"
            } else {
                "flash:tape:bottom"
            }),
            centered(
                [WidgetNode::row(plates)
                    .with_key(if mode == AlarmTapeMode::ChevronUp {
                        "flash:plates:top"
                    } else {
                        "flash:plates:bottom"
                    })
                    .with_layout(plate_layout)
                    .with_style(UiInlineStyle::default())],
                width,
                row_height,
            ),
        ])
        .with_width(UiLength::Px(width))
        .with_height(UiLength::Px(row_height))
    };
    let rule = (height * 0.007).max(1.0);
    let band = WidgetNode::column([
        block(colors.rule, width, rule),
        WidgetNode::overlay([
            block(colors.ground, width, band_height - rule * 2.0),
            word_track(
                theme,
                word,
                WordTrackSpec {
                    color: colors.word,
                    size: height * 0.30 * theme.font_scale,
                    gap: height * 0.084,
                    width,
                    height: band_height - rule * 2.0,
                    frame,
                    align: options.align,
                    opacity: 1.0,
                    effect,
                },
            ),
        ])
        .with_width(UiLength::Px(width))
        .with_height(UiLength::Px(band_height - rule * 2.0)),
        block(colors.rule, width, rule),
    ])
    .with_width(UiLength::Px(width))
    .with_height(UiLength::Px(band_height));
    WidgetNode::column([
        make_row(AlarmTapeMode::ChevronUp),
        band,
        make_row(AlarmTapeMode::ChevronDown),
    ])
}

fn danger(
    theme: &EvaTheme,
    options: &AlertFlashOptions,
    colors: FlashColors,
    word: &str,
    jp: &str,
    tag: &str,
    effect: Option<UiTextEffects>,
) -> WidgetNode {
    let frame = options.frame();
    let [width, height] = options.viewport;
    let band_height = height * 0.30;
    let side_height = (height - band_height) * 0.5;
    let ink = if theme.kind == ThemeKind::Light && theme.preset == EvaPreset::Mono {
        colors.ground
    } else {
        colors.ink
    };
    let plate = || {
        let plate_font_size = height * 0.08 * theme.font_scale;
        centered(
            [WidgetNode::column([WidgetNode::label(jp)
                .with_style(label_style(theme, ink, plate_font_size, 1.0))
                .with_font_face(theme.typography.mincho.clone())
                .with_label_horizontal_scale(0.76)
                .with_height(UiLength::Px(plate_font_size))
                .with_role("centered-label")])
            .with_style({
                let mut style = colored_style(theme, ink, Rgba::TRANSPARENT, ink);
                style.set(
                    UiStyleProperty::BorderWidth,
                    UiStyleValue::Scalar(height * 0.006),
                );
                style
            })
            .with_padding(plate_padding(height, 0.006))
            .with_role("box")],
            width,
            side_height,
        )
    };
    let tag_node = |key| {
        let tag_size = height * 0.044 * theme.font_scale;
        let tag_width = tag_size * tag.chars().count() as f32 * 0.72 + height * 0.024;
        let tag_height = tag_size * 2.45;
        WidgetNode::label(tag)
            .with_key(key)
            .with_style(label_style(theme, ink, tag_size, frame.blink))
            .with_font_face(theme.typography.display.clone())
            .with_width(UiLength::Px(tag_width))
            .with_height(UiLength::Px(tag_height))
            .with_padding(UiEdges {
                left: height * 0.012,
                top: height * 0.002,
                right: 0.0,
                bottom: 0.0,
            })
            .with_paint(Primitive::RoundedBorder {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: tag_width,
                    height: tag_height,
                },
                radius: 0.0,
                width: height * 0.005,
                color: ink.with_alpha(frame.blink),
            })
            .with_role("presentation")
    };
    let top = WidgetNode::overlay([
        plate(),
        WidgetNode::row([tag_node("flash:tag:top")])
            .with_padding(UiEdges {
                left: width * 0.03,
                top: height * 0.04,
                right: 0.0,
                bottom: 0.0,
            })
            .with_width(UiLength::Px(width))
            .with_height(UiLength::Px(side_height)),
    ])
    .with_width(UiLength::Px(width))
    .with_height(UiLength::Px(side_height));
    let bottom = WidgetNode::overlay([
        plate(),
        WidgetNode::row([tag_node("flash:tag:bottom")])
            .with_layout(UiLayoutNode {
                mode: bbui_layout::UiLayoutMode::Row,
                align_items: UiAlign::End,
                justify_content: UiJustify::End,
                padding: UiEdges {
                    left: 0.0,
                    top: 0.0,
                    right: width * 0.03,
                    bottom: height * 0.04,
                },
                ..Default::default()
            })
            .with_width(UiLength::Px(width))
            .with_height(UiLength::Px(side_height)),
    ])
    .with_width(UiLength::Px(width))
    .with_height(UiLength::Px(side_height));
    let band = WidgetNode::overlay([
        block(ink, width, band_height),
        word_track(
            theme,
            word,
            WordTrackSpec {
                color: colors.field,
                size: height * 0.27 * theme.font_scale,
                gap: height * 0.135,
                width,
                height: band_height,
                frame,
                align: options.align,
                opacity: frame.blink,
                effect,
            },
        ),
    ])
    .with_width(UiLength::Px(width))
    .with_height(UiLength::Px(band_height));
    WidgetNode::column([top, band, bottom])
}

fn alert(
    theme: &EvaTheme,
    options: &AlertFlashOptions,
    colors: FlashColors,
    word: &str,
    tag: &str,
    effect: Option<UiTextEffects>,
) -> WidgetNode {
    let frame = options.frame();
    let [width, height] = options.viewport;
    let film_centered =
        options.align == AlertFlashAlign::Center && theme.preset == EvaPreset::Original;
    let tape_height = height * if film_centered { 0.14 } else { 0.19 };
    let center_height = height * if film_centered { 0.62 } else { 0.52 };
    let field = colors.field_alert;
    let ink = if theme.preset == EvaPreset::Original {
        colors.ink
    } else {
        colors.word
    };
    let mut caution_layout = UiLayoutNode::column(height * 0.014);
    caution_layout.align_items = UiAlign::Center;
    caution_layout.justify_content = UiJustify::Center;
    let caution = WidgetNode::column([
        block(
            ink.with_alpha(1.0 - frame.fade),
            width * 0.92,
            height * 0.05,
        )
        .with_key("flash:caution:bar"),
        WidgetNode::label(tag)
            .with_key("flash:caution:tag")
            .with_style(label_style(
                theme,
                ink,
                height * 0.032 * theme.font_scale,
                1.0 - frame.fade,
            ))
            .with_font_face(theme.typography.display.clone())
            .with_role("presentation"),
    ])
    .with_layout(caution_layout)
    .with_width(UiLength::Px(width))
    .with_height(UiLength::Px(center_height));
    let center = WidgetNode::overlay([
        word_track(
            theme,
            word,
            WordTrackSpec {
                color: ink,
                size: height * if film_centered { 0.61 } else { 0.28 } * theme.font_scale,
                gap: height * 0.0784,
                width,
                height: center_height,
                frame,
                align: options.align,
                opacity: frame.fade,
                effect,
            },
        ),
        centered([caution], width, center_height),
    ])
    .with_width(UiLength::Px(width))
    .with_height(UiLength::Px(center_height));
    WidgetNode::column([
        block(field, width, height * 0.05),
        tape(
            AlarmTapeMode::Inward,
            ink,
            field,
            frame.scroll,
            width,
            tape_height,
        )
        .with_key("flash:tape:top"),
        center,
        tape(
            AlarmTapeMode::Inward,
            ink,
            field,
            frame.scroll,
            width,
            tape_height,
        )
        .with_key("flash:tape:bottom"),
        block(field, width, height * 0.05),
    ])
}

/// Build the published three-variant alarm card from a host-owned time snapshot.
/// Mount full-window cards in a window layout root; contained cards use their
/// parent box. `completion_due` and `escape_requests_completion` are the event
/// boundary for hosts to close the card and invoke their own `onDone` action.
#[must_use]
pub fn alert_flash_source(
    theme: &EvaTheme,
    options: &AlertFlashOptions,
    visuals: &EvaVisuals,
) -> WidgetNode {
    if !options.open
        || !options
            .viewport
            .iter()
            .all(|size| size.is_finite() && *size > 0.0)
    {
        return WidgetNode::column([]);
    }
    let defaults = options.variant.defaults();
    let word = options.word.as_deref().unwrap_or(defaults.word);
    let jp = options.jp.as_deref().unwrap_or(defaults.jp);
    let tag = options.tag.as_deref().unwrap_or(defaults.tag);
    let colors = flash_colors(theme, visuals);
    let effect = word_effect(visuals, options);
    let background = match options.variant {
        AlertFlashVariant::Emergency => colors.ground,
        AlertFlashVariant::Danger => colors.field,
        AlertFlashVariant::Alert => colors.field_alert,
    };
    let content = match options.variant {
        AlertFlashVariant::Emergency => emergency(theme, options, colors, word, jp, effect),
        AlertFlashVariant::Danger => danger(theme, options, colors, word, jp, tag, effect),
        AlertFlashVariant::Alert => alert(theme, options, colors, word, tag, effect),
    };
    let [width, height] = options.viewport;
    let layout = UiLayoutNode {
        clip_contents: true,
        ..Default::default()
    };
    let mut surface_style = UiInlineStyle::default();
    surface_style.set(UiStyleProperty::Background, UiStyleValue::Color(background));
    surface_style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(0.0));
    surface_style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(0.0));
    WidgetNode::column([content])
        .with_layout(layout)
        .with_style(surface_style)
        .with_width(UiLength::Px(width))
        .with_height(UiLength::Px(height))
        .with_paint(Primitive::RoundedRect {
            rect: ClipRect {
                x: 0.0,
                y: 0.0,
                width,
                height,
            },
            radius: 0.0,
            color: background,
        })
        .with_role("alert")
        .with_accessible_name(format!("{word} {jp}"))
        .with_live_region(UiLiveRegion::assertive().atomic())
}

/// Mount a full-window flash in BBUI's native window modal scope. The host
/// advances its clock and calls `dismiss_dialog` when `completion_due` becomes
/// true. Escape emits `ModalEvent::Escape`, which the host handles as `onDone`.
pub fn show_alert_flash(
    world: &mut World,
    window: Entity,
    theme: &EvaTheme,
    options: &AlertFlashOptions,
    visuals: &EvaVisuals,
) -> Result<(), bbui::modal::ModalError> {
    let Some(window_state) = world.get::<Window>(window) else {
        return Err(bbui::modal::ModalError::MissingWindow);
    };
    let mut options = options.clone();
    options.open = true;
    options.contained = false;
    options.viewport = [
        window_state.resolution.width(),
        window_state.resolution.height(),
    ];
    let word = options
        .word
        .as_deref()
        .unwrap_or(options.variant.defaults().word);
    ModalDialog::new(word, "", Vec::new())
        .with_content(alert_flash_source(theme, &options, visuals).with_key("flash:scene"))
        .with_escape_dismissal(true)
        .full_screen()
        .show(world, window)?;
    if let Some(&root) = world
        .get_resource::<UiModalScopes>()
        .and_then(|scopes| scopes.0.get(&window))
    {
        world.entity_mut(root).insert(AlertFlashMount {
            theme: theme.clone(),
            visuals: visuals.clone(),
        });
    }
    Ok(())
}

#[derive(Component, Debug, Clone)]
struct AlertFlashMount {
    theme: EvaTheme,
    visuals: EvaVisuals,
}

/// Bound motion targets for an already mounted card. Bind once after layout,
/// then update only retained components on each host clock tick. Rebuild the
/// card when its variant, wording, or theme changes. Window-bound cards
/// reconcile their content when the window viewport changes.
#[derive(Debug, Default)]
pub struct AlertFlashHandle {
    root: Option<Entity>,
    scene: Option<Entity>,
    window: Option<Entity>,
    mount: Option<AlertFlashMount>,
    viewport: Option<[f32; 2]>,
    track: Option<Entity>,
    words: [Option<Entity>; 6],
    plates: [Option<Entity>; 2],
    tapes: [Option<Entity>; 2],
    tags: [Option<Entity>; 2],
    caution_bar: Option<Entity>,
    caution_tag: Option<Entity>,
    advance_px: Option<f32>,
    last_frame: Option<AlertFlashFrame>,
}

impl AlertFlashHandle {
    /// Bind a flash mounted by `show_alert_flash` in the window modal scope.
    pub fn bind_window(world: &World, window: Entity) -> Option<Self> {
        let root = *world.get_resource::<UiModalScopes>()?.0.get(&window)?;
        let mut handle = Self::bind(world, root);
        handle.window = Some(window);
        handle.mount = world.get::<AlertFlashMount>(root).cloned();
        handle.viewport = world
            .get::<Window>(window)
            .map(|state| [state.resolution.width(), state.resolution.height()]);
        Some(handle)
    }

    pub fn bind(world: &World, root: Entity) -> Self {
        let mut handle = Self {
            root: Some(root),
            ..Default::default()
        };
        let mut stack = vec![root];
        while let Some(entity) = stack.pop() {
            if let Some(key) = world.get::<UiKey>(entity) {
                match key.0.as_str() {
                    "flash:scene" => handle.scene = Some(entity),
                    "flash:track" => handle.track = Some(entity),
                    "flash:plates:top" => handle.plates[0] = Some(entity),
                    "flash:plates:bottom" => handle.plates[1] = Some(entity),
                    "flash:tape:top" => handle.tapes[0] = Some(entity),
                    "flash:tape:bottom" => handle.tapes[1] = Some(entity),
                    "flash:tag:top" => handle.tags[0] = Some(entity),
                    "flash:tag:bottom" => handle.tags[1] = Some(entity),
                    "flash:caution:bar" => handle.caution_bar = Some(entity),
                    "flash:caution:tag" => handle.caution_tag = Some(entity),
                    value if value.starts_with("flash:word:") => {
                        if let Ok(index) = value[11..].parse::<usize>()
                            && let Some(slot) = handle.words.get_mut(index)
                        {
                            *slot = Some(entity);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(children) = world.get::<Children>(entity) {
                stack.extend(children.iter());
            }
        }
        handle
    }

    pub fn advance(&mut self, world: &mut World, options: &AlertFlashOptions) {
        if !options.open {
            return;
        }
        let mut resized = options.clone();
        if let Some(window) = self.window.and_then(|entity| world.get::<Window>(entity)) {
            resized.viewport = [window.resolution.width(), window.resolution.height()];
        }
        if self
            .viewport
            .is_some_and(|viewport| viewport != resized.viewport)
            && !self.rebuild_for_viewport(world, &resized)
        {
            return;
        }
        let options = &resized;
        let frame = options.frame();
        let previous = self.last_frame;
        if previous == Some(frame) {
            return;
        }
        self.last_frame = Some(frame);
        if self.advance_px.is_none()
            && let (Some(first), Some(second)) = (self.words[0], self.words[1])
            && let (Some(a), Some(b)) = (
                world.get::<UiLayoutResult>(first),
                world.get::<UiLayoutResult>(second),
            )
        {
            let advance = b.rect.x - a.rect.x;
            if advance.is_finite() && advance > 0.0 {
                self.advance_px = Some(advance);
            }
        }
        let scroll_changed = previous.is_none_or(|last| last.scroll != frame.scroll);
        let drift_changed = previous.is_none_or(|last| last.drift != frame.drift);
        let blink_changed = previous.is_none_or(|last| last.blink != frame.blink);
        let fade_changed = previous.is_none_or(|last| last.fade != frame.fade);
        if scroll_changed && let (Some(track), Some(advance)) = (self.track, self.advance_px) {
            move_x(world, track, -frame.scroll * advance);
        }
        if drift_changed && options.variant == AlertFlashVariant::Emergency {
            for entity in self.plates.into_iter().flatten() {
                move_x(world, entity, -options.viewport[0] * 0.25 * frame.drift);
            }
        }
        if scroll_changed || (options.variant == AlertFlashVariant::Emergency && blink_changed) {
            for entity in self.tapes.into_iter().flatten() {
                if let Some(mut paint) = world.get_mut::<UiPaint>(entity) {
                    let _ = crate::gpu_paint::edit_recipe(&mut paint.0, |recipe| {
                        if let crate::gpu_paint::EvaGpuPaint::AlarmTape { phase, color, .. } =
                            recipe
                        {
                            if scroll_changed {
                                *phase = frame.scroll;
                            }
                            if options.variant == AlertFlashVariant::Emergency && blink_changed {
                                color.3 = frame.blink;
                            }
                        }
                    });
                }
            }
        }
        let word_opacity = match options.variant {
            AlertFlashVariant::Emergency => 1.0,
            AlertFlashVariant::Danger => frame.blink,
            AlertFlashVariant::Alert => frame.fade,
        };
        if match options.variant {
            AlertFlashVariant::Emergency => previous.is_none(),
            AlertFlashVariant::Danger => blink_changed,
            AlertFlashVariant::Alert => fade_changed,
        } {
            for entity in self.words.into_iter().flatten() {
                set_opacity(world, entity, word_opacity);
            }
        }
        if blink_changed && options.variant == AlertFlashVariant::Danger {
            for entity in self.tags.into_iter().flatten() {
                set_opacity(world, entity, frame.blink);
                if let Some(mut paint) = world.get_mut::<UiPaint>(entity)
                    && let Primitive::RoundedBorder { color, .. } = &mut paint.0
                {
                    color.3 = frame.blink;
                }
            }
        }
        if fade_changed && options.variant == AlertFlashVariant::Alert {
            if let Some(entity) = self.caution_tag {
                set_opacity(world, entity, 1.0 - frame.fade);
            }
            if let Some(entity) = self.caution_bar
                && let Some(mut paint) = world.get_mut::<UiPaint>(entity)
                && let Primitive::RoundedRect { color, .. } = &mut paint.0
            {
                color.3 = 1.0 - frame.fade;
            }
        }
    }

    fn rebuild_for_viewport(&mut self, world: &mut World, options: &AlertFlashOptions) -> bool {
        let (Some(root), Some(scene), Some(mount)) = (self.root, self.scene, self.mount.as_ref())
        else {
            return false;
        };
        let tree = bbui_widgets::WidgetTree::new(
            alert_flash_source(&mount.theme, options, &mount.visuals).with_key("flash:scene"),
        );
        if tree.reconcile(world, scene).is_err() {
            return false;
        }
        let mut rebound = Self::bind(world, root);
        rebound.window = self.window;
        rebound.mount = self.mount.clone();
        rebound.viewport = Some(options.viewport);
        *self = rebound;
        true
    }
}

fn move_x(world: &mut World, entity: Entity, x: f32) {
    let unchanged = world.get::<UiInlineStyle>(entity).is_some_and(|style| {
        matches!(style.0.get(&UiStyleProperty::TranslateX), Some(UiStyleValue::Scalar(value)) if *value == x)
    });
    if !unchanged && let Some(mut style) = world.get_mut::<UiInlineStyle>(entity) {
        style.set(UiStyleProperty::TranslateX, UiStyleValue::Scalar(x));
    }
}

fn set_opacity(world: &mut World, entity: Entity, opacity: f32) {
    let unchanged = world.get::<UiInlineStyle>(entity).is_some_and(|style| {
        matches!(style.0.get(&UiStyleProperty::Opacity), Some(UiStyleValue::Scalar(value)) if *value == opacity)
    });
    if !unchanged && let Some(mut style) = world.get_mut::<UiInlineStyle>(entity) {
        style.set(UiStyleProperty::Opacity, UiStyleValue::Scalar(opacity));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_flash_uses_custom_palette_and_keeps_background_override_consistent() {
        let mut theme = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
        let stock = flash_colors(&theme, &EvaVisuals::default());
        assert_eq!(stock.ground, source_rgb(0x09090b));
        theme.palette.focus = source_rgb(0xabcdef);
        assert_eq!(
            flash_colors(&theme, &EvaVisuals::default()).ground,
            stock.ground
        );
        theme.palette.background = source_rgb(0x123456);
        theme.palette.danger = source_rgb(0xab1234);
        theme.palette.caution = source_rgb(0xcda532);
        let custom = flash_colors(&theme, &EvaVisuals::default());
        assert_eq!(custom.ground, theme.palette.background);
        assert_eq!(custom.red, theme.palette.danger);
        assert_eq!(custom.word, theme.palette.caution);
        assert_eq!(custom.field_alert, theme.palette.background);

        let override_background = source_rgb(0x231234);
        let overridden = flash_colors(
            &theme,
            &EvaVisuals {
                background: Some(override_background),
                ..Default::default()
            },
        );
        assert_eq!(overridden.ground, override_background);
        assert_eq!(overridden.field_alert, override_background);
        assert_eq!(
            overridden.red_deep,
            overridden.red.mix(override_background, 0.45)
        );
    }

    #[test]
    fn original_alert_uses_the_visual_background_override() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let background = source_rgb(0x241122);
        let visuals = EvaVisuals {
            background: Some(background),
            ..Default::default()
        };
        let options = AlertFlashOptions::new(AlertFlashVariant::Alert, [800.0, 450.0]);
        let node = alert_flash_source(&theme, &options, &visuals);
        assert!(
            matches!(node.component::<bbui_render::UiPaint>().cloned(), Some(UiPaint(Primitive::RoundedRect { color, .. })) if color == background)
        );
    }

    #[test]
    fn host_completion_and_escape_follow_the_published_contract() {
        let mut options = AlertFlashOptions::new(AlertFlashVariant::Emergency, [800.0, 450.0]);
        options.duration = Some(Duration::from_millis(900));
        options.elapsed = Duration::from_millis(899);
        assert!(!options.completion_due());
        assert!(options.escape_requests_completion());
        options.elapsed = Duration::from_millis(900);
        assert!(options.completion_due());
        options.contained = true;
        assert!(!options.escape_requests_completion());
        options.open = false;
        assert!(!options.completion_due());
        options.open = true;
        options.duration = Some(Duration::ZERO);
        assert!(
            !options.completion_due(),
            "source treats zero as no timeout"
        );
    }

    #[test]
    fn reduced_motion_stops_all_published_flash_motion() {
        let mut options = AlertFlashOptions::new(AlertFlashVariant::Alert, [800.0, 450.0]);
        options.elapsed = Duration::from_millis(723);
        let moving = options.frame();
        assert!(moving.scroll > 0.0);
        options.reduced_motion = true;
        assert_eq!(
            options.frame(),
            AlertFlashFrame {
                scroll: 0.0,
                drift: 0.0,
                blink: 1.0,
                fade: 1.0
            }
        );
    }

    #[test]
    fn flash_rate_is_capped_at_three_blinks_per_second() {
        let mut options = AlertFlashOptions::new(AlertFlashVariant::Danger, [800.0, 450.0]);
        options.elapsed = Duration::from_millis(300);
        options.rate = Some(30.0);
        assert_eq!(options.frame().blink, 0.06);
        options.rate = Some(3.0);
        assert_eq!(options.frame().blink, 0.06);
    }

    #[test]
    fn centered_word_stays_put_while_its_alarm_beat_continues() {
        let mut options = AlertFlashOptions::new(AlertFlashVariant::Danger, [800.0, 450.0]);
        options.align = AlertFlashAlign::Center;
        options.elapsed = Duration::from_millis(300);
        let frame = options.frame();
        assert_eq!(frame.scroll, 0.0);
        assert_eq!(frame.drift, 0.0);
        assert_eq!(frame.blink, 0.06);
    }

    #[test]
    fn word_gradient_is_static_until_host_opts_into_gpu_cycle() {
        let options = AlertFlashOptions::new(AlertFlashVariant::Emergency, [800.0, 450.0]);
        let colors = [Rgba(1.0, 0.4, 0.0, 1.0), Rgba(1.0, 0.0, 0.0, 1.0)];
        let visuals = EvaVisuals {
            gradient: colors.to_vec(),
            ..Default::default()
        };
        let effect = word_effect(&visuals, &options).unwrap_or_else(|| panic!("gradient effect"));
        assert_eq!(effect.cycle_seconds, 0.0);
        let mut animated = options;
        animated.gradient_cycle_seconds = Some(1.6);
        let effect = word_effect(&visuals, &animated).unwrap_or_else(|| panic!("gradient effect"));
        assert_eq!(effect.cycle_seconds, 1.6);
        animated.reduced_motion = true;
        let effect = word_effect(&visuals, &animated).unwrap_or_else(|| panic!("gradient effect"));
        assert_eq!(effect.cycle_seconds, 0.0);
        assert!(word_effect(&EvaVisuals::default(), &animated).is_none());
    }

    #[test]
    fn retained_marquee_uses_measured_word_advance_and_updates_only_bound_targets() {
        let mut world = World::new();
        let window = world.spawn_empty().id();
        let track = world
            .spawn((UiLayoutNode::row(0.0), UiInlineStyle::default()))
            .id();
        let make_word = |world: &mut World, x| {
            world
                .spawn((
                    UiInlineStyle::default(),
                    UiLayoutResult {
                        window,
                        rect: bbui_layout::Rect::new(x, 0.0, 80.0, 30.0),
                        clip: None,
                        z: 0,
                        content_size: [80.0, 30.0],
                        dpi_scale: 1.0,
                    },
                ))
                .id()
        };
        let first = make_word(&mut world, 10.0);
        let second = make_word(&mut world, 210.0);
        let mut handle = AlertFlashHandle {
            track: Some(track),
            words: [Some(first), Some(second), None, None, None, None],
            ..Default::default()
        };
        let mut options = AlertFlashOptions::new(AlertFlashVariant::Danger, [390.0, 240.0]);
        options.elapsed = Duration::from_millis(300);
        handle.advance(&mut world, &options);
        let expected = -options.frame().scroll * 200.0;
        let actual = world
            .get::<UiInlineStyle>(track)
            .and_then(|style| style.0.get(&UiStyleProperty::TranslateX))
            .and_then(|value| match value {
                UiStyleValue::Scalar(value) => Some(*value),
                _ => None,
            });
        assert!(actual.is_some_and(|actual| (actual - expected).abs() < 0.001));
        assert_eq!(handle.advance_px, Some(200.0));
        assert_eq!(
            world
                .get::<UiInlineStyle>(first)
                .and_then(|style| style.0.get(&UiStyleProperty::Opacity)),
            Some(&UiStyleValue::Scalar(0.06))
        );
        options.reduced_motion = true;
        handle.advance(&mut world, &options);
        assert_eq!(
            world
                .get::<UiInlineStyle>(track)
                .and_then(|style| style.0.get(&UiStyleProperty::TranslateX)),
            Some(&UiStyleValue::Scalar(0.0))
        );
    }
}
