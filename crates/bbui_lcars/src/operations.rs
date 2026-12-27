//! Native BBUI feedback, modal lifecycle, disclosure and navigation.
use crate::{LcarsTheme, TextRole};
use bbui::modal::{ModalAction, ModalDialog, ModalDialogAppearance};
use bbui_layout::{
    UiEdges,
    UiLength::{Fill, Px},
};
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty as Prop, UiStyleValue as Value};
use bbui_widgets::{
    Alert, AlertAppearance, AlertSeverity, Slider, TooltipOptions, TreeModel, WidgetNode,
    menus::MenuEntry,
    navigation::{PageStep, Pages, ScrollThumb},
    telemetry::normalized_level,
};

fn ink(style: &mut UiInlineStyle, color: Rgba, size: f32) {
    style.set(Prop::Foreground, Value::Color(color));
    style.set(Prop::FontSize, Value::Scalar(size));
}
impl LcarsTheme {
    fn frame(&self, style: &mut UiInlineStyle, edge: Rgba) {
        style.set(Prop::Background, Value::Color(self.surface));
        style.set(Prop::BorderColor, Value::Color(edge));
        style.set(Prop::BorderWidth, Value::Scalar(2.));
        style.set(Prop::CornerRadius, Value::Scalar(0.));
    }
    pub fn alert_banner(&self, alert: &Alert) -> WidgetNode {
        let colors = [
            AlertSeverity::Info,
            AlertSeverity::Success,
            AlertSeverity::Warning,
            AlertSeverity::Error,
        ]
        .map(|s| self.severity_color(s));
        let edge = self.severity_color(alert.severity);
        let mut a = AlertAppearance {
            card_padding: UiEdges::all(8.),
            card_gap: self.geometry.gap(),
            ..Default::default()
        };
        self.frame(&mut a.card_style, edge);
        ink(&mut a.title_style, edge, self.typography.readout);
        ink(
            &mut a.message_style,
            self.highlight,
            self.typography.key.min(15.),
        );
        for (style, color) in a.severity_styles.iter_mut().zip(colors) {
            ink(style, color, self.typography.key);
        }
        alert
            .view_with(&a)
            .with_font_face(self.typography.face.clone())
    }

    pub fn dialog(&self, title: &str, message: &str, actions: Vec<ModalAction>) -> ModalDialog {
        let face = Some(self.typography.face.clone());
        let mut a = ModalDialogAppearance {
            title_font_face: face.clone(),
            message_font_face: face.clone(),
            action_font_face: face,
            action_height: Some(self.geometry.key_height()),
            gap: 10.,
            padding: UiEdges::all(16.),
            ..Default::default()
        };
        self.frame(&mut a.card_style, self.palette.upper);
        ink(&mut a.title_style, self.selected, self.typography.report);
        a.title_style.set(
            Prop::Height,
            Value::Length(Px(self.typography.report * 1.3)),
        );
        ink(&mut a.message_style, self.highlight, self.typography.key);
        ink(
            &mut a.action_style,
            self.palette.background,
            self.typography.key,
        );
        a.action_style
            .set(Prop::Background, Value::Color(self.palette.lower));
        a.action_style.set(
            Prop::CornerRadius,
            Value::Scalar(self.geometry.key_height() / 2.),
        );
        ModalDialog::new(title, message, actions).with_appearance(a)
    }

