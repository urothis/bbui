//! Text or native BBUI content in source slots that accept composed children.

use bbui_widgets::WidgetNode;

/// A source content slot. Text receives the widget's preset typography;
/// a node keeps its own semantics and may contain interactive BBUI widgets.
#[derive(Debug, Clone, PartialEq)]
pub enum EvaContent {
    Text(String),
    Node(Box<WidgetNode>),
}

impl EvaContent {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Node(_) => None,
        }
    }

    pub(crate) fn styled_node(&self, text_node: impl FnOnce(String) -> WidgetNode) -> WidgetNode {
        match self {
            Self::Text(text) => text_node(text.clone()),
            Self::Node(node) => (**node).clone(),
        }
    }
}

impl From<String> for EvaContent {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for EvaContent {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

impl From<WidgetNode> for EvaContent {
    fn from(value: WidgetNode) -> Self {
        Self::Node(Box::new(value))
    }
}
