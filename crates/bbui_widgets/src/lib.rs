//! Reusable, stateful controls and editor data models for Bevy applications.

use bbui_text::expression::{self, Error};
use bevy_app::Update;
use bevy_app::{App, Plugin};
use bevy_ecs::schedule::IntoScheduleConfigs;
use std::collections::HashMap;

pub mod actions;
pub mod alert;
pub mod assistant;
pub mod assistant_media;
pub mod attachment;
pub mod canvas;
pub mod choice_tabs;
pub mod code_block;
mod view_mount;
pub use view_mount::{ViewMount, ViewRoot};
pub mod split;
pub use split::SplitPane;
pub mod collections;
pub mod combobox;
pub mod commands;
pub mod controls;
pub mod declarative;
pub mod document;
pub use crate::document::{Document, Embed, Heading, Hyperlink, Markdown, RichText, TextSpan};
pub mod editor_chrome;
pub mod editors;
pub mod element;
pub mod empty_state;
pub mod file_browser;
#[cfg(feature = "file-previews")]
pub mod file_previews;
pub mod gestures;
pub mod group_state;
pub mod history;
pub mod icon_assets;
pub mod indicators;
pub mod menus;
pub mod navigation;
pub mod numeric;
pub mod option_values;
pub mod overlay_motion;
pub mod panels;
pub mod popover_panel;
pub mod progress;
pub mod readouts;
pub mod shell;
pub use element::{Element, ElementRegistrationExt, ElementWidget};
pub mod virtual_list;
pub use crate::shell::{
    AppShell, Card, DocumentOutline, Drawer, NavItem, NavigationSidebar, ScrollAnchor, SearchHit,
    SearchResults,
};
pub use virtual_list::{ListItems, VirtualList};
pub mod skeleton;
pub mod sliders;
pub mod telemetry;
pub mod visual_effects;
pub mod workspace;

