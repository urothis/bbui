//! Inline feedback cards, also used to present floating toast entries.

use bbui_core::UiLiveRegion;
use bbui_layout::{UiEdges, UiLength};
use bbui_render::Primitive;
use bbui_style::{ThemeColorToken, UiInlineStyle, UiStyleProperty, UiStyleValue};

use crate::{UiVisualEffects, WidgetNode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertSeverity {
    Info,
    Success,
    Warning,
    Error,
}

impl AlertSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Success => "Success",
            Self::Warning => "Warning",
            Self::Error => "Error",
        }
    }

    pub fn color(self) -> ThemeColorToken {
        match self {
            Self::Info => ThemeColorToken::Accent,
            Self::Success => ThemeColorToken::Success,
            Self::Warning => ThemeColorToken::Warning,
            Self::Error => ThemeColorToken::Error,
        }
    }

    pub fn live_region(self) -> UiLiveRegion {
        match self {
            Self::Warning | Self::Error => UiLiveRegion::assertive().atomic(),
            Self::Info | Self::Success => UiLiveRegion::polite().atomic(),
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Info => 0,
            Self::Success => 1,
            Self::Warning => 2,
            Self::Error => 3,
        }
    }
}

fn text(size: f32, color: ThemeColorToken) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style.set_color_token(UiStyleProperty::Foreground, color);
    style
}

#[derive(Debug, Clone)]
pub struct AlertAppearance {
    pub card_style: UiInlineStyle,
    pub card_paint: Option<Primitive>,
    pub title_style: UiInlineStyle,
    pub message_style: UiInlineStyle,
    pub severity_styles: [UiInlineStyle; 4],
    pub severity_effects: [Option<UiVisualEffects>; 4],
    pub card_gap: f32,
    pub card_padding: UiEdges,
    pub severity_borders: bool,
    pub message_wrap_columns: usize,
    pub message_max_lines: usize,
}

impl Default for AlertAppearance {
    fn default() -> Self {
        let mut card_style = UiInlineStyle::default();
        card_style.set_color_token(UiStyleProperty::Background, ThemeColorToken::Surface);
        card_style.set_color_token(UiStyleProperty::BorderColor, ThemeColorToken::Border);
        card_style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(1.0));
        card_style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(7.0));
        Self {
            card_style,
            card_paint: None,
            title_style: text(13.0, ThemeColorToken::Text),
            message_style: text(12.0, ThemeColorToken::MutedText),
            severity_styles: [
                text(10.5, ThemeColorToken::Accent),
                text(10.5, ThemeColorToken::Success),
                text(10.5, ThemeColorToken::Warning),
                text(10.5, ThemeColorToken::Error),
            ],
            severity_effects: [None, None, None, None],
            card_gap: 5.0,
            card_padding: UiEdges::all(12.0),
            severity_borders: false,
            message_wrap_columns: 60,
            message_max_lines: 4,
        }
    }
}

/// Feedback content with optional host-owned action and dismiss controls.
#[derive(Debug, Clone, PartialEq)]
pub struct Alert {
    pub severity: AlertSeverity,
    pub title: Option<String>,
    pub message: String,
    pub action: Option<WidgetNode>,
    pub dismiss: Option<WidgetNode>,
    pub key_prefix: String,
    pub id: Option<String>,
}

