use super::*;

/// One measured source segmented layout shared by paint, virtual options, and owner clicks.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub(super) struct ChoiceTabGeometry {
    pub(super) frame: Rect,
    pub(super) cells: Vec<Rect>,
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
        Some(Rect {
            x: a.x + (b.x - a.x) * t,
            y: a.y,
            width: a.width + (b.width - a.width) * t,
            height: a.height,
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

pub(super) fn source_segmented_geometry(
    world: &mut World,
    owner: Entity,
    tabs: &ChoiceTabs,
    rect: Rect,
    theme: &Theme,
) -> Option<ChoiceTabGeometry> {
    let source = world.get::<UiRole>(owner).is_some_and(|role| {
        matches!(
            role.0.as_str(),
            "evangelion-segmented" | "evangelion-segmented-fui"
        )
    });
    if !source || tabs.options.is_empty() || rect.width <= 0.0 || rect.height <= 0.0 {
        return None;
    }
    let inset = 1.5_f32.min(rect.width * 0.5);
    let available = (rect.width - 2.0 * inset).max(0.0);
    let widths: Vec<_> = tabs
        .options
        .iter()
        .map(|label| measured_text_width(world, owner, label, theme).max(0.0) + 24.0)
        .collect();
    let total = widths.iter().sum::<f32>();
    let fit = if total > available {
        available / total
    } else {
        1.0
    };
    let mut x = rect.x + inset;
    let cells = widths
        .into_iter()
        .map(|width| {
            let width = width * fit;
            let cell = Rect {
                x,
                y: rect.y + inset,
                width,
                height: (rect.height - 2.0 * inset).max(0.0),
            };
            x += width;
            cell
        })
        .collect();
    Some(ChoiceTabGeometry {
        frame: Rect {
            x: rect.x,
            y: rect.y,
            width: (x - rect.x + inset).min(rect.width),
            height: rect.height,
        },
        cells,
    })
}