pub use actions::{
    ClipboardRequest, ClipboardRequestQueue, CursorCaptureRequest, CursorCaptureRequestQueue,
    KeypadKey, WidgetAction, WidgetActionKind, WidgetActionQueue, WidgetEvent, WidgetEventQueue,
    WidgetEventReader, WidgetInteractionState, WidgetPaintCache, WidgetPaintContext, WidgetValue,
    widget_paint_context,
};
pub use alert::{Alert, AlertAppearance, AlertSeverity};
pub use attachment::{Attachment, AttachmentAxis, AttachmentStatus};
pub use canvas::CanvasObjectControl;
pub use canvas::{Canvas, CanvasObject, CanvasShape};
pub use choice_tabs::{
    ChoiceTabSemantics, ChoiceTabs, ChoiceTabsCorners, ChoiceTabsTreatment, ChoiceTabsVariant,
};
pub use code_block::{CodeBlock, CodeBlockPalette};
pub use collections::{
    DataTable, DataTableTreatment, ListItem, ListModel, ListSelection, PreviewGrid,
    PreviewGridItem, TableColumn, TableRow, TreeModel, TreeNode,
};
pub use combobox::Combobox;
pub use commands::{
    Command, CommandError, CommandPalette, CommandPaletteAppearance, CommandPaletteFooterHint,
    CommandPaletteSession, CommandPaletteSlots, CommandRegistry, CommandShortcut,
    PaletteActionText,
};
pub use controls::{
    Button, ButtonCaptionAlign, CenteredTextFit, Checkbox, CheckboxTreatment, CheckboxValue,
    ControlFrameTreatment, Dropdown, DropdownPopupMetrics, DropdownTreatment, IconButton,
    IconButtonAsset, IconButtonAssetState, IconButtonAssetStatus, InputGroup, Label,
    LabelPaintColor, PressVisualScale, RadioGroup, RadioRowMetrics, TextArea, TextField, Tooltip,
    TooltipOptions, TrailingButtonCaption, WidgetStatus,
};
pub use declarative::{
    CollectionEditorState, CollectionItemControl, CollectionItemKind, ColorRampEditorState,
    DataTableCellControl, DataTableHeaderControl, DropdownOptionControl, DropdownPopupState,
    FileBrowserItem, NodeGraphEditorState, NodeGraphLinkControl, NodeGraphNodeControl,
    NodeGraphSocketControl, RadioOptionControl, RegisteredWidget, ToggleButtonPressed,
    WidgetAttachment, WidgetContainer, WidgetDefinition, WidgetElement, WidgetNode,
    WidgetPaintOwner, WidgetRegistrationExt, WidgetSpec, WidgetTree, WidgetTreeError,
};
pub use editor_chrome::EditorChrome;
pub use editors::{
    ColorChannel, ColorRamp, ColorStop, CurveEditor, CurvePoint, HsvColorEditor,
    HsvColorEditorState, HsvColorField, Interpolation, LinkEndpoint, NodeCategory, NodeGraph,
    NodeGraphError, NodeGraphTypeRegistry, NodeId, NodeLink, NodeModel, NodeSocket,
    NodeTypeDefinition, SocketDirection, SocketEditorDefinition, SocketId, SocketPlacement,
    SocketType, SocketTypeDefinition, hsv_to_rgb, parse_hex_color, rgb_to_hsv,
};
pub use empty_state::{EmptyAlignment, EmptyState, EmptySurface};
pub use file_browser::{
    Breadcrumb, FileBrowser, FileBrowserError, FileEntry, FileSort, FileView, PreviewKind,
};
pub use group_state::{CheckboxGroupError, CheckboxGroupState, ToggleGroupError, ToggleGroupState};
pub use indicators::{
    Badge, BadgeContent, IndicatorGradient, IndicatorTone, KeyboardHint, Tag, TagAppearance,
    indicator_fill_phase_binding,
};
pub use menus::{
    MenuControl, MenuDisplay, MenuEntry, MenuGesture, MenuItemControl, MenuSession, MenuTree,
    PieMenu, PopupState,
};
pub use numeric::{
    NumericExpressionVariables, NumericField, NumericFieldKind, NumericValue, format_float,
};
pub use option_values::{OptionError, OptionValues};
pub use panels::{
    Panel, PanelExpansionStore, PanelGroup, PanelHeaderAction, PanelHeaderLayout, PanelOrderStore,
    PanelState,
};
pub use popover_panel::{PopoverPanel, PopoverPanelMotion, PopoverPanelOptions};
pub use progress::{
    MeterValue, MeterValueText, Progress, ProgressCorners, ProgressFill, ProgressStyle,
    progress_border_phase_binding, progress_border_strength_binding, progress_glow_phase_binding,
    progress_glow_strength_binding, progress_palette_phase_binding, progress_value_binding,
};
pub use readouts::{DataField, NumericGrid, StatusIndicator};
pub use skeleton::{Skeleton, SkeletonShape};
pub use sliders::{RangeSlider, RangeThumb, Slider};
pub use visual_effects::{
    SwitchGlow, SwitchGradient, SwitchMotion, SwitchOutline, SwitchRoleRegistry, SwitchStateColors,
    SwitchVisuals, UiBorderEffect, UiEdgeGlow, UiEffectColor, UiFillEffect, UiTextEffects,
    UiVisualEffects, border_phase_binding, border_strength_binding, edge_glow_phase_binding,
    edge_glow_strength_binding, switch_gradient_phase_binding,
};
pub use workspace::{
    DockNode, PaneId, SplitAxis, TabGroup, TabGroupOptions, WorkspaceError, WorkspaceEvent,
    WorkspaceLayout, WorkspaceOperation, WorkspaceRestoreSource,
};

