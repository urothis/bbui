use super::*;

#[derive(Resource)]
struct SegmentedMeasureGate {
    components: Vec<ComponentId>,
    last: Tick,
}

pub(super) fn init_segmented_measure_gate(app: &mut App) {
    let world = app.world_mut();
    let components = vec![
        world.register_component::<ChoiceTabs>(),
        world.register_component::<UiComputedStyle>(),
        world.register_component::<UiFontFace>(),
        world.register_component::<UiTextLayout>(),
    ];
    let last = world.read_change_tick();
    world.insert_resource(SegmentedMeasureGate { components, last });
}

pub(super) fn remove_segmented_intrinsic(on: On<Remove<ChoiceTabs>>, mut commands: Commands) {
    commands.entity(on.entity).remove::<UiWrapRowsIntrinsic>();
}

fn measure_segmented_wrap(
    world: &mut World,
    owner: Entity,
    tabs: &ChoiceTabs,
    theme: &Theme,
) -> UiWrapRowsIntrinsic {
    let fui = matches!(
        tabs.treatment,
        ChoiceTabsTreatment::Segmented { subtle: true }
    );
    let inset = if fui { 4.0 } else { 1.5 };
    let row_height = theme.font_size * theme.line_height + 12.0 + if fui { 2.0 } else { 0.0 };
    UiWrapRowsIntrinsic {
        widths: tabs
            .options
            .iter()
            .enumerate()
            .map(|(index, label)| {
                let border = if fui {
                    2.0
                } else if index + 1 < tabs.options.len() {
                    1.0
                } else {
                    0.0
                };
                measured_text_width(world, owner, label, theme).max(0.0) + 24.0 + border
            })
            .collect(),
        row_height,
        single_row_height: row_height + 2.0 * inset,
        horizontal_inset: inset,
        vertical_inset: inset,
    }
}

/// Shape labels only when their model or font metrics change. Layout packs the
/// cached widths at the assigned width before the first frame is painted.
pub(super) fn sync_segmented_intrinsics(world: &mut World) {
    let gate = world.resource::<SegmentedMeasureGate>();
    let last = gate.last;
    let now = world.read_change_tick();
    let theme_changed = world
        .get_resource_change_ticks::<Theme>()
        .is_some_and(|ticks| ticks.is_changed(last, now));
    let changed = theme_changed || ui_components_changed_since(world, &gate.components, last);
    if !changed {
        return;
    }
    world.resource_mut::<SegmentedMeasureGate>().last = now;
    let mut query = world.query_filtered::<Entity, (
        With<ChoiceTabs>,
        Or<(
            Changed<ChoiceTabs>,
            Changed<UiComputedStyle>,
            Changed<UiFontFace>,
            Changed<UiTextLayout>,
        )>,
    )>();
    let mut changed: Vec<_> = query.iter(world).collect();
    if theme_changed {
        let mut all = world.query_filtered::<Entity, With<ChoiceTabs>>();
        changed.extend(all.iter(world));
        changed.sort_unstable();
        changed.dedup();
    }
    for owner in changed {
        let Some(tabs) = world.get::<ChoiceTabs>(owner).cloned() else {
            continue;
        };
        if !matches!(tabs.treatment, ChoiceTabsTreatment::Segmented { .. }) {
            world.entity_mut(owner).remove::<UiWrapRowsIntrinsic>();
            continue;
        }
        let theme = styled_theme(
            world,
            owner,
            &world.get_resource::<Theme>().cloned().unwrap_or_default(),
        );
        let intrinsic = measure_segmented_wrap(world, owner, &tabs, &theme);
        if world.get::<UiWrapRowsIntrinsic>(owner) != Some(&intrinsic) {
            world.entity_mut(owner).insert(intrinsic);
        }
    }
}

/// One measured segmented layout shared by paint, virtual options, and owner clicks.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub(super) struct ChoiceTabGeometry {
    pub(super) frame: Rect,
    pub(super) cells: Vec<Rect>,
    pub(super) natural_height: f32,
}

