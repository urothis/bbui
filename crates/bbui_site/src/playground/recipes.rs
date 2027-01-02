//! Each recipe owns its controls, Rust source and working preview.
use super::*;
use bbui::widgets::{
    ChoiceTabsVariant, DataTable, MenuEntry, NodeCategory, NodeSocket, SocketType, TableColumn,
    TableRow, TreeNode, assistant as chat,
};
use bbui_eva::{
    EvaPreset, EvaTheme,
    hex_field::{EvaHexField, HexFieldBands, HexFieldMode},
};
use bbui_layout::UiEdges;
use bbui_lcars::{Corner, LcarsTheme};
use examples::{Signal, interpolation, session_key};
use view::{art, box_of, text};

const fn progress_fields(animated: bool) -> [Field; 6] {
    [
        Range("Bar height", 8, 20, 48),
        Range("Progress %", 0, 48, 100),
        Range("Segments", 0, 0, 24),
        Range("Ticks", 0, 0, 20),
        Flag("Gradient", false),
        Flag("Indeterminate", animated),
    ]
}
const MOTION: [Field; 6] = progress_fields(true);
const INVALIDATION: [Field; 6] = progress_fields(false);
const PROGRESS: &str = r#"use bbui::widgets::ProgressStyle;
use bbui_style::Rgba;
let accent = Rgba(0.3, 0.9, 0.8, 1.);
let text = Rgba(1.,1.,1.,1.);
let mut style = if {Gradient} { ProgressStyle::gradient([accent, text]) } else { ProgressStyle::solid(accent) };
if {Segments} > 0 { style = style.with_segments({Segments}); }
if {Ticks} > 0 { style = style.with_ticks({Ticks}); }
let bar = if {Indeterminate} { WidgetNode::indeterminate_progress() } else { WidgetNode::progress({Progress %}.0 / 100.) };
bar.with_progress_style(style).with_height(UiLength::Px({Bar height}.0))"#;
fn eva(o: Settings, c: &Skin) -> EvaTheme {
    EvaTheme::new(
        match o.text("Preset") {
            "Modern" => EvaPreset::Modern,
            "Mono" => EvaPreset::Mono,
            _ => EvaPreset::Original,
        },
        c.kind,
    )
}
const PRESET: Field = Choice("Preset", &["Original", "Modern", "Mono"]);

// Contextual labels are defaults, so reset and shared URLs agree with each lesson.
pub(super) fn preset(page: &str, id: &str) -> &'static [(&'static str, &'static str)] {
    match (page, id) {
        ("commands", "keycap") => &[("Label", "Run command")],
        ("architecture", "keycap") => &[("Label", "Dispatch event")],
        ("widgets", "keycap") => &[("Label", "Update count")],
        ("widget-packages", "keycap") => &[("Label", "Invoke widget")],
        ("accessibility", "keycap") => &[("Label", "Activate with keyboard")],
        ("widgets", "action") => &[("Label", "Enable alerts"), ("Active label", "Mute alerts")],
        ("modal-dialog", "action") => &[
            ("Label", "Remember choice"),
            ("Active label", "Forget choice"),
        ],
        ("invalidation", "action") => &[
            ("Label", "Edit"),
            ("Active label", "Finish editing this item"),
        ],
        ("workspace", "tabs") => &[("First", "Scene"), ("Second", "Layers")],
        ("chrome", "tabs") => &[("First", "Editor"), ("Second", "Settings")],
        ("inputs", "combo") => &[
            ("Placeholder", "Find a language"),
            ("First item", "Rust"),
            ("Second item", "Ruby"),
            ("Third item", "Python"),
        ],
        ("collections", "combo") => &[
            ("Placeholder", "Filter layers"),
            ("First item", "Sky"),
            ("Second item", "Forest"),
            ("Third item", "Ocean"),
        ],
        ("shortcuts", "combo") => &[
            ("Placeholder", "Type a command"),
            ("First item", "Print"),
            ("Second item", "Publish"),
            ("Third item", "Paste"),
        ],
        ("performance", "stack") => &[("Label", "Batch")],
        ("live-layout", "stack") => &[("Label", "Panel")],
        _ => &[],
    }
}

