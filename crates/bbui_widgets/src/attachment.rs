//! File and media attachment surfaces composed from existing BBUI controls.

use bbui_layout::{UiAlign, UiEdges, UiJustify, UiLayoutNode, UiLength};
use bbui_style::{ThemeColorToken, UiInlineStyle, UiStyleProperty, UiStyleValue};

use crate::{UiVisualEffects, WidgetNode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AttachmentStatus {
    Pending,
    Uploading,
    Processing,
    Failed,
    #[default]
    Complete,
}

impl AttachmentStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Waiting",
            Self::Uploading => "Uploading",
            Self::Processing => "Processing",
            Self::Failed => "Failed",
            Self::Complete => "Ready",
        }
    }

    fn color(self) -> ThemeColorToken {
        match self {
            Self::Failed => ThemeColorToken::Error,
            Self::Uploading | Self::Processing => ThemeColorToken::Accent,
            Self::Pending | Self::Complete => ThemeColorToken::MutedText,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AttachmentAxis {
    #[default]
    Horizontal,
    Vertical,
}

/// A presentational attachment. The host owns upload, retry, removal, and selection.
#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub media: Option<WidgetNode>,
    pub actions: Vec<WidgetNode>,
    pub status: AttachmentStatus,
    pub progress: Option<f32>,
    pub axis: AttachmentAxis,
    pub effects: Option<UiVisualEffects>,
}

impl Attachment {
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            id: None,
            name: name.into(),
            description: description.into(),
            media: None,
            actions: Vec::new(),
            status: AttachmentStatus::Complete,
            progress: None,
            axis: AttachmentAxis::Horizontal,
            effects: None,
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    fn keyed(&self, node: WidgetNode, part: &str) -> WidgetNode {
        match &self.id {
            Some(id) => node.with_key(format!("attachment:{id}:{part}")),
            None => node,
        }
    }

    pub fn media(mut self, media: WidgetNode) -> Self {
        self.media = Some(media);
        self
    }

    pub fn action(mut self, action: WidgetNode) -> Self {
        self.actions.push(action);
        self
    }

    pub fn status(mut self, status: AttachmentStatus) -> Self {
        self.status = status;
        self
    }

    pub fn progress(mut self, value: f32) -> Self {
        self.progress = value.is_finite().then_some(value.clamp(0.0, 1.0));
        self
    }

    pub fn axis(mut self, axis: AttachmentAxis) -> Self {
        self.axis = axis;
        self
    }

    pub fn effects(mut self, effects: UiVisualEffects) -> Self {
        self.effects = Some(effects);
        self
    }

    fn media_view(&self) -> WidgetNode {
        let mut style = UiInlineStyle::default();
        style.set_color_token(
            UiStyleProperty::Background,
            ThemeColorToken::DisabledSurface,
        );
        style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(0.0));
        style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(5.0));
        self.keyed(
            WidgetNode::column([self
                .media
                .clone()
                .unwrap_or_else(|| WidgetNode::label("▧").with_accessible_name("File preview"))]),
            "media",
        )
        .with_role("box")
        .with_layout(UiLayoutNode {
            align_items: UiAlign::Center,
            justify_content: UiJustify::Center,
            ..UiLayoutNode::column(0.0)
        })
        .with_style(style)
        .with_width(if self.axis == AttachmentAxis::Vertical {
            UiLength::Fill(1.0)
        } else {
            UiLength::Px(46.0)
        })
        .with_height(UiLength::Px(if self.axis == AttachmentAxis::Vertical {
            126.0
        } else {
            46.0
        }))
        .with_padding(UiEdges::all(8.0))
    }

    pub fn view(&self) -> WidgetNode {
        let mut heading = UiInlineStyle::default();
        heading.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::Text);
        heading.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(13.0));
        let mut detail = UiInlineStyle::default();
        detail.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::MutedText);
        detail.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(11.0));
        let mut status_style = detail.clone();
        status_style.set_color_token(UiStyleProperty::Foreground, self.status.color());
        let mut content = vec![
            self.keyed(WidgetNode::label(&self.name), "name")
                .with_role("ellipsis-label")
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Px(22.0))
                .with_style(heading),
            self.keyed(WidgetNode::label(&self.description), "description")
                .with_role("ellipsis-label")
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Px(20.0))
                .with_style(detail),
            self.keyed(WidgetNode::label(self.status.label()), "status")
                .with_height(UiLength::Px(18.0))
                .with_style(status_style),
        ];
        if self.status == AttachmentStatus::Uploading
            && let Some(progress) = self.progress
        {
            content.push(
                self.keyed(WidgetNode::progress(progress), "progress")
                    .with_width(UiLength::Fill(1.0))
                    .with_height(UiLength::Px(8.0)),
            );
        }
        let actions = (!self.actions.is_empty()).then(|| {
            self.keyed(WidgetNode::row(self.actions.clone()), "actions")
                .with_gap(6.0)
        });
        if self.axis == AttachmentAxis::Horizontal
            && let Some(actions) = &actions
        {
            content.push(actions.clone());
        }
        let content = self
            .keyed(WidgetNode::column(content), "content")
            .with_gap(4.0)
            .with_width(UiLength::Fill(1.0));
        let mut children = vec![self.media_view(), content];
        if self.axis == AttachmentAxis::Vertical
            && let Some(actions) = actions
        {
            children.push(actions);
        }
        let mut style = UiInlineStyle::default();
        style.set_color_token(UiStyleProperty::Background, ThemeColorToken::Surface);
        style.set_color_token(UiStyleProperty::BorderColor, ThemeColorToken::Border);
        style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(1.0));
        style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(8.0));
        let card = match self.axis {
            AttachmentAxis::Horizontal => WidgetNode::row(children),
            AttachmentAxis::Vertical => WidgetNode::column(children),
        };
        let card = self
            .keyed(card, "card")
            .with_role("box")
            .with_accessible_name(format!("{}: {}", self.name, self.status.label()))
            .with_style(style)
            .with_width(UiLength::Fill(1.0))
            .with_padding(UiEdges::all(11.0))
            .with_gap(10.0);
        if let Some(effects) = &self.effects {
            card.with_visual_effects(effects.clone())
        } else {
            card
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_only_appears_for_determinate_uploads() {
        let uploading = Attachment::new("photo.png", "PNG")
            .id("upload")
            .status(AttachmentStatus::Uploading)
            .progress(0.6)
            .view();
        assert!(
            uploading.children[1]
                .children
                .iter()
                .any(|child| child.key.as_deref() == Some("attachment:upload:progress"))
        );
        let failed = Attachment::new("photo.png", "PNG")
            .id("failed")
            .status(AttachmentStatus::Failed)
            .progress(0.6)
            .view();
        assert!(
            !failed.children[1]
                .children
                .iter()
                .any(|child| child.key.as_deref() == Some("attachment:failed:progress"))
        );
    }

    #[test]
    fn card_and_preview_fill_the_available_container() {
        let horizontal = Attachment::new("long-document-name.pdf", "PDF").view();
        assert_eq!(horizontal.layout.unwrap().size.width, UiLength::Fill(1.0));
        assert_eq!(
            horizontal.children[1].children[0].role.as_deref(),
            Some("ellipsis-label")
        );
        let vertical = Attachment::new("cover.png", "PNG")
            .axis(AttachmentAxis::Vertical)
            .view();
        assert_eq!(
            vertical.children[0].layout.unwrap().size.width,
            UiLength::Fill(1.0)
        );
    }
}
