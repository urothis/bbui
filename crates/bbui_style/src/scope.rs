use std::{
    any::{Any, TypeId, type_name},
    collections::HashMap,
    fmt,
    sync::Arc,
};

use bbui_core::UiParent;
use bevy_ecs::prelude::*;

use crate::Theme;

trait ErasedTokens: Any + Send + Sync {
    fn as_any(&self) -> &dyn Any;
    fn eq(&self, other: &dyn ErasedTokens) -> bool;
    fn name(&self) -> &'static str;
}

impl<T: PartialEq + fmt::Debug + Send + Sync + 'static> ErasedTokens for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn eq(&self, other: &dyn ErasedTokens) -> bool {
        other.as_any().downcast_ref::<T>() == Some(self)
    }
    fn name(&self) -> &'static str {
        type_name::<T>()
    }
}

/// An inherited theme boundary. Package-specific tokens are typed, so an
/// independently published theme crate need not add fields to `Theme`.
#[derive(Component, Clone, Default)]
#[component(summary_tick)]
pub struct UiThemeScope {
    semantic: Option<Arc<Theme>>,
    extensions: HashMap<TypeId, Arc<dyn ErasedTokens>>,
}

impl PartialEq for UiThemeScope {
    fn eq(&self, other: &Self) -> bool {
        self.semantic == other.semantic
            && self.extensions.len() == other.extensions.len()
            && self.extensions.iter().all(|(id, tokens)| {
                other
                    .extensions
                    .get(id)
                    .is_some_and(|other| tokens.eq(&**other))
            })
    }
}

impl fmt::Debug for UiThemeScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UiThemeScope")
            .field("semantic", &self.semantic)
            .field(
                "extensions",
                &self
                    .extensions
                    .values()
                    .map(|tokens| tokens.name())
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl UiThemeScope {
    pub fn new(theme: Theme) -> Self {
        Self {
            semantic: Some(Arc::new(theme)),
            ..Default::default()
        }
    }

    pub fn semantic(&self) -> Option<&Theme> {
        self.semantic.as_deref()
    }

    pub fn set_semantic(&mut self, theme: Theme) {
        self.semantic = Some(Arc::new(theme));
    }

    pub fn with_tokens<T: PartialEq + fmt::Debug + Send + Sync + 'static>(
        mut self,
        tokens: T,
    ) -> Self {
        self.set_tokens(tokens);
        self
    }

    pub fn set_tokens<T: PartialEq + fmt::Debug + Send + Sync + 'static>(&mut self, tokens: T) {
        self.extensions.insert(TypeId::of::<T>(), Arc::new(tokens));
    }

    pub fn tokens<T: Send + Sync + 'static>(&self) -> Option<&T> {
        self.extensions
            .get(&TypeId::of::<T>())?
            .as_any()
            .downcast_ref::<T>()
    }
}

/// Resolve the nearest semantic theme without allocating on an idle frame.
pub fn theme_for_entity(world: &World, entity: Entity) -> &Theme {
    theme_override_for_entity(world, entity).unwrap_or_else(|| world.resource::<Theme>())
}

/// Return only the inherited override, leaving callers free to reuse one
/// cached copy of the global fallback across a whole paint or text pass.
pub fn theme_override_for_entity(world: &World, entity: Entity) -> Option<&Theme> {
    let mut current = Some(entity);
    while let Some(node) = current {
        if let Some(theme) = world
            .get::<UiThemeScope>(node)
            .and_then(UiThemeScope::semantic)
        {
            return Some(theme);
        }
        current = world.get::<UiParent>(node).map(|parent| parent.0);
    }
    None
}

