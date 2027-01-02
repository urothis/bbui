//! BBUI's Bevy plugin and public facade.

use bevy::prelude::*;

mod accessibility;
pub mod inspector;
pub mod views;
pub use bbui_core::{AccessibleProxyAction, register_accessibility_node_provider};
pub use inspector::{UiInspector, UiInspectorPlugin};
pub mod chrome;
mod clipboard_bridge;
mod cursor_bridge;
mod input_bridge;
mod keyboard;
mod touch;
pub use touch::{UiScrollMetrics, UiScrollPhysics};
pub mod modal;
pub mod toasts;
mod window_layout;
pub mod workspace;
mod world_input;
pub use world_input::{UiCrosshairPointer, WorldPointerState, bridge_world_pointer};

pub use bbui_macros::bbui;
pub use bbui_media as media;
pub use bbui_motion as motion;
pub use bbui_render as render;
#[cfg(feature = "terminal")]
pub use bbui_terminal as terminal;
pub use bbui_widgets as widgets;

pub struct BbuiPlugin;

impl BbuiPlugin {
    pub fn configure(self) -> BbuiConfig {
        BbuiConfig::default()
    }
}
pub struct BbuiConfig {
    theme: Option<bbui_style::Theme>,
    physics: Option<UiScrollPhysics>,
    world_input: bool,
}
impl Default for BbuiConfig {
    fn default() -> Self {
        Self {
            theme: None,
            physics: None,
            world_input: true,
        }
    }
}
impl BbuiConfig {
    pub fn with_theme(mut self, theme: bbui_style::Theme) -> Self {
        self.theme = Some(theme);
        self
    }
    pub fn with_scroll_physics(mut self, physics: UiScrollPhysics) -> Self {
        self.physics = Some(physics);
        self
    }
    pub fn with_world_input(mut self, enabled: bool) -> Self {
        self.world_input = enabled;
        self
    }
}
impl Plugin for BbuiPlugin {
    fn build(&self, app: &mut App) {
        BbuiConfig::default().build(app)
    }
}
impl Plugin for BbuiConfig {
    fn build(&self, app: &mut App) {
        if let Some(theme) = &self.theme {
            app.insert_resource(theme.clone());
        }
        if let Some(physics) = self.physics {
            app.insert_resource(physics);
        }

        app.add_plugins(bbui_core::CorePlugin);
        app.add_plugins(bbui_style::StylePlugin);
        app.add_plugins(bbui_layout::LayoutPlugin);
        app.add_plugins(bbui_text::TextPlugin);
        #[cfg(feature = "media")]
        app.add_plugins(bbui_media::BbuiMediaPlugin);
        app.add_plugins(bbui_render::BbuiRenderPlugin);
        app.add_plugins(bbui_widgets::WidgetPlugin);
        app.add_systems(
            Update,
            cursor_bridge::text_cursor.after(bbui_core::UiSystems::Widgets),
        );
        #[cfg(feature = "terminal")]
        app.add_plugins(bbui_terminal::TerminalViewPlugin);
        app.add_plugins(workspace::WorkspacePlugin);
        app.add_plugins(modal::ModalPlugin);
        app.add_plugins(toasts::ToastsPlugin);
        app.init_resource::<accessibility::BbuiFocusMirror>();
        app.init_resource::<accessibility::AccessibilityLinkSelection>();
        app.init_resource::<accessibility::AccessibilitySyncCache>();
        app.init_resource::<accessibility::AccessibilityProviderGate>();
        app.add_message::<bevy::a11y::ActionRequest>();
        app.add_message::<AccessibleProxyAction>();
        app.add_systems(
            Update,
            accessibility::route_accessibility_actions
                .in_set(bbui_core::UiSystems::Widgets)
                .before(bbui_widgets::actions::process_routed_widget_events),
        );
        app.add_systems(
            Update,
            accessibility::sync_accessible_focus
                .in_set(bbui_core::UiSystems::Widgets)
                .after(bbui_widgets::actions::sync_text_controls)
                .before(accessibility::sync_accessibility),
        );
        app.add_systems(
            Update,
            accessibility::collect_registered_provider_changes
                .in_set(bbui_core::UiSystems::Widgets)
                .after(bbui_widgets::actions::collect_widget_paint)
                .before(accessibility::sync_accessibility),
        );
        app.add_systems(
            Update,
            accessibility::collect_accessibility_resource_changes
                .in_set(bbui_core::UiSystems::Widgets)
                .after(bbui_widgets::actions::collect_widget_paint)
                .before(accessibility::sync_accessibility),
        );
        app.add_systems(
            Update,
            accessibility::collect_world_accessibility_changes
                .in_set(bbui_core::UiSystems::Widgets)
                .before(accessibility::sync_accessibility),
        );
        app.add_systems(
            Update,
            accessibility::sync_accessibility
                .in_set(bbui_core::UiSystems::Widgets)
                .after(bbui_widgets::actions::sync_text_controls)
                .after(bbui_widgets::canvas::sync_canvas_object_views),
        );
        app.add_systems(
            Update,
            window_layout::sync_window_layout_roots
                .in_set(bbui_core::UiSystems::Style)
                .before(bbui_text::measure_text_intrinsics),
        );
        app.add_systems(
            Update,
            clipboard_bridge::process_clipboard_requests
                .in_set(bbui_core::UiSystems::Widgets)
                .after(bbui_widgets::actions::process_routed_widget_events),
        );
        app.init_resource::<input_bridge::ImeBridgeState>();
        app.add_systems(
            Update,
            keyboard::reveal
                .in_set(bbui_core::UiSystems::Widgets)
                .after(bbui_widgets::actions::process_routed_widget_events),
        );
        #[cfg(target_arch = "wasm32")]
        app.add_systems(
            Update,
            keyboard::web::drain
                .in_set(bbui_core::UiSystems::Input)
                .before(bbui_core::process_ui_input),
        );
        app.init_resource::<touch::TouchBridgeState>()
            .init_resource::<UiScrollPhysics>()
            .init_resource::<UiScrollMetrics>();
        app.init_resource::<cursor_bridge::CursorCaptureState>();
        app.init_resource::<world_input::WorldPointerState>();
        app.init_resource::<Assets<Mesh>>();
        app.add_systems(
            Update,
            (touch::bridge_touch, input_bridge::bridge_bevy_input)
                .chain()
                .in_set(bbui_core::UiSystems::Input)
                .before(bbui_core::process_ui_input),
        );
        if self.world_input {
            app.add_systems(
                Update,
                world_input::bridge_world_pointer
                    .in_set(bbui_core::UiSystems::Input)
                    .before(input_bridge::bridge_bevy_input)
                    .before(bbui_core::process_ui_input),
            );
        }
        app.add_systems(
            Update,
            cursor_bridge::process_cursor_capture_requests
                .in_set(bbui_core::UiSystems::Widgets)
                .after(bbui_widgets::actions::process_routed_widget_events),
        );
    }
}

