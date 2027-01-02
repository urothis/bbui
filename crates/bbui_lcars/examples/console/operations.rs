use super::*;
use bbui_lcars::{AlertMode, LcarsPreset};
use bbui_widgets::{
    Alert, TreeModel, TreeNode,
    menus::MenuEntry,
    navigation::{PageStep, Pages},
};
use std::num::NonZeroUsize;

#[derive(Resource)]
pub(super) struct Operations {
    pub(super) pages: Pages,
    reset: bool,
}
impl Default for Operations {
    fn default() -> Self {
        Self {
            pages: pages(2),
            reset: false,
        }
    }
}
fn pages(index: usize) -> Pages {
    Pages::new(48, NonZeroUsize::new(4).unwrap_or(NonZeroUsize::MIN), index)
}
#[derive(Component, Debug, Clone, PartialEq)]
struct Report;
#[derive(Component, Debug, Clone, PartialEq)]
struct Reset;
fn theme() -> LcarsTheme {
    let theme = LcarsTheme::preset(LcarsPreset::Ds9Federation).with_alert(AlertMode::Yellow);
    compact_theme(theme)
}
fn compact_theme(mut theme: LcarsTheme) -> LcarsTheme {
    theme.geometry = bbui_lcars::LcarsGeometry::new(98., 72., 10., 3.).unwrap_or_default();
    theme
}
fn report(t: &LcarsTheme, p: Pages) -> Result<WidgetNode> {
    let rows = WidgetNode::column(p.range().map(|i| {
        let code = 1024 + i * 37;
        WidgetNode::row([
            t.label(TextRole::Readout, format!("{:03}", i + 1))
                .with_width(Px(54.)),
            t.label(
                TextRole::Readout,
                ["RELAY", "ISOLINEAR", "OPTICAL", "BUFFER"][i % 4],
            )
            .with_width(Fill(1.)),
            t.label_in(
                TextRole::Readout,
                format!("{code:04}   /   {:02}", (i * 17) % 99),
                t.selected,
            )
            .with_width(Px(85.)),
        ])
        .with_height(Px(36.))
    }))
    .with_gap(0.)
    .with_height(Px(144.));
    Ok(WidgetNode::column([
        t.label(TextRole::Readout, "02    /    DIAGNOSTIC LOG"),
        rows,
        t.scrollbar("Log page", p.count(), 1, p.index())?,
        t.pagination(p),
    ])
    .with_gap(12.)
    .with_component(Report)
    .with_width(Fill(1.))
    .with_height(Fill(1.)))
}