pub mod prelude {
    pub use crate::{
        Button, ButtonCaptionAlign, Canvas, CenteredTextFit, Checkbox, CheckboxTreatment,
        ChoiceTabSemantics, ChoiceTabs, ChoiceTabsCorners, ChoiceTabsTreatment, ChoiceTabsVariant,
        ColorRamp, Combobox, ControlFrameTreatment, CurveEditor, DataTable, DockNode, Dropdown,
        DropdownOptionControl, DropdownPopupMetrics, DropdownPopupState, DropdownTreatment,
        HsvColorEditor, HsvColorField, IconButton, IconButtonAsset, IconButtonAssetState,
        IconButtonAssetStatus, InputGroup, LinkEndpoint, ListModel, MenuSession, NodeCategory,
        NodeGraph, NodeGraphNodeControl, NodeGraphSocketControl, NodeGraphTypeRegistry, NodeId,
        NodeLink, NodeModel, NodeSocket, NodeTypeDefinition, NumberField,
        NumericExpressionVariables, NumericField, PaneId, Panel, PanelGroup, PanelOrderStore,
        PreviewGrid, Progress, ProgressCorners, ProgressFill, ProgressStyle, RadioGroup,
        RadioOptionControl, RadioRowMetrics, Slider, SocketDirection, SocketEditorDefinition,
        SocketId, SocketPlacement, SocketType, SocketTypeDefinition, SplitAxis, SplitPane,
        SwitchGlow, SwitchGradient, SwitchMotion, SwitchOutline, SwitchRoleRegistry,
        SwitchStateColors, SwitchVisuals, TabGroup, TabGroupOptions, TextArea, TextField,
        TreeModel, UiBorderEffect, UiEdgeGlow, UiEffectColor, UiTextEffects, UiVisualEffects,
        WidgetActionQueue, WidgetEventQueue, WidgetPlugin, WidgetTree, WorkspaceEvent,
        WorkspaceLayout, WorkspaceOperation, WorkspaceRestoreSource, border_phase_binding,
        border_strength_binding, edge_glow_phase_binding, edge_glow_strength_binding,
        progress_border_phase_binding, progress_border_strength_binding,
        progress_glow_phase_binding, progress_glow_strength_binding,
        progress_palette_phase_binding, progress_value_binding, switch_gradient_phase_binding,
    };
}

/// Installs the widget action processor and its event queues.
pub struct WidgetPlugin;