impl ChoiceTabGeometry {
    pub(super) fn visual_cell(&self, visual_index: f32) -> Option<Rect> {
        let last = self.cells.len().checked_sub(1)?;
        let position = if visual_index.is_finite() {
            visual_index.clamp(0.0, last as f32)
        } else {
            0.0
        };
        let before = position.floor() as usize;
        let after = (before + 1).min(last);
        let t = position - before as f32;
        let a = self.cells[before];
        let b = self.cells[after];
        if (a.y - b.y).abs() > 0.5 {
            return Some(if t < 0.5 { a } else { b });
        }
        Some(Rect {
            x: a.x + (b.x - a.x) * t,
            y: a.y + (b.y - a.y) * t,
            width: a.width + (b.width - a.width) * t,
            height: a.height + (b.height - a.height) * t,
        })
    }

    pub(super) fn hit(&self, position: [f32; 2]) -> Option<usize> {
        self.cells.iter().position(|cell| {
            position[0] >= cell.x
                && position[0] < cell.x + cell.width
                && position[1] >= cell.y
                && position[1] < cell.y + cell.height
        })
    }
}

pub(super) fn measured_segmented_geometry(
    world: &mut World,
    owner: Entity,
    tabs: &ChoiceTabs,
    rect: Rect,
    theme: &Theme,
) -> Option<ChoiceTabGeometry> {
    if !matches!(tabs.treatment, ChoiceTabsTreatment::Segmented { .. })
        || tabs.options.is_empty()
        || rect.width <= 0.0
        || rect.height <= 0.0
    {
        return None;
    }
    if let Some(wrap) = world.get::<UiWrapRowsIntrinsic>(owner) {
        return Some(segmented_geometry_from_widths(rect, wrap));
    }
    let wrap = measure_segmented_wrap(world, owner, tabs, theme);
    Some(segmented_geometry_from_widths(rect, &wrap))
}

fn segmented_geometry_from_widths(rect: Rect, wrap: &UiWrapRowsIntrinsic) -> ChoiceTabGeometry {
    let inset = wrap.horizontal_inset.min(rect.width * 0.5);
    let available = (rect.width - 2.0 * inset).max(0.0);
    let row_height = wrap.row_height;
    let rows = wrap.row_count(rect.width);
    let natural_height = wrap.height_for_width(rect.width);
    let wrapped = rows > 1 && rect.height + 0.5 >= natural_height;
    let mut x = rect.x + inset;
    let mut y = rect.y + inset;
    let mut max_x = x;
    let total = wrap.widths.iter().sum::<f32>();
    let fit = if wrapped || total <= available {
        1.0
    } else {
        available / total
    };
    let cells = wrap
        .widths
        .iter()
        .copied()
        .map(|width| {
            let width = if wrapped {
                width.min(available)
            } else {
                width * fit
            };
            if wrapped && x > rect.x + inset && x + width > rect.x + inset + available {
                max_x = max_x.max(x);
                x = rect.x + inset;
                y += row_height;
            }
            let cell = Rect {
                x,
                y,
                width,
                height: if wrapped {
                    row_height
                } else {
                    (rect.height - 2.0 * inset).max(0.0)
                },
            };
            x += width;
            cell
        })
        .collect();
    max_x = max_x.max(x);
    ChoiceTabGeometry {
        frame: Rect {
            x: rect.x,
            y: rect.y,
            width: (max_x - rect.x + inset).min(rect.width),
            height: rect.height,
        },
        cells,
        natural_height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_cells_hit_inside_only_and_snap_across_rows() {
        let wrap = UiWrapRowsIntrinsic {
            widths: vec![60., 60., 60.],
            row_height: 30.,
            single_row_height: 30.,
            horizontal_inset: 2.,
            vertical_inset: 2.,
        };
        let geometry = segmented_geometry_from_widths(Rect::new(10., 20., 80., 100.), &wrap);
        for (index, cell) in geometry.cells.iter().enumerate() {
            assert_eq!(geometry.hit([cell.x + 2., cell.y + 2.]), Some(index));
        }
        assert_eq!(
            geometry.hit([geometry.frame.x + geometry.frame.width + 2., 30.]),
            None
        );
        assert_eq!(geometry.visual_cell(1.5), Some(geometry.cells[2]));
    }
}
