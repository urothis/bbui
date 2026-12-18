use super::*;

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
    let inset = 1.5_f32.min(rect.width * 0.5);
    let available = (rect.width - 2.0 * inset).max(0.0);
    let widths: Vec<_> = tabs
        .options
        .iter()
        .map(|label| measured_text_width(world, owner, label, theme).max(0.0) + 24.0)
        .collect();
    let row_height = (theme.font_size * theme.line_height + 12.0).max(24.0);
    let mut rows = 1usize;
    let mut row_width = 0.0_f32;
    for width in &widths {
        let width = width.min(available);
        if row_width > 0.0 && row_width + width > available {
            rows += 1;
            row_width = 0.0;
        }
        row_width += width;
    }
    let natural_height = if rows == 1 {
        34.0
    } else {
        rows as f32 * row_height + 2.0 * inset
    };
    let wrapped = rows > 1 && rect.height + 0.5 >= natural_height;
    let mut x = rect.x + inset;
    let mut y = rect.y + inset;
    let mut max_x = x;
    let total = widths.iter().sum::<f32>();
    let fit = if wrapped || total <= available {
        1.0
    } else {
        available / total
    };
    let cells = widths
        .into_iter()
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
    Some(ChoiceTabGeometry {
        frame: Rect {
            x: rect.x,
            y: rect.y,
            width: (max_x - rect.x + inset).min(rect.width),
            height: rect.height,
        },
        cells,
        natural_height,
    })
}