/// Resolve package tokens independently of the semantic theme boundary.
pub fn theme_tokens_for_entity<T: Send + Sync + 'static>(
    world: &World,
    entity: Entity,
) -> Option<&T> {
    let mut current = Some(entity);
    while let Some(node) = current {
        if let Some(tokens) = world
            .get::<UiThemeScope>(node)
            .and_then(UiThemeScope::tokens::<T>)
        {
            return Some(tokens);
        }
        current = world.get::<UiParent>(node).map(|parent| parent.0);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Rgba, StylePlugin, ThemeKind, UiComputedStyle, UiInlineStyle, UiStyleProperty,
        UiStyleResolutionCache, UiStyleValue,
    };
    use bbui_core::{CorePlugin, UiDirty, UiDirtyDomain, UiNode, set_parent};
    use bevy_app::App;

    #[derive(Debug, PartialEq)]
    struct PackageTokens(u32);

    #[test]
    fn semantic_and_package_tokens_inherit_independently() {
        let mut world = World::new();
        world.insert_resource(Theme::new(ThemeKind::Dark));
        let outer = world
            .spawn((
                UiNode,
                UiThemeScope::new(Theme::new(ThemeKind::Light)).with_tokens(PackageTokens(7)),
            ))
            .id();
        let inner = world
            .spawn((
                UiNode,
                UiThemeScope::default().with_tokens(PackageTokens(9)),
            ))
            .id();
        let leaf = world.spawn(UiNode).id();
        set_parent(&mut world, inner, outer).unwrap();
        set_parent(&mut world, leaf, inner).unwrap();
        assert_eq!(theme_for_entity(&world, leaf).kind, ThemeKind::Light);
        assert_eq!(
            theme_tokens_for_entity::<PackageTokens>(&world, leaf),
            Some(&PackageTokens(9))
        );
        assert_eq!(
            theme_tokens_for_entity::<PackageTokens>(&world, outer),
            Some(&PackageTokens(7))
        );
    }

    #[test]
    fn semantic_scope_starts_new_inheritance_boundary() {
        let mut app = App::new();
        app.add_plugins((CorePlugin, StylePlugin));
        let mut parent_style = UiInlineStyle::default();
        parent_style.set(
            UiStyleProperty::Foreground,
            UiStyleValue::Color(Rgba::new(1.0, 0.0, 0.0, 1.0)),
        );
        let parent = app.world_mut().spawn((UiNode, parent_style)).id();
        let scope = app
            .world_mut()
            .spawn((UiNode, UiThemeScope::new(Theme::new(ThemeKind::Light))))
            .id();
        let child = app.world_mut().spawn(UiNode).id();
        set_parent(app.world_mut(), scope, parent).unwrap();
        set_parent(app.world_mut(), child, scope).unwrap();
        app.update();
        let light_text = Theme::new(ThemeKind::Light).text;
        assert_eq!(
            app.world()
                .get::<UiComputedStyle>(scope)
                .unwrap()
                .color(UiStyleProperty::Foreground),
            Some(light_text)
        );
        assert_eq!(
            app.world()
                .get::<UiComputedStyle>(child)
                .unwrap()
                .color(UiStyleProperty::Foreground),
            Some(light_text)
        );
    }

    #[test]
    fn token_only_change_repaints_without_recomputing_styles_or_text() {
        let mut app = App::new();
        app.add_plugins((CorePlugin, StylePlugin));
        let root = app
            .world_mut()
            .spawn((
                UiNode,
                UiThemeScope::new(Theme::default()).with_tokens(PackageTokens(1)),
            ))
            .id();
        let child = app.world_mut().spawn(UiNode).id();
        set_parent(app.world_mut(), child, root).unwrap();
        app.update();
        app.update();
        let _ = app
            .world_mut()
            .resource_mut::<UiDirty>()
            .take(UiDirtyDomain::Paint);
        let passes = app
            .world()
            .resource::<UiStyleResolutionCache>()
            .resolved_passes;
        let text_generation = app
            .world()
            .resource::<UiDirty>()
            .generation(UiDirtyDomain::TextMeasure);
        app.world_mut()
            .get_mut::<UiThemeScope>(root)
            .unwrap()
            .set_tokens(PackageTokens(2));
        app.update();
        assert_eq!(
            app.world()
                .resource::<UiStyleResolutionCache>()
                .resolved_passes,
            passes
        );
        assert_eq!(
            app.world()
                .resource::<UiDirty>()
                .generation(UiDirtyDomain::TextMeasure),
            text_generation
        );
        assert!(
            app.world()
                .resource::<UiDirty>()
                .is_marked(UiDirtyDomain::Paint, child)
        );
    }
}
