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

#[test]
fn standalone_meters_publish_one_real_range_per_theme() {
    use bbui::{
        BbuiPlugin,
        widgets::{WidgetNode, WidgetTree},
    };
    use bevy::{
        a11y::AccessibilityNode,
        asset::AssetPlugin,
        clipboard::ClipboardPlugin,
        input::InputPlugin,
        prelude::{App, ImagePlugin, MinimalPlugins},
        window::WindowPlugin,
    };
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(AssetPlugin::default())
        .add_plugins(WindowPlugin {
            primary_window: None,
            ..Default::default()
        })
        .add_plugins((ImagePlugin::default(), InputPlugin, ClipboardPlugin))
        .add_plugins(BbuiPlugin);
    let reading = MeterReading {
        value: 68.,
        min: 10.,
        max: 120.,
        low: 20.,
        high: 100.,
        optimum_low: 40.,
        optimum_high: 80.,
    };
    let tree = |r| {
        WidgetTree::new(WidgetNode::column([
            telemetry::meter(&EvaTheme::default(), "BUS", r, "MW", &EvaVisuals::default()),
            LcarsTheme::default().meter("BUS", r, "MW"),
        ]))
    };
    let root = tree(reading).spawn(app.world_mut(), None).unwrap();
    app.update();
    let meters = |app: &mut App| {
        let world = app.world_mut();
        world
            .query::<&AccessibilityNode>()
            .iter(world)
            .filter(|node| {
                matches!(
                    node.0.role(),
                    accesskit::Role::Meter | accesskit::Role::ProgressIndicator
                )
            })
            .map(|n| n.0.clone())
            .collect::<Vec<_>>()
    };
    let nodes = meters(&mut app);
    assert_eq!(nodes.len(), 2);
    for node in nodes {
        assert_eq!(node.role(), accesskit::Role::Meter);
        assert_eq!(node.min_numeric_value(), Some(10.));
        assert_eq!(node.max_numeric_value(), Some(120.));
        assert_eq!(node.numeric_value(), Some(68.));
        assert_eq!(node.value(), Some("68.0 MW"));
    }
    for invalid in [
        MeterReading {
            min: 120.,
            ..reading
        },
        MeterReading {
            high: f32::NAN,
            ..reading
        },
        MeterReading {
            optimum_low: 81.,
            ..reading
        },
        MeterReading {
            value: f32::INFINITY,
            ..reading
        },
    ] {
        assert_eq!(invalid.normalized(), 0.);
        assert_eq!(invalid.formatted("MW"), "INVALID");
        assert_eq!(EvaTone::from(invalid.severity()), EvaTone::Danger);
        tree(invalid).reconcile(app.world_mut(), root).unwrap();
        app.update();
        assert!(meters(&mut app).is_empty());
    }
    tree(reading).reconcile(app.world_mut(), root).unwrap();
    app.update();
    assert_eq!(meters(&mut app).len(), 2);
}