impl Plugin for WidgetPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<bbui_motion::MotionPlugin>() {
            app.add_plugins(bbui_motion::MotionPlugin);
        }
        bbui_text::register_embedded_ui_font(
            app.world_mut(),
            "DejaVu Sans Mono",
            bbui_text::UI_MONO_FONT_DATA,
        );
        bbui_text_internal::install_editor_sync(app);
        actions::install_widget_systems(app);
        app.add_systems(Update, split::sync.before(bbui_core::UiSystems::Style));
        app.add_systems(Update, split::input.in_set(bbui_core::UiSystems::Widgets));
        app.add_systems(
            Update,
            (virtual_list::sync_lists, document::sync_documents)
                .chain()
                .in_set(bbui_core::UiSystems::TextMeasure)
                .before(declarative::sync_intrinsic_label_text),
        );
        app.register_widget::<Tag>()
            .register_widget::<Badge>()
            .register_widget::<KeyboardHint>()
            .register_widget::<Progress>()
            .register_widget::<ChoiceTabs>();
        app.register_widget::<Combobox>();
        app.init_resource::<NodeGraphTypeRegistry>();
        app.init_resource::<SwitchRoleRegistry>();
        #[cfg(feature = "file-previews")]
        file_previews::install(app);
        icon_assets::install(app);
        app.add_systems(
            Update,
            document::sync_links
                .in_set(bbui_core::UiSystems::Widgets)
                .before(actions::process_routed_widget_events),
        );
        panels::install_panel_persistence(app);
        app.add_systems(
            Update,
            declarative::sync_intrinsic_label_text
                .in_set(bbui_core::UiSystems::TextMeasure)
                .before(bbui_text::measure_text_intrinsics),
        );
        app.init_resource::<canvas::CanvasInputState>()
            .init_resource::<canvas::CanvasImageAssets>()
            .init_resource::<canvas::CanvasObjectItems>()
            .add_systems(
                Update,
                canvas::process_canvas_input
                    .in_set(bbui_core::UiSystems::Widgets)
                    .before(actions::process_routed_widget_events),
            )
            .add_systems(
                Update,
                canvas::sync_canvas_object_views
                    .in_set(bbui_core::UiSystems::Widgets)
                    .after(actions::apply_widget_actions)
                    .before(actions::collect_widget_paint),
            )
            .add_systems(
                Update,
                canvas::sync_canvas_images
                    .in_set(bbui_core::UiSystems::Widgets)
                    .after(actions::apply_widget_actions)
                    .before(actions::collect_widget_paint),
            );
        app.init_resource::<bbui_core::UiHistory>()
            .init_resource::<history::WidgetHistoryCursor>()
            .add_systems(
                Update,
                history::process_widget_undo_shortcuts
                    .before(actions::process_routed_widget_events)
                    .in_set(bbui_core::UiSystems::Widgets),
            )
            .add_systems(
                Update,
                history::record_widget_edits
                    .after(actions::collect_widget_paint)
                    .in_set(bbui_core::UiSystems::Widgets),
            );
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberField {
    pub value: f64,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl NumberField {
    pub fn new(value: f64, min: f64, max: f64, step: f64) -> Result<Self, &'static str> {
        if !value.is_finite()
            || !min.is_finite()
            || !max.is_finite()
            || !step.is_finite()
            || min > max
            || step <= 0.0
            || value < min
            || value > max
        {
            return Err("invalid number-field bounds or value");
        }
        Ok(Self {
            value,
            default: value,
            min,
            max,
            step,
        })
    }

    pub fn reset(&mut self) {
        self.value = self.default;
    }

    pub fn evaluate_input(
        &mut self,
        input: &str,
        vars: &HashMap<String, f64>,
    ) -> Result<f64, Error> {
        let mut context = vars.clone();
        context.insert("x".into(), self.value);
        let value = expression::evaluate(input, &context)?;
        self.value = value.clamp(self.min, self.max);
        Ok(self.value)
    }

    pub fn scrub(&mut self, start: f64, delta_pixels: f64, precise: bool, snap: bool) -> f64 {
        let speed = if precise { 0.1 } else { 1.0 };
        let raw = start + delta_pixels * self.step * speed;
        let value = if snap {
            (raw / self.step).round() * self.step
        } else {
            raw
        };
        self.value = value.clamp(self.min, self.max);
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_failure_preserves_value_and_scrub_uses_modifiers() {
        let mut field = NumberField::new(2.0, 0.0, 10.0, 1.0).unwrap();
        assert!(field.evaluate_input("1/0", &HashMap::new()).is_err());
        assert_eq!(field.value, 2.0);
        assert_eq!(field.scrub(2.0, 5.0, true, false), 2.5);
        assert_eq!(field.scrub(2.0, 5.0, false, true), 7.0);
        field.reset();
        assert_eq!(field.value, 2.0);
    }
}

#[derive(bevy_ecs::system::SystemParam)]
struct MotionThemes<'w, 's> {
    scopes: bevy_ecs::prelude::Query<'w, 's, &'static bbui_style::UiThemeScope>,
    parents: bevy_ecs::prelude::Query<'w, 's, &'static bbui_core::UiParent>,
}
impl MotionThemes<'_, '_> {
    fn get(&self, mut e: bevy_ecs::entity::Entity) -> Option<&bbui_style::Theme> {
        if self.scopes.is_empty() {
            return None;
        }
        loop {
            if let Ok(scope) = self.scopes.get(e)
                && let Some(theme) = scope.semantic()
            {
                return Some(theme);
            }
            e = self.parents.get(e).ok()?.0;
        }
    }
}
