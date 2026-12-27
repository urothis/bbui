//! A second composition made only from public LCARS builders.
use super::*;
use bbui_lcars::{ConsolePalette, Corner, Direction, LcarsGeometry};
use bbui_style::Rgba;

#[cfg(test)]
pub(super) fn gallery() -> Result<WidgetTree> {
    view(LcarsTheme::default(), true)
}
pub(super) fn view(theme: LcarsTheme, custom: bool) -> Result<WidgetTree> {
    let p = theme.palette;
    let compact = LcarsTheme {
        geometry: LcarsGeometry::new(66., 63., 9., 3.).ok_or("invalid compact geometry")?,
        palette: if custom {
            ConsolePalette {
                upper: Rgba(0.36, 0.75, 0.74, 1.),
                lower: Rgba(0.64, 0.84, 0.89, 1.),
                accent: theme.selected,
                ..p
            }
        } else {
            p
        },
        ..theme.clone()
    };
    let title = theme.label(TextRole::Status, "LCARS   /   GEOMETRY");
    let corners = WidgetNode::row(
        [
            (Corner::TopLeft, "TOP LEFT"),
            (Corner::TopRight, "TOP RIGHT"),
            (Corner::BottomLeft, "BOTTOM LEFT"),
            (Corner::BottomRight, "BOTTOM RIGHT"),
        ]
        .map(|(corner, name)| {
            WidgetNode::column([
                theme.elbow(corner, p.upper),
                theme.label(TextRole::Numeric, name),
            ])
            .with_gap(7.)
            .with_width(Fill(1.))
        }),
    )
    .with_gap(16.)
    .with_height(Px(134.));
    let branches = WidgetNode::row(
        [
            (Direction::Left, "LEFT"),
            (Direction::Right, "RIGHT"),
            (Direction::Up, "UP"),
            (Direction::Down, "DOWN"),
        ]
        .map(|(direction, name)| {
            WidgetNode::column([
                WidgetNode::row([
                    theme.tee(direction, p.lower),
                    theme.endcap(direction, p.accent),
                ])
                .with_height(Px(36.))
                .with_gap(22.)
                .with_align_items(bbui_layout::UiAlign::Center),
                theme.label(TextRole::Numeric, name),
            ])
            .with_gap(7.)
            .with_width(Fill(1.))
        }),
    )
    .with_gap(16.)
    .with_height(Px(64.));
    let rail = theme.rail([
        (p.upper, Px(80.)),
        (p.accent, Px(32.)),
        (p.lower, Fill(2.)),
        (p.upper, Fill(1.)),
    ]);
    let alternate = WidgetNode::column([
        compact.label_in(
            TextRole::Readout,
            if custom {
                "03    COMPACT DIVIDER    /    CUSTOM PALETTE"
            } else {
                "03    COMPACT DIVIDER    /    ALERT"
            },
            compact.palette.lower,
        ),
        compact.divider(),
    ])
    .with_gap(10.)
    .with_theme_scope(compact.scope());
    Ok(WidgetTree::new(
        WidgetNode::column([
            title,
            rail,
            theme.label(TextRole::Readout, "01    ELBOWS"),
            corners,
            theme.label(TextRole::Readout, "02    JUNCTIONS AND ENDCAPS"),
            branches,
            alternate,
        ])
        .with_gap(17.)
        .with_padding(UiEdges::all(26.))
        .with_rect_fill(p.background, 0.)
        .with_theme_scope(theme.scope())
        .with_width(Fill(1.))
        .with_height(Fill(1.)),
    ))
}