    /// Cancel comes first so the initial focused action is safe.
    pub fn confirmation(&self, title: &str, message: &str, confirm: &str) -> ModalDialog {
        let mut dialog = self.dialog(
            title,
            message,
            vec![
                ModalAction::new("cancel", "CANCEL"),
                ModalAction::new("confirm", confirm),
            ],
        );
        if let Some(a) = &mut dialog.appearance {
            let mut style = a.action_style.clone();
            style.set(Prop::Background, Value::Color(self.selected));
            a.action_styles.insert("confirm".into(), style);
        }
        dialog
    }
    pub fn tooltip(&self, text: &str, child: WidgetNode) -> WidgetNode {
        let mut style = UiInlineStyle::default();
        self.frame(&mut style, self.palette.upper);
        ink(&mut style, self.highlight, self.typography.key);
        WidgetNode::tooltip_with_options(
            text,
            child,
            TooltipOptions {
                padding_x_px: Some(10),
                padding_y_px: Some(6),
                ..Default::default()
            },
        )
        .with_style(style)
        .with_font_face(self.typography.face.clone())
    }
    pub fn context_menu(
        &self,
        label: &str,
        entries: impl IntoIterator<Item = MenuEntry>,
    ) -> WidgetNode {
        self.control(
            WidgetNode::context_menu(label, entries).with_accessible_name(label),
            self.surface,
            self.highlight,
            0.,
        )
    }
    pub fn disclosure(
        &self,
        label: &str,
        expanded: bool,
        children: impl IntoIterator<Item = WidgetNode>,
    ) -> WidgetNode {
        let mut style = UiInlineStyle::default();
        self.frame(&mut style, self.palette.upper);
        ink(&mut style, self.highlight, self.typography.key);
        WidgetNode::panel(label, expanded, children)
            .with_style(style)
            .with_font_face(self.typography.face.clone())
    }
    pub fn tree(&self, label: &str, mut tree: TreeModel<String>) -> WidgetNode {
        tree.row_height = self.geometry.key_height().round() as u32;
        self.control(
            WidgetNode::tree(label, tree).with_accessible_name(label),
            self.surface,
            self.highlight,
            0.,
        )
        .with_height(Px(self.geometry.key_height() * 5.))
    }
    pub fn progress(&self, label: &str, value: f32) -> WidgetNode {
        self.track(
            WidgetNode::progress(normalized_level(value)).with_accessible_name(label),
            self.selected,
            20,
        )
    }
    pub fn loading(&self, label: &str) -> WidgetNode {
        self.track(
            WidgetNode::indeterminate_progress().with_accessible_name(label),
            self.highlight,
            12,
        )
    }
    /// The slider emits a zero-based row offset. Use the same offset for the view.
    pub fn scrollbar(
        &self,
        label: &str,
        total: usize,
        visible: usize,
        offset: usize,
    ) -> Result<WidgetNode, &'static str> {
        if visible == 0 {
            return Err("a viewport must show at least one item");
        }
        let max = total.saturating_sub(visible);
        let model = Slider::with_kind(
            offset.min(max) as f64,
            0.,
            max as f64,
            1.,
            bbui_widgets::NumericFieldKind::Unsigned,
        )?;
        Ok(WidgetNode::slider(label, model)
            .with_component(ScrollThumb::new(visible, total))
            .with_enabled(max > 0)
            .with_accessible_name(label)
            .with_height(Px(self.geometry.rule_thickness() * 1.5))
            .with_width(Fill(1.)))
    }
    pub fn pagination(&self, pages: Pages) -> WidgetNode {
        let key = |caption: &str, step: PageStep| {
            self.pill_button(caption, self.palette.lower)
                .with_component(step)
                .with_enabled(pages.moved(step) != pages)
        };
        self.button_bank([
            key("PREV", PageStep::Previous).with_accessible_name("Previous page"),
            self.label(
                TextRole::Readout,
                format!("{:02} / {:02}", pages.index() + 1, pages.count()),
            )
            .with_width(Px(56.)),
            key("NEXT", PageStep::Next).with_accessible_name("Next page"),
        ])
        .with_gap(14.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_defaults_and_disabled_scrollbar() {
        let t = LcarsTheme::default();
        let dialog = t.confirmation("Test", "Continue?", "OK");
        assert_eq!(dialog.actions[0].id, "cancel");
        assert!(dialog.dismiss_on_escape);
        assert!(t.scrollbar("log", 3, 0, 0).is_err());
        assert!(!t.scrollbar("log", 2, 4, 0).unwrap().enabled);
        assert!(t.scrollbar("log", 4, 2, 0).unwrap().enabled);
    }
}
