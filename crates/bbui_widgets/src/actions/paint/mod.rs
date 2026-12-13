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

#[path = "eva/chart.rs"]
mod eva_chart;
use eva_chart::*;

#[path = "eva/sync.rs"]
mod eva_sync;
use eva_sync::*;
#[path = "eva/connectors.rs"]
mod eva_connectors;
#[path = "eva/hex_field.rs"]
mod eva_hex_field;
#[path = "eva/level_bars.rs"]
mod eva_level_bars;
#[path = "eva/logic_flow.rs"]
pub(in crate::actions) mod eva_logic_flow;
#[path = "eva/seven_segment.rs"]
mod eva_seven_segment;
#[path = "eva/solenoid.rs"]
mod eva_solenoid;
#[path = "eva/system_map.rs"]
pub(in crate::actions) mod eva_system_map;
#[path = "eva/waveform.rs"]
mod eva_waveform;
use eva_connectors::*;
use eva_hex_field::*;
use eva_level_bars::*;
use eva_logic_flow::*;
use eva_seven_segment::*;
use eva_solenoid::*;
use eva_system_map::*;
use eva_waveform::*;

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