impl Alert {
    pub fn new(severity: AlertSeverity, message: impl Into<String>) -> Self {
        Self {
            severity,
            title: None,
            message: message.into(),
            action: None,
            dismiss: None,
            key_prefix: "alert".into(),
            id: None,
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn action(mut self, action: WidgetNode) -> Self {
        self.action = Some(action);
        self
    }

    pub fn dismiss(mut self, dismiss: WidgetNode) -> Self {
        self.dismiss = Some(dismiss);
        self
    }

    pub fn identity(mut self, prefix: impl Into<String>, id: impl Into<String>) -> Self {
        self.key_prefix = prefix.into();
        self.id = Some(id.into());
        self
    }

    fn keyed(&self, node: WidgetNode, part: &str) -> WidgetNode {
        match &self.id {
            Some(id) => node.with_key(format!("{}:{part}:{id}", self.key_prefix)),
            None => node,
        }
    }

    pub fn view(&self) -> WidgetNode {
        self.view_with(&AlertAppearance::default())
    }

    pub fn view_with(&self, appearance: &AlertAppearance) -> WidgetNode {
        let title = self.title.as_deref().unwrap_or(self.severity.label());
        let header_height = self
            .dismiss
            .as_ref()
            .and_then(|node| node.layout)
            .and_then(|layout| match layout.size.height {
                UiLength::Px(height) => Some(height.max(23.0)),
                _ => None,
            })
            .unwrap_or(if self.dismiss.is_some() { 23.0 } else { 18.0 });
        let mut header = vec![
            WidgetNode::label(self.severity.label().to_uppercase())
                .with_style(appearance.severity_styles[self.severity.index()].clone())
                .with_width(UiLength::Fill(1.0)),
        ];
        if let Some(dismiss) = &self.dismiss {
            header.push(dismiss.clone());
        }
        let lines = wrap_message(
            &self.message,
            appearance.message_wrap_columns,
            appearance.message_max_lines,
        );
        let message_height = lines.len() as f32 * 17.0 + 6.0;
        let mut children = vec![
            WidgetNode::row(header).with_height(UiLength::Px(header_height)),
            WidgetNode::label(title).with_style(appearance.title_style.clone()),
            WidgetNode::column(lines.into_iter().enumerate().map(|(index, line)| {
                let mut label = WidgetNode::label(line)
                    .with_style(appearance.message_style.clone())
                    .with_height(UiLength::Px(17.0));
                if index == 0 {
                    label = self
                        .keyed(label, "message")
                        .with_accessible_name(&self.message)
                        .with_live_region(self.severity.live_region());
                }
                label
            }))
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Px(message_height)),
        ];
        if let Some(action) = &self.action {
            children.push(action.clone());
        }
        let mut card_style = appearance.card_style.clone();
        if appearance.severity_borders {
            card_style.set_color_token(UiStyleProperty::BorderColor, self.severity.color());
        }
        let mut card = WidgetNode::boxed(children);
        if let Some(id) = &self.id {
            card = card.with_key(format!("{}:{id}", self.key_prefix));
        }
        let card = if let Some(paint) = &appearance.card_paint {
            card.with_paint(paint.clone())
        } else {
            card
        };
        let card = card
            .with_role("alert")
            .with_accessible_name(format!("{}: {}", title, self.message))
            .with_style(card_style)
            .with_width(UiLength::Fill(1.0))
            .with_padding(appearance.card_padding)
            .with_gap(appearance.card_gap);
        if let Some(effects) = &appearance.severity_effects[self.severity.index()] {
            card.with_visual_effects(effects.clone())
        } else {
            card
        }
    }
}

fn wrap_message(message: &str, columns: usize, max_lines: usize) -> Vec<String> {
    let columns = columns.max(1);
    let max_lines = max_lines.max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in message.split_whitespace() {
        let word_len = word.chars().count();
        if !line.is_empty() && line.chars().count() + 1 + word_len > columns {
            lines.push(std::mem::take(&mut line));
        }
        if word_len > columns {
            for character in word.chars() {
                if line.chars().count() >= columns {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(character);
            }
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            while last.chars().count() >= columns {
                last.pop();
            }
            last.push('…');
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alert_keeps_full_message_for_accessibility_when_visually_truncated() {
        let message = "A long warning that cannot fit on the displayed line";
        let alert = Alert::new(AlertSeverity::Warning, message).identity("alert", "warning");
        let appearance = AlertAppearance {
            message_wrap_columns: 12,
            message_max_lines: 1,
            ..AlertAppearance::default()
        };
        let card = alert.view_with(&appearance);
        assert_eq!(card.children[2].children.len(), 1);
        assert_eq!(
            card.children[2].children[0].accessible_name.as_deref(),
            Some(message)
        );
        assert_eq!(
            card.children[2].children[0].key.as_deref(),
            Some("alert:message:warning")
        );
    }
}
