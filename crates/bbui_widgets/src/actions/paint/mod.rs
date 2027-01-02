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

mod fitted_text;
pub use fitted_text::{FittedText, paint_fitted_text, paint_fitted_text_with_measured_width};

mod entity_text;
use entity_text::*;

mod entity_misc;
use entity_misc::*;

mod entity_indicators;
use entity_indicators::*;

mod progress;
use progress::*;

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

pub(super) mod text;
pub(super) use text::*;

fn apply_runs(
    world: &World,
    entity: Entity,
    base_theme: &Theme,
    primitive: Primitive,
) -> Primitive {
    if let Some(runs) = world.get::<bbui_text::UiTextRuns>(entity)
        && let Primitive::TextWrapped {
            origin,
            text,
            color,
            max_width,
            wrap,
            style: Some(style),
        } = &primitive
        && runs.valid_for(text)
    {
        let mut runs = runs.clone();
        let mut text = text.clone();
        if world.get::<crate::document::CodeLine>(entity).is_some()
            && let Some(fade) = world.get::<crate::code_block::LineFade>(entity)
        {
            fade.paint(&mut text, &mut runs, base_theme);
        }
        for run in &mut runs.0 {
            if let Some(token) = run.token {
                run.color = Some(base_theme.color(token));
            }
        }
        return Primitive::TextShared {
            origin: *origin,
            text,
            color: *color,
            max_width: *max_width,
            wrap: *wrap,
            style: bbui_render::SharedTextRenderStyle::with_runs(style.clone(), runs),
        };
    }

    primitive
}
