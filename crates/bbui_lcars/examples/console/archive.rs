//! Sample archive. The host owns the filters and chooses the keypad target.
use super::*;
use bbui_widgets::{
    DataTable, KeypadKey, ListItem, ListModel, NumericField, NumericValue, OptionValues,
    TableColumn, TableRow,
};

#[derive(Resource, Default)]
pub(super) struct Filters {
    query: String,
    class: Option<String>,
}

impl Filters {
    fn records(&self) -> Vec<TableRow> {
        let query = self.query.trim().to_uppercase();
        (1u64..=48)
            .filter_map(|id| {
                let (class, sector) = match id % 3 {
                    1 => ("RELAY", "DENEB"),
                    2 => ("PROBE", "VEGA"),
                    _ => ("BEACON", "RIGEL"),
                };
                let cells = vec![
                    format!("{id:04}"),
                    class.into(),
                    format!("{sector} {:02}", id.div_ceil(3)),
                    format!("{:03}", (id * 37) % 360),
                ];
                (self
                    .class
                    .as_deref()
                    .is_none_or(|c| c == "ALL" || c == class)
                    && cells.iter().any(|cell| cell.contains(&query)))
                .then_some(TableRow { id, cells })
            })
            .collect()
    }
}

#[cfg(test)]
pub(super) fn gallery() -> Result<WidgetTree> {
    view(LcarsTheme::default(), false)
}
pub(super) fn view(t: LcarsTheme, compact: bool) -> Result<WidgetTree> {
    let p = t.palette;
    let header = WidgetNode::row([
        t.plate(t.label(TextRole::Plate, "09-281"))
            .with_padding(UiEdges::all(8.)),
        WidgetNode::column([]).with_width(Fill(1.)),
        t.label(TextRole::Status, "SCIENCE   /   SENSOR ARCHIVE"),
    ])
    .with_height(Px(44.));
    let data = DataTable {
        columns: vec![
            TableColumn::new("ID", 82.),
            TableColumn::new("CLASS", 120.),
            TableColumn::new("SECTOR", 155.),
            TableColumn::new("AZIMUTH", 111.),
        ],
        rows: Filters::default().records(),
        multi_select: false,
        ..default()
    };
    let log = ListModel {
        items: (1..=24)
            .map(|id| ListItem {
                id,
                enabled: true,
                value: format!(
                    "08:{:02}    /    {}    /    {:04}",
                    60 - id,
                    ["LINK", "SCAN", "SYNC"][id as usize % 3],
                    id
                ),
            })
            .collect(),
        multi_select: false,
        ..default()
    };
    let query = WidgetNode::column([
        t.label(TextRole::Readout, "01   /   FILTER RECORDS"),
        WidgetNode::row([
            t.text_input("ID, CLASS OR SECTOR", ""),
            t.dropdown(
                "Class",
                ["ALL", "PROBE", "BEACON", "RELAY"].map(|s| (s, s)),
                Some("ALL"),
            )?
            .with_width(Px(166.)),
        ])
        .with_gap(8.)
        .with_height(Px(t.geometry.key_height())),
        t.table("Sensor records", data).with_height(Fill(1.)),
    ])
    .with_width(Px(468.))
    .with_height(Fill(1.))
    .with_gap(8.);
    let entry = WidgetNode::column([
        t.label(TextRole::Readout, "02   /   RECORD NUMBER"),
        t.numeric_input("ID", NumericField::unsigned(1)),
        t.keypad(),
        t.rail([(p.upper, Fill(1.)), (p.accent, Px(32.))]),
        t.scrolling_list("EVENT LOG", log).with_height(Fill(1.)),
    ])
    .with_gap(8.)
    .with_width(Fill(1.))
    .with_height(Fill(1.));
    Ok(WidgetTree::new(
        WidgetNode::column([
            header,
            t.rail([(p.upper, Px(98.)), (p.accent, Px(54.)), (p.lower, Fill(1.))]),
            super::deck::columns(query, entry, compact)
                .with_gap(22.)
                .with_height(Fill(1.)),
            t.rail([(p.lower, Fill(1.)), (p.upper, Px(18.)), (p.accent, Px(98.))]),
        ])
        .with_padding(UiEdges::all(26.))
        .with_gap(12.)
        .with_width(Fill(1.))
        .with_height(Fill(1.))
        .with_rect_fill(p.background, 0.)
        .with_theme_scope(t.scope()),
    ))
}

