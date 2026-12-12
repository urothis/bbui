use super::*;

struct PaintEntityContext<'a> {
    world: &'a mut World,
    entity: Entity,
    layout: UiLayoutResult,
    rect: Rect,
    clip: ClipRect,
    z: i32,
    theme: &'a Theme,
    base_theme: &'a Theme,
    enabled: bool,
    is_box: bool,
    output: &'a mut Vec<DrawItem>,
}

mod entity_editors;
use entity_editors::*;

mod switches;
use switches::*;

mod entity_menus;
use entity_menus::*;

mod show_card;
use show_card::*;

mod source_text;
use source_text::*;

mod source_disclosure;
use source_disclosure::*;

mod entity_text;
use entity_text::*;

mod entity_misc;
use entity_misc::*;

mod entity_indicators;
use entity_indicators::*;

mod progress;
use progress::*;

mod evangelion_chart;
use evangelion_chart::*;

mod evangelion_sync;
use evangelion_sync::*;
mod evangelion_connectors;
mod evangelion_hex_field;
mod evangelion_level_bars;
pub(in crate::actions) mod evangelion_logic_flow;
mod evangelion_seven_segment;
pub(in crate::actions) mod evangelion_system_map;
mod evangelion_waveform;
use evangelion_connectors::*;
use evangelion_hex_field::*;
use evangelion_level_bars::*;
use evangelion_logic_flow::*;
use evangelion_seven_segment::*;
use evangelion_system_map::*;
use evangelion_waveform::*;

mod dirty;
pub use dirty::collect_widget_paint;
pub(super) use dirty::{collect_widget_paint_changes, styled_theme};

mod order;
pub(super) use order::*;

mod full;
pub(super) use full::*;

mod retained;
use retained::*;

mod overlays;
pub(super) use overlays::*;

mod primitives;
pub(super) use primitives::*;

mod effects;
use effects::*;

mod table;
pub(super) use table::*;

mod collection;
pub(super) use collection::*;

mod slider;
pub(super) use slider::*;

mod radio;
pub(super) use radio::*;

mod color_ramp;
pub(super) use color_ramp::*;

mod hsv;
pub(super) use hsv::*;

mod curve;
pub(super) use curve::*;

mod node_graph;
pub(super) use node_graph::*;

mod text;
pub(super) use text::*;
