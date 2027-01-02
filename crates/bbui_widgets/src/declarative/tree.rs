use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct WidgetTree {
    pub root: WidgetNode,
}

impl WidgetTree {
    pub fn unmount(world: &mut World, root: Entity) {
        if world.get::<UiNode>(root).is_some() {
            bbui_core::detach_from_parent(world, root);
            super::reconcile::remove_subtree(world, root);
        }
    }

    pub fn new(root: WidgetNode) -> Self {
        Self { root }
    }

    pub fn with_component<T: Component + Clone + PartialEq + std::fmt::Debug>(
        mut self,
        component: T,
    ) -> Self {
        self.root = self.root.with_component(component);
        self
    }

    pub fn with_theme_scope(self, scope: UiThemeScope) -> Self {
        self.with_component(scope)
    }

    /// Spawn every declaration node as a Bevy entity, preserving tree order in `UiChildren`.
    ///
    /// The root is also attached to `parent` when supplied. Number declarations are validated
    /// before any entity is created, so invalid values cannot leave behind a partial tree.
    pub fn spawn(
        &self,
        world: &mut World,
        parent: Option<Entity>,
    ) -> Result<Entity, WidgetTreeError> {
        if let Some(parent) = parent
            && world.get::<UiNode>(parent).is_none()
        {
            return Err(WidgetTreeError::Hierarchy(UiHierarchyError::MissingParent));
        }
        validate_node(&self.root)?;
        let entity = spawn_node(world, &self.root, parent)?;
        world.entity_mut(entity).insert(crate::ViewRoot);
        Ok(entity)
    }

    /// Reconcile a previously mounted tree in place. Matching keyed children retain their
    /// entities, focus, scroll position, and widget state. Changed declarations update those
    /// controls; removed nodes cancel active interactions before despawning.
    pub fn reconcile(&self, world: &mut World, root: Entity) -> Result<Entity, WidgetTreeError> {
        if world.get::<WidgetElement>(root).is_none() {
            return Err(WidgetTreeError::MissingRoot);
        }
        if world
            .get::<WidgetElement>(root)
            .is_some_and(|element| !element.spec.same_kind(&self.root.spec))
        {
            return Err(WidgetTreeError::RootTypeChanged);
        }
        preflight_reconcile(world, root, &self.root)?;
        reconcile_node(world, root, &self.root)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WidgetTreeError {
    MissingRoot,
    RootTypeChanged,
    DuplicateKey(String),
    ConflictingAttachment {
        key: Option<String>,
        component: &'static str,
    },
    InvalidRegisteredWidget {
        key: Option<String>,
        widget: &'static str,
        message: String,
    },
    InvalidLayout {
        key: Option<String>,
        message: &'static str,
    },
    InvalidNumberField {
        key: Option<String>,
    },
    InvalidSlider {
        key: Option<String>,
        message: &'static str,
    },
    Hierarchy(UiHierarchyError),
    FileBrowser {
        operation: &'static str,
        path: PathBuf,
        message: String,
    },
    InvalidColorRamp {
        key: Option<String>,
        message: String,
    },
    InvalidHsvColor {
        key: Option<String>,
        message: String,
    },
    InvalidCurveEditor {
        key: Option<String>,
        message: String,
    },
    InvalidCollection {
        key: Option<String>,
        message: String,
    },
    InvalidDataTable {
        key: Option<String>,
        message: String,
    },
    InvalidNodeGraph {
        key: Option<String>,
        message: String,
    },
    InvalidCanvas {
        key: Option<String>,
        message: String,
    },
    InvalidMenu {
        key: Option<String>,
        message: String,
    },
}