pub(super) fn update(world: &mut World) -> Result {
    let events = ViewMount(world.resource::<PanelRoot>().0).read_for(world, update);
    let mut refresh = false;
    let mut lookup = None;
    for event in events {
        match event {
            WidgetEvent::Activated { target } => {
                if let Some(key) = world.get::<KeypadKey>(target).copied() {
                    let field = world
                        .query_filtered::<Entity, With<NumericField>>()
                        .single(world)?;
                    key.apply(world, field);
                    // Enter also confirms an unchanged ID after a filter change.
                    if key == KeypadKey::Enter
                        && let Some(field) = world.get::<NumericField>(field)
                        && field.editing.is_none()
                        && field.expression_error.is_none()
                        && let NumericValue::Unsigned(id) = field.typed_value()
                    {
                        lookup = Some(id);
                    }
                }
            }
            WidgetEvent::TextChanged { text, .. } => {
                world.resource_mut::<Filters>().query = text;
                refresh = true;
                lookup = None;
            }
            WidgetEvent::ValueChanged {
                target,
                after: WidgetValue::Option(index),
                ..
            } => {
                if let Some(ids) = world.get::<OptionValues>(target) {
                    let class = ids.value_at(index).map(str::to_owned);
                    world.resource_mut::<Filters>().class = class;
                    refresh = true;
                    lookup = None;
                }
            }
            WidgetEvent::ValueChanged {
                after: WidgetValue::Unsigned(id),
                ..
            } => {
                lookup = Some(id);
            }
            _ => {}
        }
    }
    if refresh {
        let rows = world.resource::<Filters>().records();
        let mut table = world.query::<&mut DataTable>().single_mut(world)?;
        table.rows = rows;
        table.scroll_rows = 0;
        table.selection.clear();
        if let Some((col, asc)) = table.sort {
            table.sort_by(col, asc);
        }
    }
    if let Some(id) = lookup {
        let mut table = world.query::<&mut DataTable>().single_mut(world)?;
        if let Some(index) = table.rows.iter().position(|row| row.id == id) {
            table.select(id, false, false);
            table.scroll_rows = index;
        } else {
            table.selection.clear();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_widgets::{
        Dropdown, TextField, WidgetAction, WidgetActionKind, WidgetActionQueue,
        actions::apply_widget_actions,
    };

    #[test]
    fn archive_filters_and_selects_by_stable_record_id() -> Result {
        let mut world = World::new();
        world.init_resource::<Theme>();
        world.init_resource::<WidgetEventQueue>();
        world.init_resource::<WidgetActionQueue>();
        world.init_resource::<Filters>();
        let panel = gallery()?
            .spawn(&mut world, None)
            .map_err(|e| format!("{e:?}"))?;
        world.insert_resource(PanelRoot(panel));
        let text = world
            .query_filtered::<Entity, With<TextField>>()
            .single(&world)?;
        let dropdown = world
            .query_filtered::<Entity, With<Dropdown>>()
            .single(&world)?;
        let act = |world: &mut World, target, kind| -> Result {
            world
                .resource_mut::<WidgetActionQueue>()
                .push(WidgetAction::new(target, kind));
            apply_widget_actions(world);
            update(world)
        };
        act(
            &mut world,
            text,
            WidgetActionKind::InsertText("vega".into()),
        )?;
        assert_eq!(world.query::<&DataTable>().single(&world)?.rows.len(), 16);
        act(&mut world, dropdown, WidgetActionKind::ChooseOption(2))?;
        assert!(world.query::<&DataTable>().single(&world)?.rows.is_empty());
        act(&mut world, dropdown, WidgetActionKind::ChooseOption(1))?;
        for key in [
            KeypadKey::Digit(1),
            KeypadKey::Digit(8),
            KeypadKey::Backspace,
            KeypadKey::Digit(4),
            KeypadKey::Enter,
        ] {
            let button = world
                .query::<(Entity, &KeypadKey)>()
                .iter(&world)
                .find(|(_, k)| **k == key)
                .ok_or("missing key")?
                .0;
            act(&mut world, button, WidgetActionKind::Activate)?;
        }
        let enter = world
            .query::<(Entity, &KeypadKey)>()
            .iter(&world)
            .find(|(_, k)| **k == KeypadKey::Enter)
            .ok_or("missing enter")?
            .0;
        assert_eq!(
            world.query::<&DataTable>().single(&world)?.selection.active,
            Some(14)
        );
        act(&mut world, dropdown, WidgetActionKind::ChooseOption(0))?;
        assert_eq!(
            world.query::<&DataTable>().single(&world)?.selection.active,
            None
        );
        act(&mut world, enter, WidgetActionKind::Activate)?;
        let table = world.query::<&DataTable>().single(&world)?;
        assert_eq!(table.selection.active, Some(14));
        assert_eq!(table.rows[table.scroll_rows].id, 14);
        Ok(())
    }
}
