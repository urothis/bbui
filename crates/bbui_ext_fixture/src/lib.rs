//! An independent BBUI widget package used to prove the public extension API.

use bbui_core::{
    UiAccessibleName, UiChildren, UiFocusable, UiParent, UiPointerButton, UiRoutedEvent,
    UiRoutedEvents, UiSystems,
};
use bbui_layout::{UiLayoutNode, UiLayoutResult, UiLength};
use bbui_render::{CustomMaterial, DisplayList, DrawItem, Primitive, register_ui_paint_material};
use bbui_style::{Rgba, UiComputedStyle, UiThemeScope};
use bbui_widgets::{WidgetDefinition, WidgetPaintCache, WidgetPaintContext, WidgetRegistrationExt};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::{RenderApp, render_resource::AsBindGroup};
use bevy::shader::ShaderRef;
use bevy::ui_render::prelude::UiMaterial;
use std::collections::HashSet;

#[derive(Asset, AsBindGroup, Clone, Debug, TypePath)]
pub struct LampMaterial {
    #[uniform(0)]
    pub color: Vec4,
}

impl UiMaterial for LampMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://bbui_ext_fixture/lamp.wesl".into()
    }
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct ExternalLamp {
    pub material: Handle<LampMaterial>,
    pub label: String,
    pub lit: bool,
}

/// The host consumes requests and decides how to update its lamp model.
#[derive(Resource, Default)]
pub struct LampActivationRequests(pub Vec<Entity>);

/// Package-owned tokens; BBUI's semantic theme has no fixture-specific fields.
#[derive(Clone, Debug, PartialEq)]
pub struct LampTheme {
    pub lit: Rgba,
    pub unlit: Rgba,
}

impl WidgetDefinition for ExternalLamp {
    fn owns_paint() -> bool {
        true
    }

    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(80.0), UiLength::Px(30.0))
    }

    fn validate(&self) -> Result<(), String> {
        (!self.label.is_empty())
            .then_some(())
            .ok_or_else(|| "lamp label must not be empty".into())
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        world.entity_mut(entity).insert((
            self.clone(),
            UiFocusable,
            UiAccessibleName(self.label.clone()),
        ));
    }
}

pub struct ExternalLampPlugin;

impl Plugin for ExternalLampPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(RenderApp).is_some() {
            bevy::asset::embedded_asset!(app, "lamp.wesl");
        }
        register_ui_paint_material::<LampMaterial>(app);
        app.register_widget::<ExternalLamp>()
            .init_resource::<LampActivationRequests>()
            .add_systems(
                Update,
                (
                    collect_lamp_activation_requests
                        .after(bbui_widgets::actions::process_routed_widget_events)
                        .before(bbui_widgets::actions::collect_widget_paint),
                    paint_lamps.after(bbui_widgets::actions::collect_widget_paint),
                )
                    .in_set(UiSystems::Widgets),
            );
    }
}

fn collect_lamp_activation_requests(
    routed: Res<UiRoutedEvents>,
    lamps: Query<&ExternalLamp>,
    mut requests: ResMut<LampActivationRequests>,
) {
    for event in &routed.events {
        if let UiRoutedEvent::Click {
            target,
            button: UiPointerButton::Primary,
            ..
        } = event
            && lamps.contains(*target)
        {
            requests.0.push(*target);
        }
    }
}

type LampChanged = (
    With<ExternalLamp>,
    With<UiLayoutResult>,
    Or<(
        Changed<ExternalLamp>,
        Changed<UiLayoutResult>,
        Changed<UiComputedStyle>,
    )>,
);

#[derive(SystemParam)]
struct LampPaintParams<'w, 's> {
    changed: Query<'w, 's, Entity, LampChanged>,
    changed_scopes: Query<'w, 's, Entity, Changed<UiThemeScope>>,
    removed_scopes: RemovedComponents<'w, 's, UiThemeScope>,
    lamps: Query<'w, 's, (&'static ExternalLamp, &'static UiLayoutResult)>,
    children: Query<'w, 's, &'static UiChildren>,
    parents: Query<'w, 's, &'static UiParent>,
    scopes: Query<'w, 's, &'static UiThemeScope>,
    orders: Res<'w, WidgetPaintCache>,
    cameras: Query<'w, 's, (), With<Camera>>,
    display_list: ResMut<'w, DisplayList>,
}