#[cfg(test)]
pub(super) fn gallery() -> Result<WidgetTree> {
    view(
        theme(),
        false,
        Operations::default().pages,
        AlertMode::Yellow,
    )
}
pub(super) fn view(
    base: LcarsTheme,
    compact: bool,
    current: Pages,
    mode: AlertMode,
) -> Result<WidgetTree> {
    let t = compact_theme(base);
    let p = t.palette;
    let tree = TreeModel {
        nodes: [
            "COMPUTER CORE",
            "PRIMARY",
            "SECONDARY",
            "SENSOR BUS",
            "PORT",
            "STARBOARD",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let id = i as u64 + 1;
            let root = id - (id - 1) % 3;
            TreeNode {
                id,
                value: name.to_string(),
                parent: (id != root).then_some(root),
                children: if id == root {
                    vec![id + 1, id + 2]
                } else {
                    vec![]
                },
                enabled: true,
                expanded: true,
            }
        })
        .collect(),
        ..default()
    };
    let (severity, title) = match mode {
        AlertMode::Normal => (AlertSeverity::Warning, "PROCESSOR STATUS"),
        AlertMode::Yellow => (AlertSeverity::Warning, "YELLOW ALERT"),
        AlertMode::Red => (AlertSeverity::Error, "RED ALERT"),
    };
    let tools = t.button_bank([
        t.context_menu(
            "LOG   /   RIGHT CLICK",
            [
                MenuEntry::command("first", "FIRST PAGE"),
                MenuEntry::command("last", "LAST PAGE"),
            ],
        ),
        t.tooltip(
            "Return to the first diagnostic page",
            t.pill_button("RESET VIEW", t.selected)
                .with_component(Reset),
        )
        .with_width(Fill(1.)),
    ]);
    let left = WidgetNode::column([
        t.label(TextRole::Readout, "01    /    SUBSYSTEMS"),
        t.tree("SYSTEM TREE", tree).with_height(Px(208.)),
        t.disclosure(
            "REPLICATION",
            true,
            [
                t.label(TextRole::Numeric, "TRANSFER     064  /  100"),
                t.progress("Transfer", 0.64),
                t.label(TextRole::Numeric, "VERIFYING BUFFER"),
                t.loading("Verifying buffer"),
            ],
        )
        .with_key("replication"),
    ])
    .with_width(Fill(1.))
    .with_height(Fill(1.))
    .with_gap(8.);
    let right = WidgetNode::column([report(&t, current)?, tools])
        .with_width(Fill(1.))
        .with_height(Fill(1.))
        .with_gap(8.);
    Ok(WidgetTree::new(
        WidgetNode::column([
            WidgetNode::row([
                t.label(TextRole::Status, "OPERATIONS   /   SYSTEM LOG")
                    .with_width(Fill(1.)),
                t.label_in(TextRole::Readout, "04-217", t.selected),
            ])
            .with_height(Px(42.)),
            t.rail([
                (p.upper, Px(120.)),
                (p.lower, Fill(1.)),
                (p.accent, Px(72.)),
            ]),
            t.alert_banner(
                &Alert::new(
                    severity,
                    "Secondary processor offline. Diagnostics in progress.",
                )
                .title(title),
            ),
            super::deck::columns(left, right, compact)
                .with_height(Fill(1.))
                .with_gap(24.),
            t.rail([(p.upper, Fill(1.)), (p.lower, Px(86.))]),
        ])
        .with_gap(10.)
        .with_padding(UiEdges::all(24.))
        .with_width(Fill(1.))
        .with_height(Fill(1.))
        .with_rect_fill(p.background, 0.)
        .with_theme_scope(t.scope()),
    ))
}
pub(super) fn modal(mut events: MessageReader<ModalEvent>, state: Option<ResMut<Operations>>) {
    if let Some(mut state) = state {
        for event in events.read() {
            if matches!(&event.dismissal,ModalDismissal::Action(id) if id=="confirm") {
                state.reset = true;
            }
        }
    }
}
pub(super) fn update(world: &mut World) -> Result {
    let theme = world
        .get_resource::<diagnostics::Diagnostics>()
        .map_or_else(theme, |d| compact_theme(d.theme()));
    let state = world.resource_mut::<Operations>().into_inner();
    let mut next = if std::mem::take(&mut state.reset) {
        pages(0)
    } else {
        state.pages
    };
    for event in ViewMount(world.resource::<PanelRoot>().0).read_for(world, update) {
        match event {
            WidgetEvent::Activated { target } => {
                if let Some(step) = world.get::<PageStep>(target) {
                    next = next.moved(*step);
                }
                if world.get::<Reset>(target).is_some() {
                    let window = world
                        .query_filtered::<Entity, With<PrimaryWindow>>()
                        .single(world)?;
                    theme
                        .confirmation("RESET VIEW", "Return to the first log page?", "RESET")
                        .show(world, window)
                        .map_err(|e| format!("{e:?}"))?;
                }
            }
            WidgetEvent::MenuCommand { command_id, .. } => match command_id.as_str() {
                "first" => next = pages(0),
                "last" => next = pages(usize::MAX),
                _ => {}
            },
            WidgetEvent::NumericChanging { after, .. }
            | WidgetEvent::NumericCommitted { after, .. } => {
                next = pages(after.as_f64().round() as usize)
            }
            WidgetEvent::NumericCancelled { restored, .. } => {
                if let Some(offset) = restored.first() {
                    next = pages(offset.as_f64() as usize);
                }
            }
            WidgetEvent::ValueChanged {
                after: WidgetValue::Unsigned(offset),
                ..
            } => next = pages(offset as usize),
            _ => {}
        }
    }
    if world.resource::<Operations>().pages != next {
        let root = world
            .query_filtered::<Entity, With<Report>>()
            .single(world)?;
        WidgetTree::new(report(&theme, next)?)
            .reconcile(world, root)
            .map_err(|e| format!("{e:?}"))?;
        world.resource_mut::<Operations>().pages = next;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_widgets::{
        Slider, WidgetAction, WidgetActionKind, WidgetActionQueue, actions::apply_widget_actions,
    };
    #[test]
    fn log_page_changes_keep_the_scrollbar_and_tree_in_sync() -> Result {
        let mut world = World::new();
        world.init_resource::<Theme>();
        world.init_resource::<WidgetActionQueue>();
        world.init_resource::<WidgetEventQueue>();
        world.init_resource::<Operations>();
        let panel = gallery()?
            .spawn(&mut world, None)
            .map_err(|e| format!("{e:?}"))?;
        world.insert_resource(PanelRoot(panel));
        let tree = world
            .query_filtered::<Entity, With<TreeModel<String>>>()
            .single(&world)?;
        let slider = world
            .query_filtered::<Entity, With<Slider>>()
            .single(&world)?;
        let next = world
            .query::<(Entity, &PageStep)>()
            .iter(&world)
            .find(|(_, p)| **p == PageStep::Next)
            .ok_or("missing next")?
            .0;
        for (entity, action, index) in [
            (next, WidgetActionKind::Activate, 3),
            (slider, WidgetActionKind::SetNumber(8.), 8),
        ] {
            world
                .resource_mut::<WidgetActionQueue>()
                .push(WidgetAction::new(entity, action));
            apply_widget_actions(&mut world);
            update(&mut world)?;
            assert_eq!(world.resource::<Operations>().pages.index(), index);
            assert_eq!(
                world
                    .get::<Slider>(slider)
                    .ok_or("lost scrollbar")?
                    .typed_value()
                    .as_f64(),
                index as f64
            );
            assert!(world.get::<TreeModel<String>>(tree).is_some());
        }
        Ok(())
    }
}