pub(super) fn recipe(id: &str) -> Option<Recipe> {
    Some(match id {
        "rich-status" => Recipe {
            fields: &[
                Input("Status", "Saved "),
                Input("File", "scene.ron"),
                Input("Link label", " Open docs"),
                Range("Width", 160, 420, 600),
            ],
            rust: r#"RichText::new()
    .strong({Status})
    .code({File})
    .link({Link label}, "getting-started.md")
    .view({Width}.)"#,
            preview: |o, _, _, inner, _| {
                vec![
                    RichText::new()
                        .strong(o.text("Status"))
                        .code(o.text("File"))
                        .link(o.text("Link label"), "getting-started.md")
                        .view(o.f("Width").min(inner)),
                ]
            },
        },
        "signal" => Recipe {
            fields: &[
                Range("Amplitude", 5, 48, 62),
                Range("Frequency", 1, 4, 10),
                Range("Phase", 0, 36, 360),
            ],
            rust: r#"use bbui_layout::UiAlign;
use std::f32::consts::PI;
let amplitude = {Amplitude}.0;
let frequency = {Frequency}.0;
let phase = {Phase}_f32.to_radians();
let mint = Theme::default().accent;
let bars = (0..56).map(|i| {
    let x = i as f32 / 56.;
    let angle = x * frequency * PI;
    let y = (angle + phase).sin();
    let h = 4. + amplitude * y.abs()
        * (1. + (x * 9.).sin().abs());
    WidgetNode::column([])
        .with_width(UiLength::Fill(1.))
        .with_height(UiLength::Px(h))
        .with_rect_fill(mint, 3.)
});
WidgetNode::row(bars).with_gap(2.)
    .with_align_items(UiAlign::Center)
    .with_height(UiLength::Px(132.))"#,
            preview: |o, _, c, _, _| {
                let bars = (0..56).map(|i| {
                    let x = i as f32 / 56.;
                    let y = (x * o.f("Frequency") * std::f32::consts::PI
                        + o.f("Phase").to_radians())
                    .sin();
                    let h = 4. + o.f("Amplitude") * y.abs() * (1. + (x * 9.).sin().abs());
                    N::column([])
                        .with_width(Fill(1.))
                        .with_height(Px(h))
                        .with_rect_fill(c.accent, 3.)
                });
                vec![
                    text("WAVEFORM    /    LIVE", 12., c.accent).bold(),
                    N::row(bars)
                        .with_gap(2.)
                        .with_width(Fill(1.))
                        .with_align_items(bbui_layout::UiAlign::Center)
                        .with_height(Px(132.)),
                ]
            },
        },
        "layout" => Recipe {
            fields: &[
                Flag("Stack", false),
                Range("Gap", 0, 12, 28),
                Range("Padding", 0, 16, 28),
                Range("Radius", 0, 8, 24),
            ],
            rust: r#"use bbui_style::{Rgba};
let controls = [WidgetNode::button("Add"), WidgetNode::button("Reset")];
let background = Rgba(0.1,0.2,0.3,1.);
let group = if {Stack} { WidgetNode::column(controls) } else { WidgetNode::row(controls) };
group.with_gap({Gap}.).with_padding(UiEdges::all({Padding}.)).with_rect_fill(background, {Radius}.)"#,
            preview: |opts, s, c, _, _| {
                let mut items = Vec::new();

                let buttons = [
                    c.button("Add 1", "increment", true),
                    c.button("Reset", "reset", false),
                    text(s.count().to_string(), 18., c.fg),
                ];
                let group = if opts.yes("Stack") {
                    N::column(buttons)
                } else {
                    row(buttons)
                };
                items.push(
                    group
                        .with_gap(opts.f("Gap"))
                        .with_padding(UiEdges::all(opts.f("Padding")))
                        .with_width(Fill(1.))
                        .with_style(view::style(c.fg, c.bg, 15., opts.f("Radius"))),
                );

                items
            },
        },
        "buttons" => Recipe {
            fields: &[
                Range("Increment", 1, 1, 20),
                Input("Label", "Add"),
                Range("Height", 30, 36, 60),
                Range("Text size", 12, 14, 20),
                Range("Radius", 0, 6, 24),
                Flag("Primary", true),
                Flag("Enabled", true),
                Flag("Show reset", true),
            ],
            rust: r#"let mut count = 0;
let button = WidgetNode::button(format!("{} {}", {Label}, {Increment}))
    .with_height(UiLength::Px({Height}.0))
    .text_size({Text size}.0)
    .property(UiStyleProperty::CornerRadius, UiStyleValue::Scalar({Radius}.0))
    .with_enabled({Enabled});
let button = if {Primary} { button.primary() } else { button.surface() };
let show_reset = {Show reset};
count += {Increment};"#,
            preview: |opts, s, c, _, _| {
                let mut items = Vec::new();

                let primary = opts.yes("Primary");
                let action = c
                    .button(
                        &format!("{} {}", opts.text("Label"), opts.n("Increment")),
                        "increment",
                        primary,
                    )
                    .with_style(view::style(
                        if primary { c.accent } else { c.fg },
                        if primary { c.selected } else { c.line },
                        opts.f("Text size"),
                        opts.f("Radius"),
                    ))
                    .with_enabled(opts.yes("Enabled"))
                    .with_height(Px(opts.f("Height")));
                let mut buttons = vec![action];
                if opts.yes("Show reset") {
                    buttons.push(
                        c.button("Reset", "reset", false)
                            .with_style(view::style(c.fg, c.line, 14., 6.)),
                    );
                }
                buttons.push(text(s.count().to_string(), 20., c.accent));
                items.push(row(buttons).with_height(Px(opts.f("Height").max(42.))));

                items
            },
        },
        "ornament" => Recipe {
            fields: &[
                Range("Density", 2, 6, 10),
                Choice(
                    "Palette",
                    &[
                        "Original", "Plum", "Linen", "Lagoon", "Ember", "Iris", "Moss",
                    ],
                ),
                Range("Seed", 1, 42, 999),
                Range("Flowers %", 0, 42, 100),
                Range("Branching %", 0, 55, 100),
                Range("Curvature %", 0, 70, 100),
                Range("Stroke ×100", 25, 100, 600),
                Range("Hue °", 0, 0, 360),
                Range("Growth %", 0, 100, 100),
                Range("Duration ms", 300, 2700, 8000),
                Choice(
                    "Stage",
                    &["Finished", "Seeds", "Cells", "Branches", "Placement"],
                ),
                Flag("Pointer", true),
                Choice(
                    "Design",
                    &[
                        "Verdant",
                        "Gilded",
                        "Porcelain",
                        "Nocturne",
                        "Circuit",
                        "Illuminated",
                    ],
                ),
            ],
            rust: r#"use std::time::{Duration};
use bbui_ornament::*;
let mut ornament = Ornament::default();
let elapsed = 1_f32;
ornament.design = Design::{Design};
ornament.density = {Density}.0;
ornament.palette = Palette::{Palette};
ornament.seed = {Seed};
ornament.flowers = {Flowers %}.0 / 100.;
ornament.branching = {Branching %}.0 / 100.;
ornament.curvature = {Curvature %}.0 / 100.;
ornament.stroke = {Stroke ×100}.0 / 100.;
ornament.hue = {Hue °}.0 / 360.;
ornament.stage = Stage::{Stage};
ornament.growth = (elapsed * 1000. / {Duration ms}.0).min(1.) * {Growth %}.0 / 100.;
if !{Pointer} { ornament.pointer = None; }"#,
            preview: |opts, s, c, inner, id| {
                let mut items = Vec::new();
                let w = inner + 28.;
                items.push(art(s, id, (inner * 0.72).min(580.)));
                let choices = [
                    "Gilded",
                    "Porcelain",
                    "Verdant",
                    "Nocturne",
                    "Circuit",
                    "Illuminated",
                ];
                for chunk in choices.chunks(if w < 640. { 2 } else { 3 }) {
                    items.push(
                        row(chunk.iter().map(|v| {
                            c.button(v, &format!("design:{v}"), opts.text("Design") == *v)
                                .with_width(Fill(1.))
                        }))
                        .with_height(Px(36.)),
                    );
                }
                items.push(c.button("Replay growth", "replay", true));

                items
            },
        },
        "eva" => Recipe {
            fields: &[
                Range("Cell radius", 4, 15, 64),
                Choice("Mode", &["Spread", "Operation", "Breach", "Lattice"]),
                Choice("Preset", &["Original", "Modern", "Mono"]),
                Range("Progress %", 0, 42, 100),
                Range("Line ×10", 3, 12, 80),
                Range("Bloom %", 0, 0, 100),
                Flag("Animate", true),
                Range("Speed %", 10, 100, 300),
                Flag("Interactive", true),
                Flag("Frame", true),
                Flag("Label", true),
                Choice("Bands", &["Both", "Top", "Bottom", "None"]),
                Input("Eyebrow", "EVA  /  FIELD MONITOR"),
                Input("Title", "PROPAGATION"),
                Input("Subtitle", ""),
            ],
            rust: r#"use bbui_eva::{EvaTheme, EvaPreset};
let kind = bbui_style::ThemeKind::Dark;
use bbui_eva::hex_field::*;
let elapsed = 1_f32;
let mut field = EvaHexField::new(EvaTheme::new(EvaPreset::{Preset}, kind));
field.mode = HexFieldMode::{Mode};
field.cell_radius = {Cell radius}.0;
field.progress = {Progress %}.0 / 100.;
field.line_width = {Line ×10}.0 / 10.;
field.bloom_strength = {Bloom %}.0 / 100.;
if {Animate} {
    field.animation_seconds = elapsed * {Speed %}.0 / 100.;
    field.progress = (field.progress + 0.23 * (field.animation_seconds * 0.8).sin()).clamp(0., 1.);
}
field.interactive = {Interactive};
field.frame = {Frame};
field.label = {Label};
field.bands = HexFieldBands::{Bands};
let caption = |s: &str, limit| (!s.is_empty()).then(|| s.chars().take(limit).collect::<String>());
field.eyebrow = caption({Eyebrow}, 28);
field.title = caption({Title}, 24);
field.subtitle = caption({Subtitle}, 16);"#,
            preview: |opts, _, c, inner, _| {
                let mut items = Vec::new();

                let preset = match opts.text("Preset") {
                    "Modern" => EvaPreset::Modern,
                    "Mono" => EvaPreset::Mono,
                    _ => EvaPreset::Original,
                };
                let mut field = EvaHexField::new(EvaTheme::new(preset, c.kind));
                field.mode = match opts.text("Mode") {
                    "Operation" => HexFieldMode::Operation,
                    "Breach" => HexFieldMode::Breach,
                    "Lattice" => HexFieldMode::Lattice,
                    _ => HexFieldMode::Spread,
                };
                field.bands = match opts.text("Bands") {
                    "Top" => HexFieldBands::Top,
                    "Bottom" => HexFieldBands::Bottom,
                    "None" => HexFieldBands::None,
                    _ => HexFieldBands::Both,
                };
                let caption = |name: &str, max: usize| {
                    (!opts.text(name).is_empty())
                        .then(|| opts.text(name).chars().take(max).collect())
                };
                field.title = caption("Title", 24);
                field.eyebrow = caption("Eyebrow", 28);
                field.subtitle = caption("Subtitle", 16);
                field.frame = opts.yes("Frame");
                field.label = opts.yes("Label");
                field.interactive = opts.yes("Interactive");
                field.progress = opts.f("Progress %") / 100.;
                field.cell_radius = opts.f("Cell radius");
                field.line_width = opts.f("Line ×10") / 10.;
                field.bloom_strength = opts.f("Bloom %") / 100.;
                items.push(
                    field
                        .view()
                        .with_key("field")
                        .with_height(Px((inner * 0.56).clamp(270., 440.)))
                        .with_width(Fill(1.)),
                );

                items
            },
        },
        "lcars" => Recipe {
            fields: &[
                Range("Scans per tap", 1, 1, 10),
                Input("Readout", "SCIENCE"),
                Input("Action", "SCAN"),
                Choice("Color", &["upper", "lower", "accent"]),
                Range("Rail", 50, 98, 125),
                Range("Turn", 80, 104, 160),
                Range("Bar", 7, 12, 20),
                Range("Gap", 0, 3, 6),
            ],
            rust: r#"use bbui_lcars::*;
let mut theme = LcarsTheme::default();
let mut scans = 0;
theme.geometry = LcarsGeometry::new({Rail}., {Turn}., {Bar}., {Gap}.).ok_or("Invalid geometry")?;
let color = theme.palette.{Color};
let label = theme.label_in(TextRole::Readout, {Readout}, theme.highlight);
let scan = theme.pill_button({Action}, color);
scans += {Scans per tap};"#,
            preview: |opts, s, _, _, _| {
                let mut items = Vec::new();

                let t = LcarsTheme {
                    geometry: bbui_lcars::LcarsGeometry::new(
                        opts.f("Rail"),
                        opts.f("Turn"),
                        opts.f("Bar"),
                        opts.f("Gap"),
                    )
                    .unwrap_or_default(),
                    ..default()
                };
                let a = match opts.text("Color") {
                    "lower" => t.palette.lower,
                    "accent" => t.palette.accent,
                    _ => t.palette.upper,
                };
                let b = t.highlight;
                let header = N::row([
                    t.elbow(Corner::TopLeft, a),
                    N::column([
                        t.rail([(a, Fill(1.)), (b, Px(42.))]),
                        t.label_in(bbui_lcars::TextRole::Readout, opts.text("Readout"), b),
                    ])
                    .with_gap(18.)
                    .with_width(Fill(1.)),
                ])
                .with_height(Px(opts.f("Turn")));
                let keys = t.button_bank([
                    t.pill_button(opts.text("Action"), a)
                        .with_key("increment")
                        .with_width(Fill(1.)),
                    t.pill_button("RESET", b)
                        .with_key("reset")
                        .with_width(Fill(1.)),
                ]);
                items.push(
                    box_of(
                        [
                            header,
                            keys,
                            t.label_in(
                                bbui_lcars::TextRole::Status,
                                format!("SCANS    {:03}", s.count()),
                                b,
                            ),
                        ],
                        t.palette.background,
                        12.,
                    )
                    .with_theme_scope(t.scope()),
                );

                items
            },
        },
        "inputs" => Recipe {
            fields: &[
                Range("Notes height", 72, 112, 240),
                Input("Placeholder", "Type something"),
                Input("Initial text", ""),
                Input("Notes", "A native multiline text field."),
                Range("Field height", 32, 40, 64),
                Range("Text size", 12, 16, 22),
                Flag("Enabled", true),
            ],
            rust: r#"let input = WidgetNode::text_field_with_placeholder({Placeholder}, {Initial text})
    .with_height(UiLength::Px({Field height}.0))
    .text_size({Text size}.0).with_enabled({Enabled});
let notes = WidgetNode::text_area("Notes", {Notes})
    .with_height(UiLength::Px({Notes height}.0))
    .text_size({Text size}.0).with_enabled({Enabled});"#,
            preview: |opts, _, _, _, _| {
                vec![
                    N::text_field_with_placeholder(
                        opts.text("Placeholder"),
                        opts.text("Initial text"),
                    )
                    .text_size(opts.f("Text size"))
                    .with_enabled(opts.yes("Enabled"))
                    .with_width(Fill(1.))
                    .with_height(Px(opts.f("Field height"))),
                    N::text_area("Notes", opts.text("Notes"))
                        .text_size(opts.f("Text size"))
                        .with_enabled(opts.yes("Enabled"))
                        .with_height(Px(opts.f("Notes height")))
                        .with_width(Fill(1.)),
                ]
            },
        },
        "selection" => Recipe {
            fields: &[
                Range("Tab width", 140, 164, 240),
                Flag("Notifications", true),
                Flag("Auto save", false),
                Choice("View", &["List", "Grid"]),
                Choice("Variant", &["Pill", "Outline", "Underline"]),
                Flag("Animate", true),
                Flag("Enabled", true),
            ],
            rust: r#"use bbui::widgets::{ChoiceTabsVariant};
let switch = WidgetNode::switch("Notifications", {Notifications});
let checkbox = WidgetNode::checkbox("Auto save", {Auto save});
let tabs = ChoiceTabs::new(["List","Grid"], usize::from("{View}" == "Grid"))
    .with_variant(ChoiceTabsVariant::{Variant})
    .with_animated_selection({Animate});
WidgetNode::choice_tabs(tabs).with_width(UiLength::Px({Tab width}.0)).with_enabled({Enabled})"#,
            preview: |opts, _, c, inner, _| {
                let mut items = Vec::new();

                let entries = [
                    row([
                        N::switch("", opts.yes("Notifications"))
                            .with_enabled(opts.yes("Enabled"))
                            .with_accessible_name("Notifications")
                            .with_width(Px(48.)),
                        text("Notifications", 15., c.fg),
                    ])
                    .with_width(Px(168.))
                    .with_height(Px(36.)),
                    N::checkbox("Auto save", opts.yes("Auto save"))
                        .with_enabled(opts.yes("Enabled"))
                        .with_width(Px(124.)),
                    N::choice_tabs(
                        ChoiceTabs::new(["List", "Grid"], opts.n("View") as usize)
                            .with_variant(match opts.text("Variant") {
                                "Outline" => ChoiceTabsVariant::Outline,
                                "Underline" => ChoiceTabsVariant::Underline,
                                _ => ChoiceTabsVariant::Pill,
                            })
                            .with_animated_selection(opts.yes("Animate")),
                    )
                    .with_enabled(opts.yes("Enabled"))
                    .with_width(Px(opts.f("Tab width").min(inner))),
                ];
                items.push(if inner > 320. + opts.f("Tab width") {
                    row(entries).with_height(Px(44.))
                } else {
                    N::column(entries).with_gap(10.)
                });

                items
            },
        },
        "sliders" | "shortcuts" => Recipe {
            fields: &[
                Range("Step (%)", 1, 1, 25),
                Input("Label", "Opacity"),
                Range("Initial %", 0, 65, 100),
                Range("Min %", -100, 0, 0),
                Range("Max %", 100, 100, 200),
                Range("Columns", 1, 3, 8),
                Flag("Filled", false),
                Flag("Enabled", true),
            ],
            rust: r#"let slider = WidgetNode::slider_range({Label}, {Initial %}.0/100., {Min %}.0/100., {Max %}.0/100., {Step (%)}.0/100.)
    .with_enabled({Enabled});
let slider = if {Filled} { slider.with_role("filled-slider") } else { slider };
let columns = WidgetNode::stepper("Columns", {Columns}., 1., 8., 1.);"#,
            preview: |opts, s, c, _, id| {
                let mut items = Vec::new();

                if id == "shortcuts" {
                    items.push(text(
                        if s.learn.pending {
                            "G   ·   Waiting for a second G"
                        } else if s.learn.coarse {
                            "G G   ·   Step 10%"
                        } else {
                            "G G   ·   Use the configured step"
                        },
                        16.,
                        c.accent,
                    ));
                }
                items.push(
                    {
                        let slider = N::slider_range(
                            opts.text("Label"),
                            f64::from(opts.n("Initial %")) / 100.,
                            f64::from(opts.n("Min %")) / 100.,
                            f64::from(opts.n("Max %")) / 100.,
                            if id == "shortcuts" && s.learn.coarse {
                                0.1
                            } else {
                                f64::from(opts.n("Step (%)")) / 100.
                            },
                        );
                        let slider = if id == "shortcuts" {
                            let g = Stroke::plain(UiKeyCode::Character('g'));
                            slider.with_component(KeyContext::new("opacity").bind([g, g], "step"))
                        } else {
                            slider
                        };
                        if opts.yes("Filled") {
                            slider.with_role("filled-slider")
                        } else {
                            slider
                        }
                    }
                    .with_enabled(opts.yes("Enabled"))
                    .with_width(Fill(1.))
                    .with_height(Px(44.)),
                );
                items.push(
                    row([
                        text("Columns", 15., c.fg).with_width(Px(86.)),
                        N::stepper("Columns", f64::from(opts.n("Columns")), 1., 8., 1.)
                            .with_enabled(opts.yes("Enabled"))
                            .with_width(Fill(1.)),
                    ])
                    .with_height(Px(36.)),
                );

                items
            },
        },
        "exact-numbers" => Recipe {
            fields: &[
                Range("Offset", -99, 1, 99),
                Input("Label", "Integer"),
                Range("Exponent", 0, 53, 62),
                Flag("Unsigned", false),
                Flag("Enabled", true),
            ],
            rust: r#"let n = (1_i64 << {Exponent}) + {Offset};
let field = if {Unsigned} { WidgetNode::exact_u64({Label}, n.unsigned_abs()) }
    else { WidgetNode::exact_i64({Label}, n) };
field.with_enabled({Enabled})"#,
            preview: |opts, _, _, _, _| {
                let mut items = Vec::new();

                let num = (1_i64 << opts.n("Exponent")) + i64::from(opts.n("Offset"));
                let input = if opts.yes("Unsigned") {
                    N::exact_u64(opts.text("Label"), num.unsigned_abs())
                } else {
                    N::exact_i64(opts.text("Label"), num)
                };
                items.push(
                    input
                        .with_enabled(opts.yes("Enabled"))
                        .with_width(Fill(1.))
                        .with_height(Px(36.)),
                );

                items
            },
        },
        "colors" => Recipe {
            fields: &[
                Range("Stop (%)", 5, 50, 95),
                Choice("Interpolation", &["Linear", "Constant", "Smooth"]),
                Range("Red %", 0, 16, 100),
                Range("Green %", 0, 75, 100),
                Range("Blue %", 0, 69, 100),
                Range("Alpha %", 0, 100, 100),
                Flag("Match wheel", false),
                Flag("Show wheel", true),
            ],
            rust: r#"use bbui::widgets::Interpolation;
use bbui_style::{Rgba};
let mut ramp = ColorRamp::default();
let color = Rgba({Red %}.0/100., {Green %}.0/100., {Blue %}.0/100., {Alpha %}.0/100.);
ramp.interpolation = Interpolation::{Interpolation};
ramp.add_stop({Stop (%)}.0 / 100., color);
let wheel = {Show wheel}.then(|| WidgetNode::hsv_color("Color",
    if {Match wheel} { color } else { Rgba(1.,0.,0.,1.) }));"#,
            preview: |opts, _, _, inner, _| {
                let mut items = Vec::new();

                let mut ramp = ColorRamp::default();
                let color = bbui_style::Rgba(
                    opts.f("Red %") / 100.,
                    opts.f("Green %") / 100.,
                    opts.f("Blue %") / 100.,
                    opts.f("Alpha %") / 100.,
                );
                ramp.interpolation = interpolation(opts);
                ramp.add_stop(opts.f("Stop (%)") / 100., color);
                items.push(
                    N::color_ramp("Gradient", ramp)
                        .with_width(Fill(1.))
                        .with_height(Px(200.))
                        .text_size(13.),
                );
                if opts.yes("Show wheel") {
                    items.push(
                        N::hsv_color(
                            "Color",
                            if opts.yes("Match wheel") {
                                color
                            } else {
                                bbui_style::Rgba(1., 0., 0., 1.)
                            },
                        )
                        .with_width(Fill(1.))
                        .with_height(Px(if inner < 432. { 376. } else { 244. }))
                        .text_size(13.),
                    );
                }

                items
            },
        },
        "collections" => Recipe {
            fields: &[
                Range("Row height", 24, 32, 54),
                Range("Layer width", 85, 145, 220),
                Range("Index width", 65, 110, 160),
                Flag("Multi-select", false),
                Flag("Expanded", true),
                Flag("Tree enabled", true),
            ],
            rust: r#"use bevy::prelude::{default};
use bbui::widgets::{TableColumn, DataTable, TreeNode};
let mut table = DataTable::default();
table.row_height = {Row height};
table.columns = vec![TableColumn::new("Layer", {Layer width}.), TableColumn::new("Index", {Index width}.)];
table.multi_select = {Multi-select};
let root = TreeNode { id:1, parent:None, children:vec![], value:"Scene".into(), expanded:{Expanded}, enabled:true };
let tree = WidgetNode::tree("Scene", TreeModel { nodes:vec![root], ..default() });
tree.with_enabled({Tree enabled})"#,
            preview: |opts, _, _, _, _| {
                let mut items = Vec::new();

                let rows = ["Sky", "Ocean", "Forest", "Stone"]
                    .iter()
                    .enumerate()
                    .map(|(i, n)| TableRow {
                        id: i as u64 + 1,
                        cells: vec![n.to_string(), format!("0{}", i + 1)],
                    })
                    .collect();
                items.push(
                    N::data_table(
                        "Layers",
                        DataTable {
                            columns: vec![
                                TableColumn::new("Layer", opts.f("Layer width")),
                                TableColumn::new("Index", opts.f("Index width")),
                            ],
                            rows,
                            row_height: opts.n("Row height") as u32,
                            multi_select: opts.yes("Multi-select"),
                            ..default()
                        },
                    )
                    .with_height(Px(5. * opts.f("Row height") + 22.))
                    .with_width(Fill(1.)),
                );
                let nodes = ["Scene", "Camera", "Light"]
                    .iter()
                    .enumerate()
                    .map(|(i, v)| TreeNode {
                        id: i as u64 + 1,
                        parent: (i != 0).then_some(1),
                        children: if i == 0 { vec![2, 3] } else { vec![] },
                        value: v.to_string(),
                        expanded: opts.yes("Expanded"),
                        enabled: true,
                    })
                    .collect();
                items.push(
                    N::tree("Scene", TreeModel { nodes, ..default() })
                        .with_enabled(opts.yes("Tree enabled"))
                        .with_height(Px(120.))
                        .with_width(Fill(1.)),
                );

                items
            },
        },
        "modal-dialog" => Recipe {
            fields: &[
                Range("Actions", 1, 2, 3),
                Input("Title", "Save changes?"),
                Input("Message", "Try Tab to move focus or Escape to dismiss."),
                Input("Confirm", "Save"),
                Flag("Escape", true),
                Flag("Full screen", false),
            ],
            rust: r#"let mut actions = vec![ModalAction::new("save","Save"),ModalAction::new("cancel","Cancel")];
actions[0] = ModalAction::new("save", {Confirm});
actions.truncate({Actions});
let dialog = ModalDialog::new({Title}, {Message}, actions).with_escape_dismissal({Escape});
let dialog = if {Full screen} { dialog.full_screen() } else { dialog };"#,
            preview: |_, _, c, _, _| vec![c.button("Open dialog", "dialog", true)],
        },
        "toasts" => Recipe {
            fields: &[
                Range("Seconds", 1, 4, 12),
                Choice("Severity", &["Success", "Info", "Warning", "Error"]),
                Input("Title", "Export"),
                Input("Message", "Preview saved"),
                Flag("Persistent", false),
            ],
            rust: r#"use std::time::{Duration};
let mut toasts = ToastCenter::default();
let window = bevy::prelude::Entity::PLACEHOLDER;
let lifetime = if {Persistent} { ToastLifetime::Persistent }
    else { ToastLifetime::For(Duration::from_secs({Seconds})) };
toasts.post(window, ToastSeverity::{Severity}, Some({Title}.into()), {Message}, lifetime);"#,
            preview: |_, s, c, _, _| {
                vec![
                    c.button("Show notification", "notify", true),
                    s.toasts.view(s.window),
                ]
            },
        },
        "commands" => Recipe {
            fields: &[
                Range("Destinations", 2, 3, 6),
                Input("Label", "Navigate to"),
                Flag("Uppercase", true),
                Flag("Reverse", false),
                Flag("Enabled", true),
            ],
            rust: r#"use bbui::widgets::{MenuEntry};
let mut destinations = ["Home","Edit","View","Help"];
if {Reverse} { destinations.reverse(); }
let entries = destinations.into_iter().take({Destinations}).map(|id| MenuEntry::command(id, if {Uppercase} { id.to_uppercase() } else { id.to_owned() }));
WidgetNode::menu({Label}, entries).with_enabled({Enabled})"#,
            preview: |opts, _, _, _, _| {
                let mut items = Vec::new();

                use bbui::widgets::MenuEntry;
                let mut destinations = ["ornament", "lcars", "eva", "buttons", "colors", "curves"];
                if opts.yes("Reverse") {
                    destinations.reverse();
                }
                items.push(
                    N::menu(
                        opts.text("Label"),
                        destinations
                            .into_iter()
                            .take(opts.n("Destinations") as usize)
                            .map(|id| {
                                MenuEntry::command(
                                    id,
                                    if opts.yes("Uppercase") {
                                        id.to_uppercase()
                                    } else {
                                        id.to_owned()
                                    },
                                )
                            }),
                    )
                    .with_enabled(opts.yes("Enabled")),
                );

                items
            },
        },
        "effects" => Recipe {
            fields: &[
                Range("Text size", 18, 36, 60),
                Input("Text", "Chromatic"),
                Range("Cycle (s)", 1, 3, 12),
                Range("Tracking", 0, 0, 5),
                Flag("Animate", true),
                Flag("Reverse", false),
            ],
            rust: r#"use bbui::widgets::{UiTextEffects};
use bbui_style::{Rgba};
let mut colors = [Rgba(1.,0.,0.,1.), Rgba(0.,1.,1.,1.), Rgba(1.,1.,1.,1.), Rgba(1.,0.,0.,1.)];
if {Reverse} { colors.reverse(); }
let mut effect = UiTextEffects::gradient(colors);
if {Animate} { effect = effect.with_cycle({Cycle (s)}.); }
WidgetNode::label({Text}).text_size({Text size}.).with_letter_spacing({Tracking}.).with_text_effects(effect)"#,
            preview: |opts, s, c, _, _| {
                let mut items = Vec::new();

                let mut colors = [c.accent, c.fg, c.muted, c.accent];
                if opts.yes("Reverse") {
                    colors.reverse();
                }
                let mut effect = bbui::widgets::UiTextEffects::gradient(colors);
                if !s.reduced && opts.yes("Animate") {
                    effect = effect.with_cycle(opts.f("Cycle (s)"));
                }
                items.push(
                    text(opts.text("Text"), opts.f("Text size"), c.fg)
                        .with_letter_spacing(opts.f("Tracking"))
                        .with_text_effects(effect)
                        .with_width(Fill(1.)),
                );

                items
            },
        },
        "motion" | "invalidation" => Recipe {
            fields: if id == "motion" {
                &MOTION
            } else {
                &INVALIDATION
            },
            rust: PROGRESS,
            preview: |opts, s, c, inner, id| {
                let mut items = Vec::new();

                if id == "motion" {
                    items.push(learn::tracks(s, c, inner));
                } else {
                    items.push(c.button("Advance fill", "paint-change", true));
                    let [layout, paint, hit] = s.learn.changes;
                    items.push(view::prose(format!("Last update   ·   layout +{layout}   ·   paint +{paint}   ·   hit test +{hit}"),c.muted));
                }
                let mut style = if opts.yes("Gradient") {
                    ProgressStyle::gradient([c.accent, c.fg])
                } else {
                    ProgressStyle::solid(c.accent)
                };
                if opts.n("Segments") > 0 {
                    style = style.with_segments(opts.n("Segments") as usize);
                }
                if opts.n("Ticks") > 0 {
                    style = style.with_ticks(opts.n("Ticks") as usize);
                }
                let bar = if opts.yes("Indeterminate") {
                    N::indeterminate_progress()
                } else {
                    N::progress(if id == "invalidation" {
                        ((opts.n("Progress %") as u32 + s.learn.steps * 10) % 101) as f32 / 100.
                    } else {
                        opts.f("Progress %") / 100.
                    })
                };
                items.push(
                    bar.with_progress_style(style)
                        .with_width(Fill(1.))
                        .with_height(Px(opts.f("Bar height"))),
                );

                items
            },
        },
        "assistant" => Recipe {
            fields: &[
                Range("Chat height", 430, 510, 740),
                Range("Reply radius", 0, 16, 28),
                Range("User radius", 0, 14, 28),
                Range("Border", 0, 1, 4),
                Input(
                    "Reply",
                    "Received locally. This example uses a **recorded reply** and sends nothing to a server.",
                ),
            ],
            rust: r#"use bbui::widgets::assistant::*;
let mut appearance = AssistantAppearance::default();
let mut chat = ConversationView::new(ConversationSnapshot { thread_id: ThreadId(1), sequence: 0, messages: vec![] });
appearance.assistant.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar({Reply radius}.));
appearance.user.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar({User radius}.));
appearance.assistant.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar({Border}.));
chat.set_appearance(appearance);
let reply = {Reply};
let root = chat.widget_tree(&GeneratedCatalog::default()).root;
root.with_height(UiLength::Px({Chat height}.0))"#,
            preview: |opts, s, c, _, _| {
                vec![
                    view::prose(
                        "Offline conversation. Send a message for a local sample reply.",
                        c.muted,
                    ),
                    s.chat
                        .widget_tree(&chat::GeneratedCatalog::default())
                        .root
                        .with_height(Px(opts.f("Chat height"))),
                ]
            },
        },
        "ansi" => Recipe {
            fields: &[
                Input("Text", "BUILD COMPLETE"),
                Range("Foreground", 30, 36, 37),
                Range("Background", 40, 40, 47),
                Flag("Bold", true),
                Range("Font size", 10, 15, 19),
                Range("Leading", 1, 4, 10),
                Range("Rows", 2, 3, 8),
                Range("Columns", 18, 36, 72),
            ],
            rust: r#"use bbui::terminal::{Terminal, TerminalView, CellMetrics};
let mut term = Terminal::new({Columns}, {Rows}).map_err(|e| format!("{e:?}"))?;
let weight = if {Bold} { 1 } else { 22 };
term.feed(format!("\x1b[{weight};{Foreground};{Background}m {} \x1b[0m\r\nNormal text", {Text}).as_bytes());
TerminalView::new(term, CellMetrics { width:{Font size}. * 0.57, height:{Font size}. + {Leading}. }, {Font size}.)"#,
            preview: |opts, _, _, _, id| {
                vec![
                    N::column([])
                        .with_key(session_key(id))
                        .with_height(Px((opts.f("Font size") + opts.f("Leading"))
                            * opts.f("Rows")
                            + 16.))
                        .with_width(Fill(1.)),
                ]
            },
        },
        "log" => Recipe {
            fields: &[
                Input("Task", "Rendering"),
                Range("Lines", 2, 18, 80),
                Range("Warning every", 2, 5, 10),
                Range("Rows", 3, 6, 14),
                Range("Columns", 20, 42, 90),
                Range("Font size", 10, 13, 18),
                Range("Leading", 1, 4, 10),
            ],
            rust: r#"use bbui::terminal::{Terminal, TerminalView, CellMetrics};
let mut term = Terminal::new({Columns}, {Rows}).map_err(|e| format!("{e:?}"))?;
for i in 1..={Lines} {
    let flag = if i % {Warning every} == 0 { "\x1b[33mWARN" } else { "\x1b[32m OK " };
    term.feed(format!("{flag}\x1b[0m {} {i:02}\r\n", {Task}).as_bytes());
}
TerminalView::new(term, CellMetrics { width:{Font size}. * 0.57, height:{Font size}. + {Leading}. }, {Font size}.)"#,
            preview: |opts, _, _, _, id| {
                vec![
                    N::column([])
                        .with_key(session_key(id))
                        .with_height(Px((opts.f("Font size") + opts.f("Leading"))
                            * opts.f("Rows")
                            + 16.))
                        .with_width(Fill(1.)),
                ]
            },
        },
        "stages" => Recipe {
            fields: &[
                Choice(
                    "Stage",
                    &["Branches", "Seeds", "Cells", "Placement", "Finished"],
                ),
                Range("Seed", 1, 125, 999),
                Range("Density", 2, 5, 10),
                Range("Branching %", 0, 70, 100),
                Range("Curvature %", 0, 64, 100),
                Range("Growth %", 0, 100, 100),
            ],
            rust: r#"use bevy::prelude::{default};
use bbui_ornament::*;
Ornament { stage:Stage::{Stage}, design:Design::Verdant, palette:Palette::Plum, seed:{Seed}, density:{Density}., branching:{Branching %}. / 100., curvature:{Curvature %}. / 100., growth:{Growth %}. / 100., ..default() }"#,
            preview: |_, s, _, inner, id| vec![art(s, id, (inner * 0.65).min(420.))],
        },
        "circuit" => Recipe {
            fields: &[
                Choice(
                    "Palette",
                    &["Lagoon", "Ember", "Moss", "Iris", "Plum", "Original"],
                ),
                Range("Seed", 1, 208, 999),
                Range("Density", 2, 7, 10),
                Range("Stroke ×100", 25, 120, 600),
                Range("Hue °", 0, 0, 360),
                Range("Growth %", 0, 85, 100),
                Range("Flowers %", 0, 34, 100),
            ],
            rust: r#"use bevy::prelude::{default};
use bbui_ornament::*;
Ornament { design:Design::Circuit, palette:Palette::{Palette}, seed:{Seed}, density:{Density}., stroke:{Stroke ×100}. / 100., hue:{Hue °}. / 360., growth:{Growth %}. / 100., flowers:{Flowers %}. / 100., ..default() }"#,
            preview: |_, s, _, inner, id| vec![art(s, id, (inner * 0.65).min(420.))],
        },
        "terminal" => Recipe {
            fields: &[
                Range("Font size", 10, 14, 19),
                Range("Rows", 5, 7, 16),
                Range("Columns", 24, 60, 100),
                Range("Leading", 1, 5, 12),
                Input("Command", "cargo check"),
                Flag("Color", true),
            ],
            rust: r#"use bbui::terminal::{Terminal, TerminalView, CellMetrics};
let mut term = Terminal::new({Columns}, {Rows}).map_err(|e| format!("{e:?}"))?;
let (green, reset) = if {Color} { ("\x1b[32m", "\x1b[0m") } else { ("", "") };
term.feed(format!("$ {}\r\n{green}Checking{reset} bbui", {Command}).as_bytes());
TerminalView::new(term, CellMetrics { width: {Font size}. * 0.57, height: {Font size}. + {Leading}. }, {Font size}.)"#,
            preview: |opts, _, _, _, id| {
                vec![
                    N::column([])
                        .with_key(session_key(id))
                        .with_height(Px((opts.f("Font size") + opts.f("Leading"))
                            * opts.f("Rows")
                            + 16.))
                        .with_width(Fill(1.)),
                ]
            },
        },
        "node-graph" => Recipe {
            fields: &[
                Range("Zoom (%)", 60, 100, 120),
                Range("Pan X", -80, 0, 80),
                Range("Pan Y", -80, 0, 80),
                Input("Source", "Noise"),
                Input("Target", "Ramp"),
                Flag("Connected", true),
                Range("Height", 260, 350, 550),
            ],
            rust: r#"use bbui::widgets::{NodeSocket, SocketType, NodeCategory};
let mut graph = NodeGraph::default();
graph.zoom = {Zoom (%)}.0/100.;
graph.pan = [{Pan X}., {Pan Y}.];
let a = graph.add_node_with_category({Source}, [20.,40.], vec![NodeSocket::output("Value", SocketType::Float)], NodeCategory::Texture);
let b = graph.add_node_with_category({Target}, [250.,100.], vec![NodeSocket::input("Factor", SocketType::Float)], NodeCategory::Color);
if {Connected} { graph.create_link(a, 0, b, 0).map_err(|e| format!("{e:?}"))?; }
WidgetNode::node_graph("Shader graph", graph).with_height(UiLength::Px({Height}.))"#,
            preview: |opts, _, _, inner, _| {
                let mut items = Vec::new();
                let w = inner + 28.;
                let mut g = NodeGraph::default();
                g.zoom = opts.f("Zoom (%)") / 100.;
                g.pan = [opts.f("Pan X"), opts.f("Pan Y")];
                let a = g.add_node_with_category(
                    opts.text("Source"),
                    [20., 40.],
                    vec![NodeSocket::output("Value", SocketType::Float)],
                    NodeCategory::Texture,
                );
                let b = g.add_node_with_category(
                    opts.text("Target"),
                    if w > 480. { [250., 100.] } else { [48., 160.] },
                    vec![NodeSocket::input("Factor", SocketType::Float)],
                    NodeCategory::Color,
                );
                if opts.yes("Connected") {
                    let _ = g.create_link(a, 0, b, 0);
                }
                items.push(
                    N::node_graph("Shader graph", g)
                        .with_height(Px(opts.f("Height")))
                        .with_width(Fill(1.)),
                );

                items
            },
        },
        "curves" => Recipe {
            fields: &[
                Range("Midpoint (%)", 0, 65, 100),
                Range("Position %", 5, 50, 95),
                Choice("Interpolation", &["Linear", "Constant", "Smooth"]),
                Range("Zoom %", 50, 100, 200),
                Range("Pan X", -50, 0, 50),
                Range("Pan Y", -50, 0, 50),
                Input("Label", "Envelope"),
            ],
            rust: r#"use bbui::widgets::Interpolation;
let mut curve = CurveEditor::default();
curve.add_point({Position %}.0/100., {Midpoint (%)}.0/100.);
curve.interpolation = Interpolation::{Interpolation};
curve.zoom = {Zoom %}.0/100.;
curve.pan = [{Pan X}.0/100., {Pan Y}.0/100.];
WidgetNode::curve_editor({Label}, curve)"#,
            preview: |opts, _, _, inner, _| {
                let mut items = Vec::new();

                let mut curve = CurveEditor::default();
                curve.add_point(opts.f("Position %") / 100., opts.f("Midpoint (%)") / 100.);
                curve.interpolation = interpolation(opts);
                curve.zoom = opts.f("Zoom %") / 100.;
                curve.pan = [opts.f("Pan X") / 100., opts.f("Pan Y") / 100.];
                items.push(
                    N::curve_editor(opts.text("Label"), curve)
                        .with_height(Px((inner * 0.58).clamp(245., 360.)))
                        .with_width(Fill(1.)),
                );

                items
            },
        },
        "foundations" | "performance" => Recipe {
            fields: &[
                Range("List height", 150, 285, 480),
                Range("Meter", 0, 12, 20),
                Range("Spacing", 0, 1, 5),
                Range("Padding", 0, 2, 5),
                Range("Detail every", 1, 3, 10),
                Input("Prefix", "Entry"),
            ],
            rust: r#"let meter = WidgetNode::progress({Meter}. / 20.);
let i = 0_usize;
let title = format!("{} {:05}", {Prefix}, i + 1);
let detail = i.is_multiple_of({Detail every});
let row = WidgetNode::column([WidgetNode::label(title), meter]).with_gap({Spacing}.).with_padding(UiEdges::all({Padding}.));
let list = WidgetNode::scroll([row]);
list.with_height(UiLength::Px({List height}.))"#,
            preview: |opts, s, c, _, id| {
                let mut items = Vec::new();

                if id == "performance" {
                    let range = s.list.visible();
                    items.push(text(
                        format!("{} records   /   {} mounted", s.list.len(), s.learn.mounted),
                        18.,
                        c.accent,
                    ));
                    items.push(view::prose(
                        format!(
                            "Window {}–{}   ·   {:.1} ms per frame",
                            range.start + 1,
                            range.end,
                            s.learn.frame_ms
                        ),
                        c.muted,
                    ));
                }
                items.push(
                    N::element(Signal(opts.n("Meter") as u32))
                        .with_key("signal")
                        .with_width(Fill(1.)),
                );
                items.push(
                {
 let (pad,gap,detail,prefix)=(opts.n("Padding") as u16,opts.n("Spacing") as u16,opts.n("Detail every") as usize,opts.text("Prefix").to_owned());
 s.list.view(move |&i| {
                    let mut row = vec![N::label(format!("{prefix} {:05}", i + 1)).bold()];
                    if i.is_multiple_of(detail) {
                        row.push(N::wrapped_label("This entry adds a second line. Resize the window to remeasure the visible rows.").muted().text_sm());
                    }
                    N::column(row).p(pad).gap(gap).with_component(learn::MountedRow)
                })}
                    .with_key("demo-list")
                    .with_height(Px(opts.f("List height"))),
            );

                items
            },
        },
        "selection-identity" => Recipe {
            fields: &[
                Range("Row padding", 6, 14, 22),
                Range("Text size", 12, 17, 22),
                Range("Key width", 80, 115, 180),
                Flag("Highlight", true),
            ],
            rust: r#"let label = WidgetNode::label("Key");
let body = WidgetNode::label("Body");
let key = label.with_width(UiLength::Px({Key width}.));
let body = body.text_size({Text size}.);
let highlight = {Highlight};
WidgetNode::row([key, body]).with_padding(UiEdges::all({Row padding}.))"#,
            preview: |opts, s, c, inner, _| {
                let mut items = Vec::new();
                let w = inner + 28.;
                items.extend(s.anchors.view(c, w, opts));
                items
            },
        },
        "live-layout" => Recipe {
            fields: &[
                Range("Local font", 12, 15, 28),
                Range("Viewport %", 5, 36, 85),
                Range("Em", 3, 16, 34),
                Range("Rem", 3, 18, 34),
                Range("Timeout ms", 250, 1200, 4000),
            ],
            rust: r#"use std::time::{Duration};
let sample = WidgetNode::label("Preview");
let context = KeyContext::new("editor");
let widths = [UiUnits::vw({Viewport %}.), UiUnits::em({Em}.), UiUnits::rem({Rem}.)];
let sample = sample.text_size({Local font}.);
context.with_timeout(Duration::from_millis({Timeout ms}))"#,
            preview: |opts, s, c, inner, _| {
                let mut items = Vec::new();
                let w = inner + 28.;
                let size = if s.scale_up {
                    opts.f("Local font") * 1.6
                } else {
                    opts.f("Local font")
                };
                items.push(text("Relative widths", 18., c.fg).bold());
                for (caption, length, tint) in [
                    (
                        format!("{} vw", opts.n("Viewport %")),
                        UiUnits::vw(opts.f("Viewport %")),
                        c.accent,
                    ),
                    (
                        format!("{} em", opts.n("Em")),
                        UiUnits::em(opts.f("Em")),
                        bbui_style::Rgba(0.52, 0.65, 1., 1.),
                    ),
                    (
                        format!("{} rem", opts.n("Rem")),
                        UiUnits::rem(opts.f("Rem")),
                        bbui_style::Rgba(0.92, 0.62, 0.39, 1.),
                    ),
                ] {
                    let bar = box_of([], tint, 0.)
                        .text_size(size)
                        .with_height(Px(16.))
                        .clamp_width(0., length, (w - 132.).max(1.));
                    items.push(row([text(caption, 15., c.fg).with_width(Px(72.)), bar]));
                }
                items.push(text("Select across styles", 18., c.fg).bold());
                let g = Stroke::plain(UiKeyCode::Character('g'));
                let sample = concat!(
                    "From **bold type** to *italics*, then `inline code` and ~~deleted words~~.\n\n",
                    "Select across paragraphs, including **café** and **β**."
                );
                let context = KeyContext::new("live-layout")
                    .with_timeout(std::time::Duration::from_millis(opts.n("Timeout ms") as u64))
                    .bind([g, g], "scale");
                items.push(
                    Markdown::new(sample)
                        .view(inner)
                        .with_height(Px(if w < 500. { 162. } else { 92. }))
                        .with_key("live-selection")
                        .with_component(context),
                );
                items.push(text("Keyboard shortcut", 18., c.fg).bold());
                items.push(view::prose(
                format!("Focus the text above and press G twice within {} seconds to change the local font size.", opts.f("Timeout ms")/1000.),
                c.muted,
            ));
                let state = if s.waiting {
                    "G    ›    Waiting for the second G…"
                } else if s.timed_out {
                    "Time expired    ·    Press G to try again"
                } else if s.scale_up {
                    "G  G    ·    Local font enlarged"
                } else {
                    "Ready    ·    Press G twice"
                };
                items.push(box_of([text(state, 15., c.accent)], c.bg, 12.).with_width(Fill(1.)));

                items
            },
        },
        "selection-surface" => Recipe {
            fields: &[
                Range("Text size", 12, 16, 26),
                Input(
                    "Markdown",
                    "**BBUI** keeps the original text available for [selection](live-layout.md) and copying.",
                ),
                Flag("Accent", false),
                Flag("Hide title", false),
                Flag("Anchors", false),
            ],
            rust: r#"use bbui_style::{Rgba};
let accent = Rgba(0.3, 0.9, 0.8, 1.);
let mut markdown = Markdown::new({Markdown});
markdown.size = {Text size}.;
markdown.foreground = {Accent}.then_some(accent);
markdown.hide_title = {Hide title};
markdown.anchors = {Anchors};"#,
            preview: |opts, _, c, inner, _| {
                let mut items = Vec::new();

                let mut markdown = Markdown::new(opts.text("Markdown"));
                markdown.foreground = opts.yes("Accent").then_some(c.accent);
                markdown.hide_title = opts.yes("Hide title");
                markdown.anchors = opts.yes("Anchors");
                markdown.size = opts.f("Text size");
                items.push(markdown.view(inner));

                items
            },
        },
        "chrome" => Recipe {
            fields: &[
                Range("Bar height", 40, 48, 84),
                Input("Title", "BBUI editor"),
                Input("Menu", "Go to"),
                Range("Gap", 0, 6, 20),
                Range("Inset", 0, 10, 24),
                Range("Vertical", 0, 6, 9),
            ],
            rust: r#"let mut appearance = DesktopChromeAppearance::default();
let registry = bbui::widgets::CommandRegistry::default();
appearance.height = {Bar height}.;
appearance.menu_label = {Menu}.into();
appearance.gap = {Gap}.;
appearance.padding = UiEdges::horizontal_vertical({Inset}., {Vertical}.);
appearance.show_window_controls = false;
DesktopChrome::new({Title}).view_with(&registry, &appearance)"#,
            preview: |opts, _, _, _, _| {
                let mut items = Vec::new();

                let mut registry = bbui::widgets::CommandRegistry::default();
                for id in ["buttons", "inputs", "sliders"] {
                    let _ = registry.register(bbui::widgets::Command::new(id, id.to_uppercase()));
                }
                let appearance = DesktopChromeAppearance {
                    height: opts.f("Bar height"),
                    menu_label: opts.text("Menu").into(),
                    gap: opts.f("Gap"),
                    padding: UiEdges::horizontal_vertical(opts.f("Inset"), opts.f("Vertical")),
                    show_window_controls: false,
                    ..default()
                };
                items
                    .push(DesktopChrome::new(opts.text("Title")).view_with(&registry, &appearance));

                items
            },
        },
        "workspace" => Recipe {
            fields: &[
                Range("Pane height", 160, 248, 440),
                Choice("Active", &["scene", "layers"]),
                Flag("Reorder", true),
                Flag("Movable", true),
                Flag("Allow drops", true),
                Flag("Single tab", true),
            ],
            rust: r#"let mut group = TabGroup::new("editor", vec!["scene".into(),"layers".into()]);
let host = WidgetNode::column([]);
group.active = Some("{Active}".into());
group.options.reorderable = {Reorder};
group.options.movable = {Movable};
group.options.accepts_drops = {Allow drops};
group.options.show_single_tab = {Single tab};
host.with_height(UiLength::Px({Pane height}.))"#,
            preview: |opts, _, _, _, _| {
                vec![
                    N::column([])
                        .with_key("workspace-demo")
                        .with_width(Fill(1.))
                        .with_height(Px(opts.f("Pane height"))),
                ]
            },
        },
        "theme" => Recipe {
            fields: &[
                Range("Corner radius", 0, 8, 24),
                Range("Text size", 12, 16, 24),
                Range("Height", 38, 54, 80),
                Input("Accent hex", "79e5cf"),
                Input("Label", "Add one"),
                Flag("Enabled", true),
            ],
            rust: r#"let mut theme = Theme::default();
theme.corner_radius = {Corner radius}.;
let accent = u32::from_str_radix({Accent hex}.trim_start_matches('#'), 16)?;
WidgetNode::button({Label}).text_size({Text size}.).with_height(UiLength::Px({Height}.)).with_enabled({Enabled})"#,
            preview: |opts, s, c, _, _| {
                let mut items = Vec::new();

                let mut theme = c.theme();
                theme.corner_radius = opts.f("Corner radius");
                theme.accent = opts.accent();
                items.push(text("Project settings", 18., c.fg).bold());
                items.push(
                    N::text_field_with_placeholder("Project name", "Garden")
                        .with_height(Px(38.))
                        .with_width(Fill(1.)),
                );
                items.push(N::switch("Notifications", true));
                items.push(
                    N::column([
                        c.button(opts.text("Label"), "increment", true)
                            .with_enabled(opts.yes("Enabled"))
                            .with_height(Px(opts.f("Height")))
                            .with_style(view::style(
                                {
                                    let bbui_style::Rgba(r, g, b, _) = opts.accent();
                                    if r * 0.3 + g * 0.59 + b * 0.11 > 0.53 {
                                        view::rgb(0x101820)
                                    } else {
                                        view::rgb(0xffffff)
                                    }
                                },
                                opts.accent(),
                                opts.f("Text size"),
                                opts.f("Corner radius"),
                            )),
                        view::prose(format!("Count   {}", s.count()), c.fg),
                    ])
                    .with_gap(10.),
                );
                let children = std::mem::take(&mut items);
                items.push(
                    N::column(children)
                        .with_gap(12.)
                        .with_width(Fill(1.))
                        .with_theme_scope(bbui_style::UiThemeScope::new(theme)),
                );

                items
            },
        },
        "accessibility" => Recipe {
            fields: &[
                Range("Target height", 32, 44, 80),
                Input("Label", "Activate"),
                Input("Name", "Increment activation count"),
                Flag("Enabled", true),
                Range("Text size", 12, 14, 24),
            ],
            rust: r#"WidgetNode::button({Label}).with_accessible_name({Name})
    .with_enabled({Enabled}).text_size({Text size}.)
    .with_height(UiLength::Px({Target height}.))"#,
            preview: |opts, s, c, _, _| {
                let mut items = Vec::new();

                items.push(
                    N::text_field_with_placeholder("Name", "")
                        .with_key("demo-name")
                        .with_accessible_name("Name")
                        .with_height(Px(38.)),
                );
                items.push(N::checkbox("Notify", true).with_key("demo-check"));
                items.push(
                    c.button(opts.text("Label"), "increment", true)
                        .with_enabled(opts.yes("Enabled"))
                        .text_size(opts.f("Text size"))
                        .with_height(Px(opts.f("Target height")))
                        .with_accessible_name(opts.text("Name")),
                );
                items.push(view::prose(
                    format!(
                        "Focus   ·   {}     Activations   ·   {}",
                        s.learn.focus,
                        s.count()
                    ),
                    c.muted,
                ));

                items
            },
        },
        "world-space" => Recipe {
            fields: &[
                Range("Panel width", 180, 240, 260),
                Range("Height", 100, 120, 240),
                Range("Yaw", -65, 25, 65),
                Input("Action", "Activate"),
                Flag("Enabled", true),
            ],
            rust: r#"use bevy::prelude::{Quat, UVec2};
let resolution = UVec2::new({Panel width}, {Height});
let action = WidgetNode::button({Action}).with_enabled({Enabled});
let rotation = Quat::from_rotation_y(({Yaw}_f32).to_radians());"#,
            preview: |opts, s, c, _, _| {
                vec![
                    N::element(learn::Surface::new(opts, s.count()))
                        .with_key("world-panel")
                        .with_width(Fill(1.))
                        .with_height(Px(260.)),
                    view::prose(
                        "Click the projected grid to activate it. Adjust Yaw to turn it.",
                        c.muted,
                    ),
                ]
            },
        },
        "architecture" | "widget-packages" => Recipe {
            fields: &[
                Range("Spacing", 0, 10, 32),
                Input("Title", "Widget tree"),
                Input("Action", "Dispatch event"),
                Range("Padding", 0, 0, 24),
                Flag("Enabled", true),
                Flag("Show events", true),
            ],
            rust: r#"let title = WidgetNode::label({Title});
let action = WidgetNode::button({Action}).with_enabled({Enabled});
let show_events = {Show events};
WidgetNode::column([title, action]).with_gap({Spacing}.).with_padding(UiEdges::all({Padding}.))"#,
            preview: |opts, s, c, _, id| {
                let mut items = Vec::new();

                if id == "widget-packages" {
                    items.push(
                        N::element(Signal(1 + (s.count() % 20) as u32))
                            .with_key("signal")
                            .with_width(Fill(1.)),
                    );
                } else {
                    let stages = ["Input", "Event", "State", "Paint"];
                    let active = if s.reduced {
                        3
                    } else {
                        (s.learn.phase * 3.) as usize
                    };
                    items.push(row(stages.iter().enumerate().map(|(i, name)| {
                        text(*name, 14., if i == active { c.bg } else { c.fg })
                            .with_style(view::style(
                                if i == active { c.bg } else { c.fg },
                                if i == active { c.accent } else { c.line },
                                14.,
                                4.,
                            ))
                            .with_padding(UiEdges::all(6.))
                            .with_width(Fill(1.))
                    })));
                }
                let mut children = vec![
                    view::prose(opts.text("Title"), c.muted),
                    c.button(opts.text("Action"), "increment", true)
                        .with_enabled(opts.yes("Enabled")),
                ];
                if opts.yes("Show events") {
                    children.push(view::prose(
                        format!("Events received   {}", s.count()),
                        c.accent,
                    ));
                }
                items.push(
                    N::column(children)
                        .with_gap(opts.f("Spacing"))
                        .with_padding(UiEdges::all(opts.f("Padding"))),
                );

                items
            },
        },
        "split" => Recipe {
            fields: &[
                Range("Left share", 1, 1, 5),
                Range("Right share", 1, 3, 5),
                Range("Gap", 0, 10, 28),
                Range("Height", 42, 74, 160),
            ],
            rust: r#"let left = WidgetNode::label("Left");
let right = WidgetNode::label("Right");
WidgetNode::row([
    left.with_width(UiLength::Fill({Left share}.)),
    right.with_width(UiLength::Fill({Right share}.)),
]).with_gap({Gap}.).with_height(UiLength::Px({Height}.))"#,
            preview: |o, _, c, _, _| {
                let node =
                    {
                        N::row(["Left share", "Right share"].into_iter().enumerate().map(
                            |(i, k)| {
                                box_of(
                                    [text(format!("×{}", o.n(k)), 16., c.fg)],
                                    if i == 0 { c.selected } else { c.line },
                                    8.,
                                )
                                .with_width(Fill(o.f(k)))
                                .with_height(Fill(1.))
                            },
                        ))
                        .with_gap(o.f("Gap"))
                        .with_height(Px(o.f("Height")))
                    };
                vec![node.with_width(Fill(1.))]
            },
        },
        "stack" => Recipe {
            fields: &[
                Range("Breakpoint", 180, 460, 820),
                Range("Gap", 0, 10, 24),
                Range("Items", 2, 3, 4),
                Input("Label", "Track"),
            ],
            rust: r#"let width = 640.;
let cells = (1..={Items}).map(|i| WidgetNode::label(format!("{} {i}", {Label})).with_width(UiLength::Fill(1.)));
let group = if width < {Breakpoint}. { WidgetNode::column(cells) } else { WidgetNode::row(cells) };
group.with_gap({Gap}.)"#,
            preview: |o, _, c, w, _| {
                let node = {
                    let cells = (1..=o.n("Items")).map(|i| {
                        box_of(
                            [text(format!("{} {i}", o.text("Label")), 14., c.fg)],
                            c.selected,
                            9.,
                        )
                        .with_width(Fill(1.))
                    });
                    let stack = w < o.f("Breakpoint");
                    let group = if stack {
                        N::column(cells)
                    } else {
                        N::row(cells)
                    };
                    N::column([
                        text(
                            format!("{w:.0} px   ·   {}", if stack { "column" } else { "row" }),
                            14.,
                            c.muted,
                        ),
                        group.with_gap(o.f("Gap")).with_width(Fill(1.)),
                    ])
                    .with_gap(10.)
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "meter" => Recipe {
            fields: &[
                Range("Complete %", 0, 65, 100),
                Range("Segments", 2, 12, 36),
                Range("Height", 8, 26, 60),
                Flag("Gradient", true),
                Flag("Show value", true),
            ],
            rust: r#"use bbui::widgets::{ProgressStyle};
use bbui_style::{Rgba};
let accent = Rgba(0.3, 0.9, 0.8, 1.);
let text = Rgba(1.,1.,1.,1.);
let style = if {Gradient} { ProgressStyle::gradient([accent, text]) } else { ProgressStyle::solid(accent) };
let bar = WidgetNode::progress({Complete %}. / 100.)
    .with_progress_style(style.with_segments({Segments}))
    .with_height(UiLength::Px({Height}.));
let caption = {Show value}.then(|| WidgetNode::label(format!("{}% complete", {Complete %})));"#,
            preview: |o, _, c, _, _| {
                let node = {
                    let style = if o.yes("Gradient") {
                        ProgressStyle::gradient([c.accent, c.fg])
                    } else {
                        ProgressStyle::solid(c.accent)
                    };
                    let mut items = vec![];
                    if o.yes("Show value") {
                        items.push(text(format!("{}% complete", o.n("Complete %")), 16., c.fg));
                    }
                    items.push(
                        N::progress(o.f("Complete %") / 100.)
                            .with_progress_style(style.with_segments(o.n("Segments") as usize))
                            .with_width(Fill(1.))
                            .with_height(Px(o.f("Height"))),
                    );
                    N::column(items).with_gap(9.)
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "action" => Recipe {
            fields: &[
                Input("Label", "Pin item"),
                Input("Active label", "Unpin item"),
                Flag("Enabled", true),
                Range("Height", 32, 42, 64),
                Flag("Start pinned", false),
            ],
            rust: r#"let toggled = false;
let pinned = {Start pinned} ^ toggled;
WidgetNode::button(if pinned { {Active label} } else { {Label} })
    .with_key("pin").with_enabled({Enabled})
    .with_height(UiLength::Px({Height}.))"#,
            preview: |o, s, c, _, _| {
                let node = {
                    let on = o.yes("Start pinned") ^ s.learn.pinned.contains(s.current());
                    row([
                        c.button(o.text(if on { "Active label" } else { "Label" }), "pin", on)
                            .with_enabled(o.yes("Enabled"))
                            .with_height(Px(o.f("Height"))),
                        text(if on { "Pinned" } else { "Not pinned" }, 14., c.muted),
                    ])
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "hint" => Recipe {
            fields: &[
                Input("Symbol", "★"),
                Input("Accessible name", "Favorite"),
                Input("Hint", "Add to favorites"),
                Range("Size", 32, 44, 72),
                Flag("Enabled", true),
            ],
            rust: r#"let star = WidgetNode::icon_button({Symbol}, {Accessible name})
    .with_key("favorite").with_enabled({Enabled})
    .with_width(UiLength::Px({Size}.)).with_height(UiLength::Px({Size}.));
WidgetNode::tooltip({Hint}, star)"#,
            preview: |o, s, c, _, _| {
                let node = {
                    let size = Px(o.f("Size"));
                    let on = s.learn.favorites.contains(s.current());
                    let star = N::icon_button(o.text("Symbol"), o.text("Accessible name"))
                        .with_key("favorite")
                        .with_enabled(o.yes("Enabled"))
                        .with_width(size)
                        .with_height(size);
                    row([
                        N::tooltip(o.text("Hint"), star),
                        text(
                            if on { "Saved" } else { "Save for later" },
                            15.,
                            if on { c.accent } else { c.fg },
                        ),
                    ])
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "quantity" => Recipe {
            fields: &[
                Input("Label", "Copies"),
                Range("Initial", 0, 4, 10),
                Range("Limit", 10, 24, 100),
                Range("Step", 1, 2, 5),
                Flag("Enabled", true),
            ],
            rust: r#"WidgetNode::stepper({Label}, {Initial}., 0., {Limit}., {Step}.)
    .with_enabled({Enabled})"#,
            preview: |o, _, c, _, _| {
                let node = {
                    row([
                        text(o.text("Label"), 15., c.fg),
                        N::stepper(
                            o.text("Label"),
                            o.f("Initial").into(),
                            0.,
                            o.f("Limit").into(),
                            o.f("Step").into(),
                        )
                        .with_width(Fill(1.))
                        .with_enabled(o.yes("Enabled")),
                    ])
                    .with_height(Px(40.))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "interval" => Recipe {
            fields: &[
                Input("Label", "Band"),
                Range("Low", 0, 20, 45),
                Range("High", 55, 75, 100),
                Range("Step", 1, 1, 5),
                Flag("Read only", false),
                Flag("Enabled", true),
            ],
            rust: r#"let mut band = RangeSlider::new([{Low}., {High}.], 0., 100., {Step}.)?.with_label({Label});
band.read_only = {Read only};
band.enabled = {Enabled};
WidgetNode::widget(band)"#,
            preview: |o, _, c, _, _| {
                let node = {
                    let Ok(mut band) = RangeSlider::new(
                        [o.f("Low").into(), o.f("High").into()],
                        0.,
                        100.,
                        o.f("Step").into(),
                    ) else {
                        return vec![text("Invalid interval", 14., c.fg)];
                    };
                    band.read_only = o.yes("Read only");
                    band.enabled = o.yes("Enabled");
                    N::widget(band.with_label(o.text("Label"))).with_height(Px(44.))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "decimal" => Recipe {
            fields: &[
                Input("Label", "Exposure"),
                Range("Tenths", -20, 5, 20),
                Range("Step ×100", 1, 5, 50),
                Flag("Enabled", true),
            ],
            rust: r#"WidgetNode::number({Label}, {Tenths}. / 10., -2., 2., {Step ×100}. / 100.)
    .with_enabled({Enabled})"#,
            preview: |o, _, _, _, _| {
                let node = {
                    N::number(
                        o.text("Label"),
                        o.n("Tenths") as f64 / 10.,
                        -2.,
                        2.,
                        o.n("Step ×100") as f64 / 100.,
                    )
                    .with_enabled(o.yes("Enabled"))
                    .with_height(Px(40.))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "combo" => Recipe {
            fields: &[
                Input("Placeholder", "Find a target"),
                Input("First item", "Desktop"),
                Input("Second item", "Mobile"),
                Input("Third item", "Web"),
                Flag("Multiple", true),
                Flag("Enabled", true),
            ],
            rust: r#"let targets = Combobox::new([{First item}, {Second item}, {Third item}])
    .with_placeholder({Placeholder});
let targets = if {Multiple} { targets.multiple() } else { targets };
WidgetNode::combobox(targets).with_enabled({Enabled})"#,
            preview: |o, _, _, _, _| {
                let node = {
                    let combo = Combobox::new([
                        o.text("First item"),
                        o.text("Second item"),
                        o.text("Third item"),
                    ])
                    .with_placeholder(o.text("Placeholder"));
                    N::combobox(if o.yes("Multiple") {
                        combo.multiple()
                    } else {
                        combo
                    })
                    .with_enabled(o.yes("Enabled"))
                    .with_height(Px(40.))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "radio" => Recipe {
            fields: &[
                Input("Label", "Quality"),
                Input("First", "Draft"),
                Input("Second", "Final"),
                Range("Selected", 0, 0, 1),
                Flag("Enabled", true),
            ],
            rust: r#"WidgetNode::radio_group({Label}, RadioGroup::new([{First}, {Second}], Some({Selected}))).with_enabled({Enabled})"#,
            preview: |o, _, _, _, _| {
                let node = {
                    N::radio_group(
                        o.text("Label"),
                        RadioGroup::new(
                            [o.text("First"), o.text("Second")],
                            Some(o.n("Selected") as usize),
                        ),
                    )
                    .with_enabled(o.yes("Enabled"))
                    .with_height(Px(72.))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "tabs" => Recipe {
            fields: &[
                Input("First", "Preview"),
                Input("Second", "Source"),
                Choice("Style", &["Underline", "Pill", "Outline"]),
                Flag("Animate", true),
                Flag("Enabled", true),
                Range("Selected", 0, 0, 1),
            ],
            rust: r#"use bbui::widgets::{ChoiceTabsVariant};
WidgetNode::choice_tabs(ChoiceTabs::new([{First}, {Second}], {Selected})
    .with_variant(ChoiceTabsVariant::{Style})
    .with_animated_selection({Animate})).with_enabled({Enabled})"#,
            preview: |o, _, _, _, _| {
                let node = {
                    N::choice_tabs(
                        ChoiceTabs::new(
                            [o.text("First"), o.text("Second")],
                            o.n("Selected") as usize,
                        )
                        .with_variant(match o.text("Style") {
                            "Pill" => ChoiceTabsVariant::Pill,
                            "Outline" => ChoiceTabsVariant::Outline,
                            _ => ChoiceTabsVariant::Underline,
                        })
                        .with_animated_selection(o.yes("Animate")),
                    )
                    .with_enabled(o.yes("Enabled"))
                    .with_height(Px(42.))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "records" => Recipe {
            fields: &[
                Input("Prefix", "Layer"),
                Range("Rows", 3, 120, 1000),
                Range("Row height", 24, 34, 64),
                Range("Viewport", 100, 185, 360),
                Flag("Multi-select", true),
                Flag("Reverse", false),
            ],
            rust: r#"use bevy::prelude::{default};
let items = (1..={Rows}).map(|i| {
    let id = if {Reverse} { {Rows} + 1 - i } else { i };
    ListItem { id, value: format!("{} {id:03}", {Prefix}), enabled: true }
}).collect();
WidgetNode::list("Records", ListModel {
    items, row_height: {Row height}., multi_select: {Multi-select}, ..default()
}).with_height(UiLength::Px({Viewport}.))"#,
            preview: |o, _, _, _, _| {
                let node = {
                    let rows = o.n("Rows") as u64;
                    let items = (1..=rows)
                        .map(|i| {
                            let id = if o.yes("Reverse") { rows + 1 - i } else { i };
                            ListItem {
                                id,
                                value: format!("{} {id:03}", o.text("Prefix")),
                                enabled: true,
                            }
                        })
                        .collect();
                    N::list(
                        "Records",
                        ListModel {
                            items,
                            row_height: o.f("Row height"),
                            multi_select: o.yes("Multi-select"),
                            ..default()
                        },
                    )
                    .with_height(Px(o.f("Viewport")))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "typography" => Recipe {
            fields: &[
                Input("Text", "Small changes make a difference."),
                Range("Size", 12, 24, 42),
                Range("Tracking", 0, 1, 6),
                Flag("Bold", true),
                Flag("Accent", false),
            ],
            rust: r#"use bbui_style::{Rgba};
let accent = Rgba(0.3, 0.9, 0.8, 1.);
let foreground = Rgba(1.,1.,1.,1.);
let label = WidgetNode::wrapped_label({Text}).text_size({Size}.).with_letter_spacing({Tracking}.)
    .property(UiStyleProperty::Foreground, UiStyleValue::Color(if {Accent} { accent } else { foreground }));
if {Bold} { label.bold() } else { label }"#,
            preview: |o, _, c, _, _| {
                let node = {
                    let label = view::prose(
                        o.text("Text"),
                        if o.yes("Accent") { c.accent } else { c.fg },
                    )
                    .text_size(o.f("Size"))
                    .with_letter_spacing(o.f("Tracking"));
                    if o.yes("Bold") { label.bold() } else { label }
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "notice" => Recipe {
            fields: &[
                Input("Title", "Changes saved"),
                Input("Message", "Your work is available offline."),
                Range("Padding", 6, 14, 28),
                Range("Gap", 2, 6, 18),
                Flag("Highlight", true),
            ],
            rust: r#"use bbui_style::{Rgba};
let selected = Rgba(0.,0.4,0.3,1.);
let surface = Rgba(0.1,0.1,0.1,1.);
Card { padding: {Padding}., ..Card::new(if {Highlight} { selected } else { surface }) }
    .view([WidgetNode::label({Title}).bold(), WidgetNode::wrapped_label({Message})])
    .with_gap({Gap}.)"#,
            preview: |o, _, c, _, _| {
                let node = {
                    box_of(
                        [
                            text(o.text("Title"), 16., c.fg).bold(),
                            view::prose(o.text("Message"), c.fg),
                        ],
                        if o.yes("Highlight") { c.selected } else { c.bg },
                        o.f("Padding"),
                    )
                    .with_gap(o.f("Gap"))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "snippet" => Recipe {
            fields: &[
                Choice("Language", &["rust", "toml", "json", "sh"]),
                Input("Source", "let name = \"Garden\";"),
                Range("Padding", 0, 6, 24),
            ],
            rust: r#"CodeBlock::new("{Language}", {Source}).responsive()
    .with_padding(UiEdges::all({Padding}.))"#,
            preview: |o, _, _, _, _| {
                let node = {
                    CodeBlock::new(o.text("Language"), o.text("Source"))
                        .responsive()
                        .with_padding(UiEdges::all(o.f("Padding")))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "popover" => Recipe {
            fields: &[
                Input("Label", "Open lesson"),
                Input("First", "Text inputs"),
                Input("Second", "Selection"),
                Flag("Enabled", true),
            ],
            rust: r#"use bbui::widgets::{MenuEntry};
WidgetNode::popover({Label}, [
    MenuEntry::command("inputs", {First}),
    MenuEntry::command("selection", {Second}),
]).with_enabled({Enabled})"#,
            preview: |o, _, _, _, _| {
                let node = {
                    N::popover(
                        o.text("Label"),
                        [
                            MenuEntry::command("inputs", o.text("First")),
                            MenuEntry::command("selection", o.text("Second")),
                        ],
                    )
                    .with_height(Px(40.))
                    .with_enabled(o.yes("Enabled"))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "sample" => Recipe {
            fields: &[
                Range("Time %", 0, 40, 100),
                Range("Peak %", 0, 84, 100),
                Range("End %", 0, 35, 100),
                Choice("Interpolation", &["Smooth", "Linear", "Constant"]),
            ],
            rust: r#"use bbui::widgets::Interpolation;
let mut curve = CurveEditor::default();
curve.add_point(0.30, {Peak %}. / 100.);
curve.add_point(0.75, {End %}. / 100.);
curve.interpolation = Interpolation::{Interpolation};
let value = curve.evaluate({Time %}. / 100.);
WidgetNode::progress(value)"#,
            preview: |o, _, c, _, _| {
                let node = {
                    let mut curve = CurveEditor::default();
                    curve.add_point(0.30, o.f("Peak %") / 100.);
                    curve.add_point(0.75, o.f("End %") / 100.);
                    curve.interpolation = examples::interpolation(o);
                    let v = curve.evaluate(o.f("Time %") / 100.);
                    let graph = N::row((0..32).map(|i| {
                        let y = curve.evaluate(i as f32 / 31.).clamp(0., 1.);
                        let color = if i == (o.f("Time %") * 0.31).round() as i32 {
                            c.fg
                        } else {
                            c.accent
                        };
                        N::column([
                            N::column([]).with_height(Px(88. * (1. - y))),
                            box_of([], color, 0.)
                                .with_width(Fill(1.))
                                .with_height(Px(2. + 88. * y)),
                        ])
                        .with_width(Fill(1.))
                    }))
                    .with_gap(2.)
                    .with_height(Px(90.))
                    .with_width(Fill(1.));
                    N::column([
                        graph,
                        text(
                            format!("t = {:.2}    ·    output {v:.2}", o.f("Time %") / 100.),
                            15.,
                            c.fg,
                        ),
                        N::progress(v).with_height(Px(12.)).with_width(Fill(1.)),
                    ])
                    .with_gap(12.)
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "swatches" => Recipe {
            fields: &[
                Range("Red", 0, 83, 255),
                Range("Green", 0, 210, 255),
                Range("Blue", 0, 192, 255),
                Range("Steps", 3, 9, 18),
                Choice("Interpolation", &["Linear", "Smooth", "Constant"]),
            ],
            rust: r#"use bbui::widgets::Interpolation;
use bbui_style::{Rgba};
let mut ramp = ColorRamp::default();
ramp.add_stop(0.5, Rgba({Red}. / 255., {Green}. / 255., {Blue}. / 255., 1.));
ramp.interpolation = Interpolation::{Interpolation};
let swatches = (0..{Steps}).map(|i| ramp.sample(i as f32 / ({Steps}. - 1.)));"#,
            preview: |o, _, c, _, _| {
                let node = {
                    let mut ramp = ColorRamp::default();
                    ramp.add_stop(
                        0.5,
                        bbui_style::Rgba(
                            o.f("Red") / 255.,
                            o.f("Green") / 255.,
                            o.f("Blue") / 255.,
                            1.,
                        ),
                    );
                    ramp.interpolation = examples::interpolation(o);
                    let strip = N::row((0..o.n("Steps")).map(|i| {
                        box_of([], ramp.sample(i as f32 / (o.f("Steps") - 1.)), 0.)
                            .with_height(Px(62.))
                            .with_width(Fill(1.))
                    }))
                    .with_gap(3.)
                    .with_width(Fill(1.));
                    N::column([
                        strip,
                        text(
                            format!(
                                "Midpoint    #{:02X}{:02X}{:02X}",
                                o.n("Red"),
                                o.n("Green"),
                                o.n("Blue")
                            ),
                            15.,
                            c.fg,
                        ),
                    ])
                    .with_gap(10.)
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "resolution" => Recipe {
            fields: &[
                Range("Width", 120, 320, 640),
                Range("Height", 80, 180, 360),
                Range("Scale %", 30, 75, 100),
                Range("Columns", 2, 8, 18),
            ],
            rust: r#"use bevy::prelude::{UVec2};
let resolution = UVec2::new({Width}, {Height});
let scale = {Scale %}. / 100.;
let cell_width = {Width}. / {Columns}.;
let aspect = resolution.x as f32 / resolution.y as f32;"#,
            preview: |o, _, c, w, _| {
                let node = {
                    let [x, y] = [o.f("Width"), o.f("Height")];
                    let scale = (w / x).min(210. / y) * o.f("Scale %") / 100.;
                    let bars = N::row((0..o.n("Columns")).map(|i| {
                        box_of([], if i % 2 == 0 { c.selected } else { c.line }, 0.)
                            .with_width(Fill(1.))
                            .with_height(Fill(1.))
                    }))
                    .with_width(Px(x * scale))
                    .with_height(Px(y * scale));
                    N::column([
                        bars,
                        text(
                            format!(
                                "{x} × {y}    ·    {:.2} : 1    ·    {:.1} px per cell",
                                x / y,
                                x / o.f("Columns")
                            ),
                            14.,
                            c.fg,
                        ),
                    ])
                    .with_gap(12.)
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "keycap" => Recipe {
            fields: &[
                Choice("Key", &["K", "P", "F", "D"]),
                Input("Label", "Run action"),
                Range("Target height", 34, 46, 74),
                Flag("Enabled", true),
            ],
            rust: r#"let key = Stroke::plain(UiKeyCode::Character('{Key}'.to_ascii_lowercase()));
WidgetNode::button({Label}).with_height(UiLength::Px({Target height}.))
    .with_enabled({Enabled})
    .with_component(KeyContext::new("practice").bind([key], "run"))"#,
            preview: |o, s, c, _, _| {
                let node = {
                    let letter = o.text("Key").chars().next().unwrap_or('K');
                    let key = Stroke::plain(UiKeyCode::Character(letter.to_ascii_lowercase()));
                    let btn = c
                        .button(o.text("Label"), "key-action", true)
                        .with_enabled(o.yes("Enabled"))
                        .with_height(Px(o.f("Target height")))
                        .with_component(KeyContext::new("practice").bind([key], "run"));
                    row([
                        btn,
                        text(
                            format!(
                                "{}    ·    {} runs",
                                letter,
                                s.learn.key_runs.get(s.current()).copied().unwrap_or(0)
                            ),
                            15.,
                            c.fg,
                        ),
                    ])
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "fanout" => Recipe {
            fields: &[
                Input("Source", "Albedo"),
                Choice("Type", &["Color", "Float", "Vector3"]),
                Flag("First link", true),
                Flag("Second link", true),
                Range("Zoom %", 40, 72, 95),
            ],
            rust: r#"use bbui::widgets::{NodeSocket, SocketType, NodeCategory};
let mut graph = NodeGraph::default();
graph.zoom = {Zoom %}. / 100.;
let kind = SocketType::{Type};
let source = graph.add_node_with_category({Source}, [12.,100.],
    vec![NodeSocket::output("Out",kind.clone())],NodeCategory::Texture);
for (i, linked) in [{First link}, {Second link}].into_iter().enumerate() {
    let target = graph.add_node_with_category(["Base","Detail"][i], [230.,20.+160.*i as f32],
        vec![NodeSocket::input("In",kind.clone())],NodeCategory::Color);
    if linked { let _ = graph.create_link(source,0,target,0); }
}
WidgetNode::node_graph("Branches", graph)"#,
            preview: |o, _, _, _, _| {
                let node = {
                    let mut graph = NodeGraph::default();
                    graph.zoom = o.f("Zoom %") / 100.;
                    let kind = match o.text("Type") {
                        "Float" => SocketType::Float,
                        "Vector3" => SocketType::Vector3,
                        _ => SocketType::Color,
                    };
                    let source = graph.add_node_with_category(
                        o.text("Source"),
                        [12., 100.],
                        vec![NodeSocket::output("Out", kind.clone())],
                        NodeCategory::Texture,
                    );
                    for (i, k) in ["First link", "Second link"].iter().enumerate() {
                        let target = graph.add_node_with_category(
                            ["Base", "Detail"][i],
                            [230., 20. + 160. * i as f32],
                            vec![NodeSocket::input("In", kind.clone())],
                            NodeCategory::Color,
                        );
                        if o.yes(k) {
                            let _ = graph.create_link(source, 0, target, 0);
                        }
                    }
                    N::node_graph("Branches", graph).with_height(Px(315.))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "signed" => Recipe {
            fields: &[
                Range("Offset", 0, 20, 500),
                Flag("Negative", true),
                Input("Label", "Signed ID"),
                Flag("Enabled", true),
            ],
            rust: r#"let value = if {Negative} { i64::MIN + {Offset} } else { i64::MAX - {Offset} };
WidgetNode::exact_i64({Label}, value).with_enabled({Enabled})"#,
            preview: |o, _, _, _, _| {
                let node = {
                    let n = o.n("Offset") as i64;
                    N::exact_i64(
                        o.text("Label"),
                        if o.yes("Negative") {
                            i64::MIN + n
                        } else {
                            i64::MAX - n
                        },
                    )
                    .with_enabled(o.yes("Enabled"))
                    .with_height(Px(40.))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "pending" => Recipe {
            fields: &[
                Input("Message", "Uploading files"),
                Range("Height", 8, 16, 44),
                Range("Segments", 2, 8, 36),
                Flag("Busy", true),
            ],
            rust: r#"use bbui::widgets::{ProgressStyle};
use bbui_style::{Rgba};
let accent = Rgba(0.3, 0.9, 0.8, 1.);
let bar = if {Busy} { WidgetNode::indeterminate_progress() } else { WidgetNode::progress(1.) };
WidgetNode::column([WidgetNode::label(if {Busy} { {Message} } else { "Complete" }),
    bar.with_height(UiLength::Px({Height}.)).with_progress_style(ProgressStyle::solid(accent).with_segments({Segments}))])"#,
            preview: |o, _, c, _, _| {
                let node = {
                    let bar = if o.yes("Busy") {
                        N::indeterminate_progress()
                    } else {
                        N::progress(1.)
                    };
                    N::column([
                        text(
                            if o.yes("Busy") {
                                o.text("Message")
                            } else {
                                "Complete"
                            },
                            15.,
                            c.fg,
                        ),
                        bar.with_height(Px(o.f("Height")))
                            .with_width(Fill(1.))
                            .with_progress_style(
                                ProgressStyle::solid(c.accent)
                                    .with_segments(o.n("Segments") as usize),
                            ),
                    ])
                    .with_gap(10.)
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "wave" => Recipe {
            fields: &[
                Range("Phase", -50, 18, 50),
                Range("Tolerance", 0, 15, 50),
                Range("Amplitude %", 1, 32, 50),
                Range("Cycles ×10", 3, 25, 80),
                Flag("Reference", true),
                Flag("Grid", true),
                Flag("Axis", true),
                Flag("Rails", true),
                Flag("Header", true),
                Input("Title", "PHASE"),
                Flag("Legend", false),
                Flag("Paused", false),
                Range("Speed ×10", 1, 15, 100),
                PRESET,
            ],
            rust: r#"use bbui_eva::{EvaTheme, EvaPreset};
let kind = bbui_style::ThemeKind::Dark;
use bbui_eva::waveform::*;
let mut wave = EvaWaveform::new(EvaTheme::new(EvaPreset::{Preset}, kind));
wave.phase = {Phase}.;
wave.tolerance = {Tolerance}.;
wave.amplitude = {Amplitude %}. / 100.;
wave.cycles = {Cycles ×10}. / 10.;
wave.reference = {Reference};
wave.grid = {Grid};
wave.axis = {Axis};
wave.rails = {Rails};
wave.header = {Header};
wave.title = Some({Title}.into());
wave.legend = {Legend};
wave.paused = {Paused};
wave.speed = {Speed ×10}. / 10.;
wave.view()"#,
            preview: |o, _, c, w, _| {
                let node = {
                    let mut wave = bbui_eva::waveform::EvaWaveform::new(eva(o, c));
                    wave.phase = o.f("Phase");
                    wave.tolerance = o.f("Tolerance");
                    wave.amplitude = o.f("Amplitude %") / 100.;
                    wave.cycles = o.f("Cycles ×10") / 10.;
                    wave.speed = o.f("Speed ×10") / 10.;
                    wave.grid = o.yes("Grid");
                    wave.rails = o.yes("Rails");
                    wave.axis = o.yes("Axis");
                    wave.reference = o.yes("Reference");
                    wave.legend = o.yes("Legend");
                    wave.paused = o.yes("Paused");
                    wave.header = o.yes("Header");
                    wave.title = Some(o.text("Title").into());
                    wave.view()
                        .with_key("wave")
                        .with_height(Px((w * 0.44).clamp(215., 320.)))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "coil" => Recipe {
            fields: &[
                Range("Strands", 2, 54, 128),
                Range("Amplitude %", 1, 41, 50),
                Range("Cycles ×10", 1, 14, 80),
                Range("Stroke ×10", 5, 16, 40),
                Choice("Orientation", &["Horizontal", "Vertical"]),
                Flag("Mirror", false),
                Range("Fold center %", 0, 53, 100),
                Range("Fold width %", 5, 18, 100),
                Range("Fold shift %", -50, 28, 50),
                Range("Fold scale %", 0, 31, 80),
                Flag("Frame", true),
                Flag("Carrier", false),
                Flag("Markers", false),
                Flag("Paused", false),
                Range("Speed ×10", 1, 2, 80),
                PRESET,
            ],
            rust: r#"use bbui_eva::{EvaTheme, EvaPreset};
let kind = bbui_style::ThemeKind::Dark;
use bbui_eva::solenoid::*;
let mut coil = EvaSolenoidGraph::new(EvaTheme::new(EvaPreset::{Preset}, kind));
coil.strands = {Strands};
coil.amplitude = {Amplitude %}. / 100.;
coil.cycles = {Cycles ×10}. / 10.;
coil.width = {Stroke ×10}. / 10.;
coil.orientation = SolenoidOrientation::{Orientation};
coil.mirrored = {Mirror};
coil.fold_center = {Fold center %}. / 100.;
coil.fold_width = {Fold width %}. / 100.;
coil.fold_shift = {Fold shift %}. / 100.;
coil.fold_scale = {Fold scale %}. / 100.;
coil.frame = {Frame};
coil.carrier = {Carrier};
coil.markers = {Markers};
coil.paused = {Paused};
coil.speed = {Speed ×10}. / 10.;
coil.view()"#,
            preview: |o, _, c, w, _| {
                let node = {
                    use bbui_eva::solenoid::{EvaSolenoidGraph, SolenoidOrientation};
                    let mut coil = EvaSolenoidGraph::new(eva(o, c));
                    coil.strands = o.n("Strands") as u8;
                    coil.amplitude = o.f("Amplitude %") / 100.;
                    coil.cycles = o.f("Cycles ×10") / 10.;
                    coil.width = o.f("Stroke ×10") / 10.;
                    coil.orientation = if o.text("Orientation") == "Vertical" {
                        SolenoidOrientation::Vertical
                    } else {
                        SolenoidOrientation::Horizontal
                    };
                    coil.mirrored = o.yes("Mirror");
                    coil.fold_center = o.f("Fold center %") / 100.;
                    coil.fold_width = o.f("Fold width %") / 100.;
                    coil.fold_shift = o.f("Fold shift %") / 100.;
                    coil.fold_scale = o.f("Fold scale %") / 100.;
                    coil.frame = o.yes("Frame");
                    coil.carrier = o.yes("Carrier");
                    coil.markers = o.yes("Markers");
                    coil.paused = o.yes("Paused");
                    coil.speed = o.f("Speed ×10") / 10.;
                    coil.view()
                        .with_key("coil")
                        .with_height(Px((w * 0.5).clamp(230., 355.)))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "partition" => Recipe {
            fields: &[
                Range("Breach %", 0, 55, 100),
                Range("Computer", 1, 3, 5),
                PRESET,
                Range("Height", 155, 212, 360),
            ],
            rust: r#"use bbui_eva::{EvaTheme, EvaPreset};
let kind = bbui_style::ThemeKind::Dark;
use bbui_eva::intrusion::*;
let mut display = EvaPartitionDisplay::new(EvaTheme::new(EvaPreset::{Preset}, kind));
display.breach_progress = {Breach %}. / 100.;
display.subcomputer = {Computer};
display.view().with_height(UiLength::Px({Height}.))"#,
            preview: |o, _, c, _, _| {
                let node = {
                    let mut v = bbui_eva::intrusion::EvaPartitionDisplay::new(eva(o, c));
                    v.subcomputer = o.n("Computer") as u8;
                    v.breach_progress = o.f("Breach %") / 100.;
                    v.view().with_height(Px(o.f("Height")))
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "spectrum" => Recipe {
            fields: &[
                Range("Bins", 8, 48, 96),
                Range("Peak %", 0, 35, 100),
                Range("Spread", 2, 18, 60),
                Range("Height", 80, 155, 290),
            ],
            rust: r#"use bbui_lcars::*;
let mut theme = LcarsTheme::default();
let bins = (0..{Bins}).map(|i| {
    let d = (100. * i as f32 / ({Bins}. - 1.) - {Peak %}.) / {Spread}.;
    (-d*d).exp()
}).collect::<Vec<_>>();
theme.spectrum("Band", &bins).map_err(|e| format!("{e:?}"))?.with_height(UiLength::Px({Height}.))"#,
            preview: |o, _, c, _, _| {
                let node = {
                    let bins = (0..o.n("Bins"))
                        .map(|i| {
                            let d = (100. * i as f32 / (o.f("Bins") - 1.) - o.f("Peak %"))
                                / o.f("Spread");
                            (-d * d).exp()
                        })
                        .collect::<Vec<_>>();
                    let t = LcarsTheme::default();
                    t.spectrum("Band", &bins)
                        .unwrap_or_else(|_| text("Invalid bins", 14., c.fg))
                        .with_height(Px(o.f("Height")))
                        .with_theme_scope(t.scope())
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "levels" => Recipe {
            fields: &[
                Range("Engines", 0, 86, 100),
                Range("Shields", 0, 64, 100),
                Range("Sensors", 0, 25, 100),
                Range("Warning %", 0, 35, 100),
            ],
            rust: r#"use bbui_lcars::*;
let mut theme = LcarsTheme::default();
let levels = [("Engines", {Engines}), ("Shields", {Shields}), ("Sensors", {Sensors})];
let channels = levels.map(|(name,n)| LevelChannel { id:name.into(), label:name.into(), level:n as f32/100. });
theme.level_bars(&channels, {Warning %}. / 100.)"#,
            preview: |o, _, _, _, _| {
                let node = {
                    let t = LcarsTheme::default();
                    let channels = ["Engines", "Shields", "Sensors"].map(|name| {
                        bbui::widgets::telemetry::LevelChannel {
                            id: name.into(),
                            label: name.into(),
                            level: o.f(name) / 100.,
                        }
                    });
                    t.level_bars(&channels, o.f("Warning %") / 100.)
                        .with_theme_scope(t.scope())
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        "station" => Recipe {
            fields: &[
                Input("Call sign", "VOYAGER"),
                Input("Band", "UPLINK"),
                Range("Low", 0, 28, 45),
                Range("High", 55, 78, 100),
                Range("Step", 1, 2, 10),
            ],
            rust: r#"use bbui_lcars::*;
let mut theme = LcarsTheme::default();
let field = theme.text_input("SHIP", {Call sign});
let band = theme.range_slider({Band}, RangeSlider::new([{Low}., {High}.], 0., 100., {Step}.)?);
WidgetNode::column([field, band]).with_theme_scope(theme.scope())"#,
            preview: |o, _, c, _, _| {
                let node = {
                    let t = LcarsTheme::default();
                    let Ok(band) = RangeSlider::new(
                        [o.f("Low").into(), o.f("High").into()],
                        0.,
                        100.,
                        o.f("Step").into(),
                    ) else {
                        return vec![text("Invalid band", 14., c.fg)];
                    };
                    N::column([
                        t.text_input("SHIP", o.text("Call sign")),
                        t.range_slider(o.text("Band"), band),
                    ])
                    .with_gap(10.)
                    .with_theme_scope(t.scope())
                };
                vec![node.with_width(Fill(1.))]
            },
        },
        _ => return None,
    })
}
