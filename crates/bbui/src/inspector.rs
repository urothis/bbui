//! Optional in-window inspection. The overlay creates no hit targets.
use bbui_core::{UiFocus, UiKey, UiParent, UiSystems};
use bbui_layout::{
    Rect as BoxRect, UiBaseline, UiLayoutNode, UiLayoutResult, UiLayoutStats, UiViewports,
};
use bbui_render::{DisplayList, DrawItem, Primitive, WidgetRenderFragment};
use bbui_style::{Rgba, UiComputedStyle, UiRole};
use bevy::prelude::*;

#[derive(Default, Resource)]
pub struct UiInspector {
    pub enabled: bool,
    pub pinned: bool,
    pub target: Option<Entity>,
    owner: Option<Entity>,
    page: usize,
}
pub struct UiInspectorPlugin;
impl Plugin for UiInspectorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiInspector>().add_systems(
            Update,
            inspect.after(UiSystems::Widgets).before(UiSystems::Render),
        );
    }
}
fn inspect(world: &mut World) {
    world.resource_scope(|world, mut state: Mut<UiInspector>| {
        let pressed = |key| {
            world
                .get_resource::<ButtonInput<KeyCode>>()
                .is_some_and(|k| k.just_pressed(key))
        };
        if pressed(KeyCode::F8) {
            state.enabled = !state.enabled;
        }
        if state.enabled {
            let focus = world.resource::<UiFocus>();
            if !state.pinned
                || state
                    .target
                    .is_none_or(|e| world.get::<UiLayoutResult>(e).is_none())
            {
                state.pinned = false;
                state.target = focus.hovered.or(focus.focused);
            }
            if pressed(KeyCode::F7) {
                state.page = state.page.wrapping_add(1);
            }
            if pressed(KeyCode::F9) {
                state.pinned = !state.pinned;
            }
            if pressed(KeyCode::F10)
                && let Some(parent) = state.target.and_then(|e| world.get::<UiParent>(e))
            {
                state.target = Some(parent.0);
                state.pinned = true;
            }
        }
        if let Some(mut dirty) = world.get_resource_mut::<bbui_core::UiDirty>() {
            dirty.watch(state.target.filter(|_| state.enabled));
        }
        let fragment = state
            .target
            .filter(|_| state.enabled)
            .and_then(|e| overlay(world, e, state.pinned, state.page));
        if let Some(mut fragment) = fragment {
            fragment.entity = *state.owner.get_or_insert_with(|| world.spawn_empty().id());
            world
                .resource_mut::<DisplayList>()
                .upsert_widget_fragment(fragment);
        } else if let Some(e) = state.owner {
            world
                .resource_mut::<DisplayList>()
                .remove_widget_fragment(e);
        }
    });
}
fn overlay(world: &World, e: Entity, pinned: bool, page: usize) -> Option<WidgetRenderFragment> {
    let layout = world.get::<UiLayoutResult>(e)?;
    let mut root = e;
    for _ in 0..world.entities().len() {
        if world.get::<bbui_layout::UiLayoutRoot>(root).is_some() {
            break;
        }
        let Some(parent) = world.get::<UiParent>(root) else {
            break;
        };
        root = parent.0;
    }
    let view = world
        .get::<bbui_layout::UiLayoutRoot>(root)
        .map(|r| r.viewport)
        .or_else(|| {
            world
                .get_resource::<UiViewports>()?
                .0
                .get(&layout.window)
                .map(|v| v.rect)
        })
        .or_else(|| world.get::<UiLayoutResult>(root).map(|r| r.rect))?;
    let rect = layout.rect;
    let list = world.resource::<DisplayList>();
    let role = |id| {
        world
            .get::<UiRole>(id)
            .map(|r| r.0.as_str())
            .unwrap_or("node")
    };
    let mut path = vec![];
    let mut at = Some(e);
    while let Some(id) = at {
        path.push(
            world
                .get::<UiKey>(id)
                .map_or_else(|| role(id), |k| k.0.as_str()),
        );
        if path.len() == 4 {
            break;
        }
        at = world.get::<UiParent>(id).map(|p| p.0);
    }
    path.reverse();
    let mint = Rgba(0.4, 0.96, 0.78, 1.);
    let white = Rgba(0.91, 0.94, 1., 1.);
    let amber = Rgba(1., 0.72, 0.39, 1.);
    let mut lines = vec![
        (
            format!(
                "BBUI   /   {}    {e:?}    {}",
                role(e),
                if pinned { "PINNED" } else { "LIVE" }
            ),
            mint,
        ),
        (path.join("  /  "), white),
        (
            format!(
                "{:.1} × {:.1}    at {:.1}, {:.1}    z {}",
                rect.width, rect.height, rect.x, rect.y, layout.z
            ),
            white,
        ),
        (
            format!(
                "Content {:.0} × {:.0}    scale {:.2}",
                layout.content_size[0], layout.content_size[1], layout.dpi_scale
            ),
            white,
        ),
    ];
    let mut items = vec![];
    let z = 1_000_000;
    let mut draw = |primitive| {
        items.push(DrawItem {
            primitive,
            z,
            clip: view.into(),
        })
    };
    let border = |bounds: BoxRect, color| Primitive::RoundedBorder {
        rect: bounds.into(),
        radius: 0.,
        width: 2.,
        color,
    };
    draw(border(rect, mint));
    if let Some(node) = world.get::<UiLayoutNode>(e) {
        let p = node.padding;
        let m = node.margin;
        lines.push((
            format!(
                "{:?}   gap {}   {:?}",
                node.mode, node.gap, node.align_items
            ),
            white,
        ));
        lines.push((
            format!("Padding {}  {}  {}  {}", p.top, p.right, p.bottom, p.left),
            amber,
        ));
        lines.push((
            format!("Margin   {}  {}  {}  {}", m.top, m.right, m.bottom, m.left),
            white,
        ));
        if p.left + p.right + p.top + p.bottom > 0. {
            draw(border(
                BoxRect::new(
                    rect.x + p.left,
                    rect.y + p.top,
                    (rect.width - p.left - p.right).max(0.),
                    (rect.height - p.top - p.bottom).max(0.),
                ),
                amber,
            ));
        }
    }
    if let Some(b) = world.get::<UiBaseline>(e) {
        draw(Primitive::RoundedRect {
            rect: BoxRect::new(rect.x, rect.y + b.0, rect.width, 1.).into(),
            radius: 0.,
            color: amber,
        });
    }
    if let Some(clip) = layout.clip {
        lines.push((
            format!(
                "Clip {:.0} × {:.0} at {:.0}, {:.0}",
                clip.width, clip.height, clip.x, clip.y
            ),
            white,
        ));
    }
    if let Some(style) = world.get::<UiComputedStyle>(e) {
        let sources = bbui_style::style_origins(world, e);
        let mut properties: Vec<_> = style
            .properties
            .iter()
            .map(|(k, v)| {
                let value = match v {
                    bbui_style::UiStyleValue::Color(Rgba(r, g, b, a)) => format!(
                        "{k:?}    #{:02X}{:02X}{:02X}{:02X}",
                        (r * 255.).round() as u8,
                        (g * 255.).round() as u8,
                        (b * 255.).round() as u8,
                        (a * 255.).round() as u8
                    ),
                    _ => format!("{k:?}   {v:?}"),
                };
                let origin = sources
                    .get(k)
                    .copied()
                    .unwrap_or(bbui_style::StyleOrigin::Layout);
                format!("{origin:?}   ·   {value}")
            })
            .collect();
        properties.sort();
        let pages = properties.len().div_ceil(5).max(1);
        let page = page % pages;
        lines.push((
            format!("Computed properties   {}/{}    F7 next", page + 1, pages),
            mint,
        ));
        lines.extend(
            properties
                .into_iter()
                .skip(page * 5)
                .take(5)
                .map(|v| (v, white)),
        );
    }
    lines.push(("Recent invalidations    /    newest first".into(), amber));
    let history = world
        .get_resource::<bbui_core::UiDirty>()
        .into_iter()
        .flat_map(|d| d.recent(e))
        .take(3);
    let before = lines.len();
    for change in history {
        let file = change.caller.file().rsplit('/').next().unwrap_or("unknown");
        let scope = if change.global { "all" } else { "node" };
        lines.push((
            format!(
                "{:?}   {scope}   {file}:{}",
                change.domain,
                change.caller.line()
            ),
            white,
        ));
    }
    if before == lines.len() {
        lines.push(("No changes since inspection began".into(), white));
    }
    if let Some(stats) = world.get_resource::<UiLayoutStats>() {
        lines.push((
            format!(
                "Layout    {} roots    {} nodes    {} shifted",
                stats.roots_processed, stats.nodes_processed, stats.scroll_translated_nodes
            ),
            mint,
        ));
    }
    lines.push((
        format!(
            "Paint    {} items    {} changed fragments",
            list.item_count(),
            list.pending_widget_fragment_changes().count()
        ),
        mint,
    ));
    lines.push(("F8 close    F9 pin / release    F10 parent".into(), white));
    let width = 456_f32.min((view.width - 24.).max(0.));
    let x = view.x
        + if rect.x + rect.width / 2. > view.x + view.width / 2. {
            12.
        } else {
            view.width - width - 12.
        };
    let y = view.y + 12.;
    draw(Primitive::RoundedRect {
        rect: BoxRect::new(x, y, width, lines.len() as f32 * 23. + 24.).into(),
        radius: 12.,
        color: Rgba(0.035, 0.062, 0.12, 1.),
    });
    for (i, (line, color)) in lines.into_iter().enumerate() {
        draw(Primitive::Text {
            origin: [x + 14., y + 12. + 23. * i as f32],
            text: line.chars().take(((width - 28.) / 9.) as usize).collect(),
            color,
        });
    }
    Some(WidgetRenderFragment {
        entity: Entity::PLACEHOLDER,
        order: u64::MAX,
        target_camera: world.get::<Camera>(layout.window).map(|_| layout.window),
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlay_follows_pin_and_cleans_up_without_hit_boxes() {
        let mut world = World::new();
        world.init_resource::<UiInspector>();
        world.init_resource::<UiFocus>();
        world.init_resource::<DisplayList>();
        let window = world.spawn_empty().id();
        let layout = UiLayoutResult {
            window,
            rect: BoxRect::new(0., 0., 800., 600.),
            z: 1,
            clip: None,
            dpi_scale: 1.,
            content_size: [800., 600.],
        };
        let parent = world
            .spawn((
                layout,
                bbui_layout::UiLayoutRoot::new(window, layout.rect, 1.),
            ))
            .id();
        let target = world.spawn((layout, UiParent(parent))).id();
        world.resource_mut::<UiFocus>().hovered = Some(target);
        world.resource_mut::<UiInspector>().enabled = true;
        inspect(&mut world);
        let owner = world.resource::<UiInspector>().owner.unwrap();
        assert!(world.get::<bbui_core::UiHitBox>(owner).is_none());
        assert!(
            world
                .resource::<DisplayList>()
                .widget_fragments()
                .contains_key(&owner)
        );
        world.resource_mut::<UiInspector>().pinned = true;
        world.resource_mut::<UiFocus>().hovered = Some(parent);
        inspect(&mut world);
        assert_eq!(world.resource::<UiInspector>().target, Some(target));
        world.resource_mut::<UiInspector>().enabled = false;
        inspect(&mut world);
        assert!(
            world
                .resource::<DisplayList>()
                .widget_fragments()
                .is_empty()
        );
    }
}
