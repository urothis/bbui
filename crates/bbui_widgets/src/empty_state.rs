//! Composable empty views for collections, searches, and workspaces.

use bbui_layout::{UiAlign, UiEdges, UiJustify, UiLayoutNode, UiLength};
use bbui_style::{ThemeColorToken, UiInlineStyle, UiStyleProperty, UiStyleValue};

use crate::{UiTextEffects, WidgetNode, WidgetSpec};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmptyAlignment {
    #[default]
    Center,
    Leading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmptySurface {
    #[default]
    Plain,
    Filled,
    Outlined,
}

/// A presentational empty state. The caller owns the action and its event handling.
#[derive(Debug, Clone, PartialEq)]
pub struct EmptyState {
    pub id: Option<String>,
    pub title: String,
    pub description: String,
    pub media: Option<WidgetNode>,
    pub action: Option<WidgetNode>,
    pub alignment: EmptyAlignment,
    pub surface: EmptySurface,
    pub compact: bool,
    pub title_effects: Option<UiTextEffects>,
}

impl EmptyState {
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            id: None,
            title: title.into(),
            description: description.into(),
            media: None,
            action: None,
            alignment: EmptyAlignment::Center,
            surface: EmptySurface::Plain,
            compact: false,
            title_effects: None,
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    fn keyed(&self, node: WidgetNode, part: &str) -> WidgetNode {
        match &self.id {
            Some(id) => node.with_key(format!("empty:{id}:{part}")),
            None => node,
        }
    }

    fn text_aligned(&self, node: WidgetNode) -> WidgetNode {
        if self.alignment == EmptyAlignment::Center {
            node.with_role("centered-label")
        } else {
            node
        }
    }

    fn slot_aligned(&self, child: WidgetNode) -> WidgetNode {
        WidgetNode::row([child]).with_layout(UiLayoutNode {
            justify_content: if self.alignment == EmptyAlignment::Center {
                UiJustify::Center
            } else {
                UiJustify::Start
            },
            ..UiLayoutNode::row(0.0)
        })
    }

    pub fn media(mut self, media: WidgetNode) -> Self {
        self.media = Some(media);
        self
    }

    pub fn action(mut self, action: WidgetNode) -> Self {
        self.action = Some(action);
        self
    }

    pub fn alignment(mut self, alignment: EmptyAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    pub fn surface(mut self, surface: EmptySurface) -> Self {
        self.surface = surface;
        self
    }

    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    pub fn title_effects(mut self, effects: UiTextEffects) -> Self {
        self.title_effects = Some(effects);
        self
    }

    pub fn view(&self) -> WidgetNode {
        let mut heading = UiInlineStyle::default();
        heading.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::Text);
        heading.set(
            UiStyleProperty::FontSize,
            UiStyleValue::Scalar(if self.compact { 14.0 } else { 17.0 }),
        );
        let mut detail = UiInlineStyle::default();
        detail.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::MutedText);
        detail.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(12.5));
        let mut children = Vec::new();
        if let Some(media) = &self.media {
            let media = if matches!(media.spec, WidgetSpec::Label { .. }) {
                self.text_aligned(media.clone())
            } else {
                self.slot_aligned(media.clone())
            };
            children.push(self.keyed(media, "media"));
        }
        let mut title =
            self.text_aligned(WidgetNode::wrapped_label(&self.title).with_style(heading));
        if let Some(effects) = &self.title_effects {
            title = title.with_text_effects(effects.clone());
        }
        children.push(self.keyed(title, "title"));
        if !self.description.is_empty() {
            children.push(self.keyed(
                self.text_aligned(WidgetNode::wrapped_label(&self.description).with_style(detail)),
                "description",
            ));
        }
        if let Some(action) = &self.action {
            children.push(self.keyed(self.slot_aligned(action.clone()), "action"));
        }
        let mut style = UiInlineStyle::default();
        match self.surface {
            EmptySurface::Plain => {
                style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(0.0));
            }
            EmptySurface::Filled => {
                style.set_color_token(UiStyleProperty::Background, ThemeColorToken::Surface);
                style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(8.0));
            }
            EmptySurface::Outlined => {
                style.set_color_token(UiStyleProperty::Background, ThemeColorToken::Background);
                style.set_color_token(UiStyleProperty::BorderColor, ThemeColorToken::Border);
                style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(1.0));
                style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(8.0));
            }
        }
        let state = self
            .keyed(WidgetNode::column(children), "state")
            .with_accessible_name(&self.title)
            .with_layout(UiLayoutNode {
                align_items: UiAlign::Stretch,
                ..UiLayoutNode::column(0.0)
            })
            .with_style(style)
            .with_width(UiLength::Fill(1.0))
            .with_padding(UiEdges::all(if self.compact { 16.0 } else { 28.0 }))
            .with_gap(if self.compact { 6.0 } else { 10.0 });
        if self.surface == EmptySurface::Plain {
            state
        } else {
            state.with_role("box")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_composed_in_reading_order() {
        let node = EmptyState::new("No matches", "Try another search")
            .id("no-matches")
            .media(WidgetNode::label("⌕"))
            .action(WidgetNode::button("Clear search"))
            .view();
        assert_eq!(node.children.len(), 4);
        assert_eq!(
            node.children[0].key.as_deref(),
            Some("empty:no-matches:media")
        );
        assert_eq!(
            node.children[1].key.as_deref(),
            Some("empty:no-matches:title")
        );
        assert_eq!(
            node.children[2].key.as_deref(),
            Some("empty:no-matches:description")
        );
        assert_eq!(
            node.children[3].key.as_deref(),
            Some("empty:no-matches:action")
        );
        assert_eq!(node.accessible_name.as_deref(), Some("No matches"));
        for child in &node.children[..3] {
            assert_eq!(child.role.as_deref(), Some("centered-label"));
        }
        assert_eq!(node.layout.unwrap().align_items, UiAlign::Stretch);
        assert!(matches!(
            node.children[1].spec,
            WidgetSpec::Label { wrap: true, .. }
        ));
        assert!(matches!(
            node.children[2].spec,
            WidgetSpec::Label { wrap: true, .. }
        ));
        assert_eq!(
            node.children[3].layout.unwrap().justify_content,
            UiJustify::Center
        );
        let leading = EmptyState::new("No items", "Add one")
            .alignment(EmptyAlignment::Leading)
            .view();
        assert_ne!(leading.children[0].role.as_deref(), Some("centered-label"));
        assert_eq!(leading.layout.unwrap().align_items, UiAlign::Stretch);
        assert_ne!(leading.role.as_deref(), Some("box"));
    }
}