fn paint_lamps(mut params: LampPaintParams) {
    let mut dirty: HashSet<Entity> = params.changed.iter().collect();
    for scope in params
        .changed_scopes
        .iter()
        .chain(params.removed_scopes.read())
    {
        let mut pending = vec![scope];
        while let Some(entity) = pending.pop() {
            if params.lamps.contains(entity) {
                dirty.insert(entity);
            }
            if let Ok(children) = params.children.get(entity) {
                pending.extend(children.0.iter().copied());
            }
        }
    }
    for entity in dirty {
        let Ok((lamp, layout)) = params.lamps.get(entity) else {
            continue;
        };
        let Some(order) = params.orders.order(entity) else {
            continue;
        };
        let camera = params
            .cameras
            .contains(layout.window)
            .then_some(layout.window);
        let Some(context) = WidgetPaintContext::from_layout(layout, order, camera) else {
            params.display_list.remove_widget_fragment(entity);
            continue;
        };
        let material = DrawItem {
            clip: context.clip,
            z: context.z,
            primitive: Primitive::CustomMaterial {
                rect: context.rect.into(),
                material: CustomMaterial::new(lamp.material.clone()),
            },
        };
        let mut current = Some(entity);
        let mut palette = None;
        while let Some(node) = current {
            if let Ok(scope) = params.scopes.get(node)
                && let Some(tokens) = scope.tokens::<LampTheme>()
            {
                palette = Some(tokens.clone());
                break;
            }
            current = params.parents.get(node).ok().map(|parent| parent.0);
        }
        let border = DrawItem {
            clip: context.clip,
            z: context.z,
            primitive: Primitive::RoundedBorder {
                rect: context.rect.into(),
                radius: 3.0,
                width: 2.0,
                color: palette.map_or_else(
                    || {
                        if lamp.lit {
                            Rgba::new(0.2, 0.9, 0.4, 1.0)
                        } else {
                            Rgba::new(0.2, 0.2, 0.2, 1.0)
                        }
                    },
                    |tokens| if lamp.lit { tokens.lit } else { tokens.unlit },
                ),
            },
        };
        params
            .display_list
            .upsert_widget_fragment(context.fragment(entity, vec![material, border]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui::bbui;
    use bbui_core::{CorePlugin, UiNode, set_parent};
    use bbui_layout::{LayoutPlugin, Rect, UiLayoutRoot};
    use bbui_style::{Theme, ThemeKind, UiThemeScope, theme_tokens_for_entity};
    use bbui_widgets::{WidgetNode, WidgetPaintOwner, WidgetTree};

    #[test]
    fn external_widget_uses_macro_and_direct_ecs_with_one_paint_contract() {
        let mut app = App::new();
        app.add_plugins((
            CorePlugin,
            LayoutPlugin,
            bbui_widgets::WidgetPlugin,
            ExternalLampPlugin,
        ));
        let window = app.world_mut().spawn_empty().id();
        let root = app
            .world_mut()
            .spawn((
                UiNode,
                UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 200.0, 100.0), 1.0),
                UiLayoutNode::column(0.0),
            ))
            .id();
        let lamp = ExternalLamp {
            material: Handle::<LampMaterial>::default(),
            label: "Online".into(),
            lit: false,
        };
        let palette = LampTheme {
            lit: Rgba::new(0.2, 0.9, 0.4, 1.0),
            unlit: Rgba::new(0.2, 0.2, 0.2, 1.0),
        };
        let declarative = bbui! { widget(lamp.clone()) }.with_theme_scope(
            UiThemeScope::new(Theme::new(ThemeKind::Light)).with_tokens(palette.clone()),
        );
        let mounted = declarative
            .spawn(app.world_mut(), Some(root))
            .expect("external mount");
        let direct = app
            .world_mut()
            .spawn((
                UiNode,
                lamp.clone(),
                UiFocusable,
                UiAccessibleName(lamp.label.clone()),
                UiLayoutNode::leaf(UiLength::Px(80.0), UiLength::Px(30.0)),
            ))
            .id();
        set_parent(app.world_mut(), direct, root).expect("direct widget parent");
        app.update();
        assert!(app.world().get::<ExternalLamp>(mounted).is_some());
        assert_eq!(
            theme_tokens_for_entity::<LampTheme>(app.world(), mounted),
            Some(&palette)
        );
        assert!(app.world().get::<ExternalLamp>(direct).is_some());
        for entity in [mounted, direct] {
            assert_eq!(
                app.world()
                    .get::<WidgetPaintOwner>(entity)
                    .map(|owner| owner.0),
                Some(std::any::TypeId::of::<ExternalLamp>())
            );
        }
        assert!(
            app.world()
                .resource::<DisplayList>()
                .widget_fragments()
                .contains_key(&mounted)
        );
        assert!(
            app.world()
                .resource::<DisplayList>()
                .widget_fragments()
                .contains_key(&direct)
        );
        let border_color = |app: &App| {
            let fragment = &app.world().resource::<DisplayList>().widget_fragments()[&mounted];
            match &fragment.items[1].primitive {
                Primitive::RoundedBorder { color, .. } => *color,
                other => panic!("expected lamp border, got {other:?}"),
            }
        };
        assert_eq!(border_color(&app), palette.unlit);
        let next_palette = LampTheme {
            lit: Rgba::new(0.8, 0.7, 0.2, 1.0),
            unlit: Rgba::new(0.1, 0.1, 0.3, 1.0),
        };
        app.world_mut()
            .get_mut::<UiThemeScope>(mounted)
            .unwrap()
            .set_tokens(next_palette.clone());
        app.update();
        assert_eq!(border_color(&app), next_palette.unlit);
        app.world_mut()
            .get_mut::<ExternalLamp>(mounted)
            .unwrap()
            .lit = true;
        app.update();
        assert_eq!(border_color(&app), next_palette.lit);
        app.world_mut().entity_mut(mounted).remove::<UiThemeScope>();
        app.update();
        assert_eq!(border_color(&app), Rgba::new(0.2, 0.9, 0.4, 1.0));
        app.world_mut()
            .resource_mut::<UiRoutedEvents>()
            .events
            .push(UiRoutedEvent::Click {
                window,
                target: mounted,
                button: UiPointerButton::Primary,
                click_count: 1,
                position: [20.0, 20.0],
            });
        app.world_mut()
            .run_system_cached(collect_lamp_activation_requests)
            .expect("route external lamp input");
        assert_eq!(
            app.world().resource::<LampActivationRequests>().0,
            vec![mounted]
        );
        app.world_mut().entity_mut(direct).remove::<ExternalLamp>();
        assert!(app.world().get::<WidgetPaintOwner>(direct).is_none());
        assert!(
            !app.world()
                .resource::<DisplayList>()
                .widget_fragments()
                .contains_key(&direct)
        );
        let _ = WidgetNode::widget(lamp);
        let _ = WidgetTree::new(WidgetNode::label("fixture"));
    }
}
