//! Declarative widget trees that instantiate real Bevy entities and components.

use bbui_core::{
    UiAccessibleName, UiChildren, UiDirty, UiDirtyDomain, UiEnabled, UiFocusable, UiHierarchyError,
    UiHitTestExclude, UiKey, UiLiveRegion, UiNode, UiTab, UiTabIndex, UiTabList, UiVisible,
    cleanup_removed_node, set_parent,
};
use bbui_layout::{
    Rect, UiAlign, UiContentReveal, UiEdges, UiFlexDirection, UiLayoutMode, UiLayoutNode, UiLength,
    UiScroll, UiWheelHandled,
};
use bbui_render::{Primitive, UiPaint};
use bbui_style::{
    Rgba, UiAutoAnimations, UiBaseLayoutNode, UiInlineStyle, UiRole, UiStyleProperty, UiStyleValue,
    UiThemeScope,
};
use bbui_text::__private::TextBuffer;
use bbui_text::{
    UiExternalClipboard, UiFontAsset, UiFontFace, UiMultiline, UiSubmitOnEnter, UiTextLayout,
};
use bevy_ecs::prelude::{Changed, Component, Entity, Or, Query, ResMut, With, World};
use bevy_text::LetterSpacing;
use std::path::PathBuf;

use crate::{
    Badge, Button, Canvas, Checkbox, ChoiceTabs, ColorRamp, Combobox, CurveEditor, DataTable,
    Dropdown, FileBrowser, HsvColorEditor, IconButton, IconButtonAsset, IconButtonAssetState,
    InputGroup, KeyboardHint, Label, ListModel, MenuControl, MenuDisplay, MenuItemControl,
    MenuTree, MeterValue, NodeGraph, NumericField, NumericFieldKind, Panel, PopoverPanel,
    PopoverPanelOptions, PreviewGrid, Progress, RadioGroup, Slider, SwitchVisuals, Tag, TextArea,
    TextField, Tooltip as TooltipControl, TooltipOptions, TreeModel, UiVisualEffects,
    editors::{ColorChannel, HsvColorEditorState, LinkEndpoint, NodeId, SocketDirection},
    menus::{MenuEntry, PopupState},
};

mod registered;
pub use registered::{RegisteredWidget, WidgetDefinition, WidgetPaintOwner, WidgetRegistrationExt};
mod attachment;
pub use attachment::WidgetAttachment;

mod fluent;
mod model;
pub use model::*;
mod tree;
pub use tree::*;

mod mount;
pub(crate) use mount::sync_intrinsic_label_text;
use mount::*;

mod reconcile;
use reconcile::*;
pub(crate) use reconcile::{refresh_blocks, refresh_children, refresh_link_targets};

pub(crate) fn remove_widget_subtree(world: &mut World, entity: Entity) {
    remove_subtree(world, entity);
}

pub(crate) fn default_widget_layout(node: &WidgetNode) -> UiLayoutNode {
    layout_for(&node.spec)
}

mod view;
pub use view::*;

#[cfg(test)]
#[path = "declarative/tests.rs"]
mod tests;
