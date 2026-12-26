use bbui::prelude::{ChartSeries, LevelChannel, MeterReading};
use bbui_eva::{
    EvaTheme, EvaTone, EvaVisuals,
    charts::{ChartKind, EvaChart},
    telemetry,
};
use bbui_lcars::LcarsTheme;
use bbui_widgets::telemetry::SampleError;

#[test]
fn meters_and_channels_accept_the_same_snapshot() {
    let eva = EvaTheme::default();
    let lcars = LcarsTheme::default();
    let visuals = EvaVisuals::default();
    let reading = MeterReading {
        value: 80.,
        min: 0.,
        max: 100.,
        low: 10.,
        high: 90.,
        optimum_low: 30.,
        optimum_high: 75.,
    };
    assert_eq!(reading.normalized(), 0.8);
    assert_eq!(EvaTone::from(reading.severity()), EvaTone::Caution);
    for node in [
        telemetry::meter(&eva, "BUS", reading, "MW", &visuals),
        lcars.meter("BUS", reading, "MW"),
    ] {
        assert!(
            node.accessible_name
                .as_deref()
                .is_some_and(|s| s.contains("80.0 MW"))
        );
    }
    let channels = [LevelChannel {
        id: "a".into(),
        label: "ARRAY".into(),
        level: 0.25,
    }];
    let _ = telemetry::level_bars(&eva, &channels, 0.35, &visuals);
    let levels = lcars.level_bars(&channels, 0.35);
    assert_eq!(levels.children.len(), 1);
}

#[test]
fn lcars_can_render_an_eva_chart_window_without_copying_samples() {
    let mut chart = EvaChart::new(
        ChartKind::Bar,
        EvaTheme::default(),
        vec!["00".into(), "01".into(), "02".into()],
        vec![
            ChartSeries::new("A", vec![90., 2., 4.], EvaTone::Nominal),
            ChartSeries::new("B", vec![1., 5., 1.], EvaTone::Live),
        ],
    )
    .unwrap_or_else(|err| panic!("{err:?}"));
    assert!(chart.set_range_points(Some(2)).is_ok());
    let lcars = LcarsTheme::default();
    let render =
        |chart: &EvaChart| lcars.telemetry_chart(&chart.labels, &chart.series, chart.range_points);
    let view = render(&chart).unwrap_or_else(|err| panic!("{err:?}"));
    let bars = &view.children[1].children;
    assert_eq!(bars.len(), chart.labels.len() - chart.visible_start());
    assert_eq!(bars[0].accessible_name.as_deref(), Some("01, B: 5, A: 2"));
    chart.series[0].values[1] = -1.;
    assert!(matches!(
        render(&chart),
        Err(SampleError::NegativeSeriesValue)
    ));
    assert!(chart.validate().is_err());
}
