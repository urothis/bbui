use crate::LcarsGeometry;
use bbui_layout::UiLength::Px;
use bbui_style::{
    Rgba, Theme, UiInlineStyle, UiStyleProperty as Prop, UiStyleValue as Value, UiThemeScope,
};
use bbui_text::UiFontFace;
use bbui_widgets::WidgetNode;

pub(crate) const FACE: &str = "BBUI Eva Barlow Condensed Medium";

/// Structural colors. Use the surrounding background for the elbow cutouts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsolePalette {
    pub background: Rgba,
    pub upper: Rgba,
    pub lower: Rgba,
    pub accent: Rgba,
}

impl Default for ConsolePalette {
    fn default() -> Self {
        Self {
            background: Rgba(0., 0., 0., 1.),
            upper: Rgba(0.43, 0.46, 0.78, 1.),
            lower: Rgba(0.56, 0.61, 0.88, 1.),
            accent: Rgba(0.83, 0.68, 0.40, 1.),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRole {
    Title,
    Plate,
    Substatus,
    Report,
    Status,
    Readout,
    Numeric,
    Caption,
    Key,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LcarsTypography {
    pub face: UiFontFace,
    pub title: f32,
    pub report: f32,
    pub status: f32,
    pub readout: f32,
    pub numeric: f32,
    pub caption: f32,
    pub plate: f32,
    pub substatus: f32,
    pub key: f32,
    pub horizontal_scale: f32,
    pub numeric_scale: f32,
    pub letter_spacing: f32,
}

impl Default for LcarsTypography {
    fn default() -> Self {
        Self {
            face: UiFontFace::new(FACE, 500),
            title: 44.,
            report: 28.,
            status: 35.,
            readout: 25.,
            numeric: 18.,
            caption: 19.,
            plate: 17.,
            substatus: 31.,
            key: 18.,
            horizontal_scale: 0.67,
            numeric_scale: 0.68,
            letter_spacing: 0.25,
        }
    }
}

impl LcarsTypography {
    pub fn size(&self, role: TextRole) -> f32 {
        match role {
            TextRole::Title => self.title,
            TextRole::Plate => self.plate,
            TextRole::Substatus => self.substatus,
            TextRole::Report => self.report,
            TextRole::Status => self.status,
            TextRole::Readout => self.readout,
            TextRole::Numeric => self.numeric,
            TextRole::Caption => self.caption,
            TextRole::Key => self.key,
        }
    }
}

/// Typed LCARS tokens. Native controls inherit their semantic equivalents.
#[derive(Clone, Debug, PartialEq)]
pub struct LcarsTheme {
    pub palette: ConsolePalette,
    pub geometry: LcarsGeometry,
    pub typography: LcarsTypography,
    pub readout: Rgba,
    pub highlight: Rgba,
    pub selected: Rgba,
    pub error: Rgba,
    pub surface: Rgba,
}

impl Default for LcarsTheme {
    fn default() -> Self {
        Self {
            palette: ConsolePalette::default(),
            geometry: LcarsGeometry::default(),
            typography: LcarsTypography::default(),
            readout: Rgba(0.56, 0.67, 0.98, 1.),
            highlight: Rgba(0.72, 0.83, 1., 1.),
            selected: Rgba(0.96, 0.79, 0.48, 1.),
            error: Rgba(1., 0.42, 0.36, 1.),
            surface: Rgba(0.12, 0.11, 0.21, 1.),
        }
    }
}

impl LcarsTheme {
    pub fn scope(&self) -> UiThemeScope {
        UiThemeScope::new(Theme {
            background: self.palette.background,
            surface: self.surface,
            accent: self.selected,
            error: self.error,
            text: self.palette.lower,
            ..Theme::default()
        })
        .with_tokens(self.clone())
    }

    pub fn label(&self, role: TextRole, text: impl Into<String>) -> WidgetNode {
        let ink = match role {
            TextRole::Status | TextRole::Substatus => self.highlight,
            TextRole::Numeric => self.palette.lower,
            TextRole::Caption | TextRole::Plate | TextRole::Key => self.palette.background,
            _ => self.readout,
        };
        self.label_in(role, text, ink)
    }

    pub fn label_in(&self, role: TextRole, text: impl Into<String>, ink: Rgba) -> WidgetNode {
        let t = &self.typography;
        let size = t.size(role);
        let mut style = UiInlineStyle::default();
        style.set(Prop::Foreground, Value::Color(ink));
        style.set(Prop::FontSize, Value::Scalar(size));
        WidgetNode::label(text)
            .with_style(style)
            .with_font_face(t.face.clone())
            .with_label_horizontal_scale(match role {
                TextRole::Numeric => t.numeric_scale,
                TextRole::Key => 1.,
                _ => t.horizontal_scale,
            })
            .with_letter_spacing(t.letter_spacing)
            .with_height(Px(if role == TextRole::Numeric {
                size * 17. / 18.
            } else {
                size * 1.04
            }))
    }

    /// Wrap a native button in a lower-right rail caption. The caller can
    /// attach an ID and key to the button before passing it in.
    pub fn rail_key(
        &self,
        button: WidgetNode,
        name: &str,
        selected: bool,
        compact: bool,
    ) -> WidgetNode {
        let field = if selected {
            self.highlight
        } else if compact {
            self.palette.upper
        } else {
            self.palette.lower
        };
        let mut style = UiInlineStyle::default();
        style.set(Prop::Background, Value::Color(field));
        style.set(Prop::Foreground, Value::Color(self.palette.background));
        style.set(Prop::FontSize, Value::Scalar(self.typography.key));
        style.set(Prop::BorderWidth, Value::Scalar(0.));
        style.set(Prop::CornerRadius, Value::Scalar(0.));
        let button = button
            .with_accessible_name(name)
            .with_toggle_pressed(selected)
            .with_style(style)
            .with_width(bbui_layout::UiLength::Percent(1.))
            .with_height(bbui_layout::UiLength::Percent(1.));
        let caption = self
            .label(TextRole::Caption, name)
            .with_layout(bbui_layout::UiLayoutNode {
                z_index: 4,
                ..bbui_layout::UiLayoutNode::leaf(
                    Px(self.geometry.rail_width() * 51. / 98.),
                    Px(self.typography.caption + 6.),
                )
            })
            .with_role("presentation")
            .with_hit_test_excluded();
        WidgetNode::overlay([button, caption])
            .with_width(Px(self.geometry.rail_width()))
            .with_align_items(bbui_layout::UiAlign::End)
    }

    /// A native, controlled checkbox. Refresh its caption on host reconciliation.
    pub fn channel_key(&self, name: &str, checked: bool) -> WidgetNode {
        let state = if checked { "ON" } else { "OFF" };
        let mut key = UiInlineStyle::default();
        key.set(Prop::Foreground, Value::Color(self.palette.background));
        key.set(Prop::Background, Value::Color(self.palette.lower));
        key.set(Prop::AccentColor, Value::Color(self.selected));
        key.set(
            Prop::CornerRadius,
            Value::Scalar(self.geometry.key_height() * 0.5),
        );
        key.set(Prop::FontSize, Value::Scalar(self.typography.key));
        WidgetNode::checkbox(format!("{name}    {state}"), checked)
            .with_accessible_name(name)
            .with_role("segmented-toggle")
            .with_font_face(self.typography.face.clone())
            .with_style(key)
            .with_width(Px(154.))
            .with_height(Px(self.geometry.key_height()))
    }
}