pub mod prelude {
    pub use crate::bbui;
    pub use crate::chrome::{
        ChromeAction, DesktopChrome, DesktopChromeAppearance, DesktopChromeSlots, MobileChrome,
        MobileChromeAppearance, MobileChromeSlots, MobileSheetPresentation,
        apply_native_chrome_action, chrome_action, compact_chrome, compact_chrome_at,
        handle_chrome_press,
    };
    pub use crate::modal::{
        ModalAction, ModalDialog, ModalDialogs, ModalDismissal, ModalError, ModalEvent,
    };
    pub use crate::toasts::{
        ToastAppearance, ToastCenter, ToastCorner, ToastLifetime, ToastMotion,
        ToastOverlayAppearance, ToastSeverity, ToastSlots, ToastsPlugin,
    };
    pub use crate::views::{
        ViewAppExt, ViewController, ViewModel, ViewMount, ViewRoot, bound_view, drive_view,
    };
    pub use crate::workspace::{Workspace, WorkspaceAppearance, WorkspacePlugin};
    pub use crate::{BbuiPlugin, UiScrollMetrics, UiScrollPhysics};
    pub use bbui_core::{
        ChordTimeout, DispatchedAction, KeyContext, Stroke, UiActions, UiDirty, UiDirtyBatch,
        UiDirtyDomain, UiEnabled, UiFocus, UiFocusable, UiHistoryDelegate, UiKey, UiKeyCode,
        UiLivePoliteness, UiLiveRegion, UiModifiers, UiNode, UiRawKeyboard, UiSystems, UiVisible,
    };
    pub use bbui_layout::{
        Rect, UiAlign, UiEdges, UiFlexDirection, UiFlexItem, UiInsets, UiIntrinsicSize, UiJustify,
        UiLayoutMode, UiLayoutNode, UiLayoutRoot, UiLength, UiNoScrollAnchor, UiScroll, UiSize,
        UiUnits,
    };
    pub use bbui_motion::{
        Keyframe, KeyframeTrack, MotionBinding, MotionClip, MotionCurve, MotionError, MotionEvent,
        MotionEventKind, MotionEvents, MotionHandle, MotionPlayer, MotionPriority, MotionValue,
        seek_motion,
    };
    pub use bbui_style::{
        Theme, ThemeBoxSpacing, ThemeCollectionSpacing, ThemeColorRampSpacing, ThemeColorToken,
        ThemeControlSpacing, ThemeCurveSpacing, ThemeEditorSpacing, ThemeEffects,
        ThemeFileBrowserSpacing, ThemeHsvSpacing, ThemeKind, ThemeListSpacing, ThemeMenuSpacing,
        ThemeMotion, ThemeMotionToken, ThemeNodeGraphSpacing, ThemePanelSpacing,
        ThemePropertyRowSpacing, ThemeSpacing, ThemeTableSpacing, ThemeTooltipSpacing,
        UiAnimationSpec, UiAutoAnimations, UiBoxShadow, UiClasses, UiComputedStyle, UiInlineStyle,
        UiReducedMotion, UiRole, UiShadow, UiShadowColor, UiStateStyles, UiStyleProperty,
        UiStyleSheet, UiStyleState, UiStyleValue, UiThemeScope, set_ui_style_state,
        style_motion_binding, theme_for_entity, theme_tokens_for_entity,
    };
    pub use bbui_text::{
        AnchorBias, DocumentLink, InvalidTextEdit, TextAnchor, TextDocument, TextEdit, TextRange,
        UI_DEFAULT_FONT_FAMILY, UiFontAsset, UiFontAssetState, UiFontAssetStatus, UiFontFace,
        UiTextLayout, UiTextRun, UiTextRuns, resolve_text_font, ui_default_text_font,
    };
    pub use bbui_widgets::actions::{menu_progress_binding, panel_progress_binding};
    pub use bbui_widgets::document::{
        Document, Embed, Heading, Hyperlink, Markdown, RichText, TextSpan,
    };
    pub use bbui_widgets::icon_assets::IconButtonAssetCache;
    pub use bbui_widgets::shell::{
        AppShell, Card, DocumentOutline, Drawer, NavItem, NavigationSidebar, ScrollAnchor,
        SearchHit, SearchResults, ShellPalette,
    };
    pub use bbui_widgets::telemetry::{ChartSeries, LevelChannel, MeterReading};
    pub use bbui_widgets::{
        Badge, BadgeContent, Button, ButtonCaptionAlign, Canvas, CenteredTextFit, Checkbox,
        ChoiceTabs, ChoiceTabsCorners, ChoiceTabsVariant, CodeBlock, CodeBlockPalette, ColorRamp,
        Combobox, ControlFrameTreatment, CurveEditor, DataField, DataTable, DockNode, Dropdown,
        Element, ElementRegistrationExt, ElementWidget, FileBrowser, HsvColorEditor, HsvColorField,
        IconButton, IconButtonAsset, IconButtonAssetState, IconButtonAssetStatus,
        IndicatorGradient, IndicatorTone, KeyboardHint, Label, ListItem, ListModel, NodeCategory,
        NodeGraph, NumberField, NumericExpressionVariables, NumericField, NumericGrid, OptionError,
        OptionValues, PaneId, Panel, PanelExpansionStore, PanelGroup, PanelOrderStore, PreviewGrid,
        PreviewGridItem, Progress, ProgressCorners, ProgressFill, ProgressStyle, RadioGroup,
        RangeSlider, RangeThumb, Slider, SplitAxis, SplitPane, StatusIndicator, SwitchGlow,
        SwitchGradient, SwitchOutline, SwitchStateColors, SwitchVisuals, TabGroup, TabGroupOptions,
        TableColumn, TableRow, Tag, TagAppearance, TextArea, TextField, Tooltip, TreeModel,
        UiBorderEffect, UiEdgeGlow, UiEffectColor, UiVisualEffects, VirtualList, WidgetContainer,
        WidgetEventReader, WidgetNode, WidgetTree, WorkspaceEvent, WorkspaceLayout,
        WorkspaceOperation, WorkspaceRestoreSource, border_phase_binding, border_strength_binding,
        edge_glow_phase_binding, edge_glow_strength_binding, indicator_fill_phase_binding,
        progress_border_phase_binding, progress_border_strength_binding,
        progress_glow_phase_binding, progress_glow_strength_binding,
        progress_palette_phase_binding, progress_value_binding, switch_gradient_phase_binding,
    };
}
