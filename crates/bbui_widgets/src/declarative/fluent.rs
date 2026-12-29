//! Shortcuts write the same typed declarations as the long-form builders.
use super::*;
use bbui_layout::UiJustify;
use bbui_style::{
    ThemeColorToken as Token, UiStateStyles, UiStyleProperty as P, UiStyleState, UiStyleValue as V,
};
impl WidgetNode {
    pub fn property(mut self, property: P, value: V) -> Self {
        self.style.get_or_insert_default().set(property, value);
        self
    }
    pub fn fg(self, token: Token) -> Self {
        self.property(P::Foreground, V::ColorToken(token))
    }
    pub fn bg(self, token: Token) -> Self {
        self.property(P::Background, V::ColorToken(token))
    }
    pub fn muted(self) -> Self {
        self.fg(Token::MutedText)
    }
    pub fn surface(self) -> Self {
        self.bg(Token::Surface)
    }
    pub fn primary(self) -> Self {
        self.bg(Token::SelectedSurface).fg(Token::Accent)
    }
    pub fn rounded_md(self) -> Self {
        self.property(P::CornerRadius, V::Scalar(6.))
    }
    pub fn rounded_lg(self) -> Self {
        self.property(P::CornerRadius, V::Scalar(10.))
    }
    pub fn border(self) -> Self {
        self.property(P::BorderWidth, V::Scalar(1.))
            .property(P::BorderColor, V::ColorToken(Token::Border))
    }
    pub fn text_size(self, px: f32) -> Self {
        self.property(P::FontSize, V::Scalar(px.max(1.)))
    }
    pub fn text_sm(self) -> Self {
        self.text_size(13.)
    }
    pub fn text_lg(self) -> Self {
        self.text_size(19.)
    }
    pub fn bold(self) -> Self {
        self.with_font_face(UiFontFace::new(bbui_text::UI_DEFAULT_FONT_FAMILY, 700))
    }
    /// Spacing scale in four logical pixel steps. Use with_gap for raw pixels.
    pub fn gap(self, steps: u16) -> Self {
        self.with_gap(f32::from(steps) * 4.)
    }
    pub fn p(self, steps: u16) -> Self {
        self.with_padding(UiEdges::all(f32::from(steps) * 4.))
    }
    pub fn px(self, steps: u16) -> Self {
        let mut edges = self
            .layout
            .unwrap_or_else(|| layout_for(&self.spec))
            .padding;
        edges.left = f32::from(steps) * 4.;
        edges.right = edges.left;
        self.with_padding(edges)
    }
    pub fn py(self, steps: u16) -> Self {
        let mut edges = self
            .layout
            .unwrap_or_else(|| layout_for(&self.spec))
            .padding;
        edges.top = f32::from(steps) * 4.;
        edges.bottom = edges.top;
        self.with_padding(edges)
    }
    pub fn justify(self, value: UiJustify) -> Self {
        self.property(P::JustifyContent, V::Justify(value))
    }
    pub fn when_state(mut self, state: UiStyleState, style: UiInlineStyle) -> Self {
        if let Some(overrides) = self.component_mut::<UiStateStyles>() {
            overrides.0.push((state, style));
            self
        } else {
            self.with_component(UiStateStyles(vec![(state, style)]))
        }
    }
    pub fn hover_bg(self, token: Token) -> Self {
        let mut s = UiInlineStyle::default();
        s.set_color_token(P::Background, token);
        self.when_state(UiStyleState::HOVERED, s)
    }
}

impl WidgetNode {
    fn modify_layout(mut self, edit: impl FnOnce(&mut UiLayoutNode)) -> Self {
        let mut layout = self.layout.unwrap_or_else(|| layout_for(&self.spec));
        edit(&mut layout);
        self.layout = Some(layout);
        self
    }
    pub fn absolute(self, offsets: bbui_layout::UiInsets) -> Self {
        self.modify_layout(|n| n.absolute = Some(offsets))
    }
    pub fn aspect_ratio(self, width: f32, height: f32) -> Self {
        self.modify_layout(|n| {
            n.aspect_ratio = Some(width / height).filter(|v| v.is_finite() && *v > 0.)
        })
    }
    pub fn align_self(self, align: UiAlign) -> Self {
        self.modify_layout(|n| n.align_self = Some(align))
    }
    pub fn compact_below(self, width: f32, mode: UiLayoutMode) -> Self {
        self.modify_layout(|n| n.compact = Some((width, mode)))
    }
    pub fn clamp_width(self, min: f32, preferred: UiLength, max: f32) -> Self {
        self.with_width(preferred)
            .property(P::MinWidth, V::Scalar(min.max(0.)))
            .property(P::MaxWidth, V::Scalar(max.max(min)))
    }
}
