//! Demonstration readings only. The host supplies all samples.
use super::*;

#[cfg(test)]
pub(super) fn gallery() -> Result<WidgetTree> {
    view(LcarsTheme::default())
}
pub(super) fn view(t: LcarsTheme) -> Result<WidgetTree> {
    let p = t.palette;
    let labels = (0..32).map(|i| format!("47-{i:03}")).collect::<Vec<_>>();
    let series = [
        ChartSeries::new(
            "PRIMARY",
            vec![
                32., 38., 41., 37., 41., 47., 48., 45., 35., 29., 28., 34., 40., 43., 46., 51.,
                56., 59., 55., 52., 43., 40., 41., 43., 46., 54., 63., 69., 64., 57., 54., 52.,
            ],
            (),
        ),
        ChartSeries::new(
            "RESERVE",
            vec![
                12., 16., 14., 17., 19., 17., 19., 16., 11., 8., 11., 12., 11., 15., 18., 15., 12.,
                17., 21., 18., 15., 12., 9., 13., 16., 18., 19., 21., 23., 20., 19., 16.,
            ],
            (),
        ),
    ];
    let channels =
        [("ARRAY 01", 0.84), ("ARRAY 02", 0.62), ("ARRAY 03", 0.25)].map(|(label, level)| {
            LevelChannel {
                id: label.into(),
                label: label.into(),
                level,
            }
        });
    let reading = MeterReading {
        value: 68.,
        min: 0.,
        max: 100.,
        low: 10.,
        high: 90.,
        optimum_low: 30.,
        optimum_high: 75.,
    };
    let header = WidgetNode::row([
        t.plate(t.label(TextRole::Plate, "07-412"))
            .with_padding(UiEdges::all(8.)),
        WidgetNode::column([]).with_width(Fill(1.)),
        t.label(TextRole::Status, "SENSOR POWER   /   TELEMETRY"),
    ])
    .with_height(Px(48.));
    Ok(WidgetTree::new(
        WidgetNode::column([
            header,
            t.rail([(p.upper, Px(98.)), (p.accent, Px(54.)), (p.lower, Fill(1.))]),
            t.meter("BUS LOAD", reading, "MW"),
            t.level_bars(&channels, 0.35),
            t.rail([(p.lower, Fill(1.)), (p.accent, Px(98.))]),
            t.telemetry_chart(&labels, &series, None)
                .map_err(|e| format!("{e:?}"))?,
        ])
        .with_padding(UiEdges::all(26.))
        .with_gap(16.)
        .with_width(Fill(1.))
        .with_height(Fill(1.))
        .with_rect_fill(p.background, 0.)
        .with_theme_scope(t.scope()),
    ))
}
