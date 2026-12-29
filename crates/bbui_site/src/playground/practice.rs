//! Each recipe keeps the editor, copyable fragment and rendered control together.
use super::*;
use bbui::widgets::{ChoiceTabsVariant, MenuEntry, NodeSocket, SocketType};
use bbui_eva::{EvaPreset, EvaTheme};
use bbui_layout::UiEdges;
use bbui_lcars::LcarsTheme;
use view::{box_of, text};

type Preview = fn(Settings, &Site, &Skin, f32) -> N;
struct Recipe {
    fields: &'static [Field],
    rust: &'static str,
    preview: Preview,
}
pub(super) fn schema(id: &str) -> (&'static [Field], &'static str) {
    recipe(id).map_or((&[], ""), |r| (r.fields, r.rust))
}
pub(crate) fn render(id: &str, s: &Site, c: &Skin, w: f32, o: Settings) -> N {
    match recipe(id) {
        Some(r) => (r.preview)(o, s, c, w).with_width(Fill(1.)),
        None => text(format!("Unknown example {id}"), 14., c.muted),
    }
}
fn recipe(id: &str) -> Option<Recipe> {
    Some(match id {
        "split" => Recipe {
            fields: &[
                Range("Left share", 1, 1, 5),
                Range("Right share", 1, 3, 5),
                Range("Gap", 0, 10, 28),
                Range("Height", 42, 74, 160),
            ],
            rust: r#"WidgetNode::row([
    left.with_width(UiLength::Fill({Left share}.)),
    right.with_width(UiLength::Fill({Right share}.)),
]).with_gap({Gap}.).with_height(UiLength::Px({Height}.))"#,
            preview: |o, _, c, _| {
                N::row(
                    ["Left share", "Right share"]
                        .into_iter()
                        .enumerate()
                        .map(|(i, k)| {
                            box_of(
                                [text(format!("×{}", o.n(k)), 16., c.fg)],
                                if i == 0 { c.selected } else { c.line },
                                8.,
                            )
                            .with_width(Fill(o.f(k)))
                            .with_height(Fill(1.))
                        }),
                )
                .with_gap(o.f("Gap"))
                .with_height(Px(o.f("Height")))
            },
        },
        "stack" => Recipe {
            fields: &[
                Range("Breakpoint", 180, 460, 820),
                Range("Gap", 0, 10, 24),
                Range("Items", 2, 3, 4),
                Input("Label", "Track"),
            ],
            rust: r#"let cells = (1..={Items}).map(|i| WidgetNode::label(format!("{} {i}", {Label})).with_width(UiLength::Fill(1.)));
let group = if width < {Breakpoint}. { WidgetNode::column(cells) } else { WidgetNode::row(cells) };
group.with_gap({Gap}.)"#,
            preview: |o, _, c, w| {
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
            rust: r#"let style = if {Gradient} { ProgressStyle::gradient([accent, text]) } else { ProgressStyle::solid(accent) };
let bar = WidgetNode::progress({Complete %}. / 100.)
    .with_progress_style(style.with_segments({Segments}))
    .with_height(UiLength::Px({Height}.));
let caption = {Show value}.then(|| WidgetNode::label(format!("{}% complete", {Complete %})));"#,
            preview: |o, _, c, _| {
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
            rust: r#"let pinned = {Start pinned} ^ toggled;
WidgetNode::button(if pinned { {Active label} } else { {Label} })
    .with_key("pin").with_enabled({Enabled})
    .with_height(UiLength::Px({Height}.))"#,
            preview: |o, s, c, _| {
                let on = o.yes("Start pinned") ^ s.learn.pinned.contains(s.current());
                row([
                    c.button(o.text(if on { "Active label" } else { "Label" }), "pin", on)
                        .with_enabled(o.yes("Enabled"))
                        .with_height(Px(o.f("Height"))),
                    text(if on { "Pinned" } else { "Not pinned" }, 14., c.muted),
                ])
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
            preview: |o, s, c, _| {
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
            preview: |o, _, c, _| {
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
            preview: |o, _, c, _| {
                let Ok(mut band) = RangeSlider::new(
                    [o.f("Low").into(), o.f("High").into()],
                    0.,
                    100.,
                    o.f("Step").into(),
                ) else {
                    return text("Invalid interval", 14., c.fg);
                };
                band.read_only = o.yes("Read only");
                band.enabled = o.yes("Enabled");
                N::widget(band.with_label(o.text("Label"))).with_height(Px(44.))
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
            preview: |o, _, _, _| {
                N::number(
                    o.text("Label"),
                    o.n("Tenths") as f64 / 10.,
                    -2.,
                    2.,
                    o.n("Step ×100") as f64 / 100.,
                )
                .with_enabled(o.yes("Enabled"))
                .with_height(Px(40.))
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
            preview: |o, _, _, _| {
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
            preview: |o, _, _, _| {
                N::radio_group(
                    o.text("Label"),
                    RadioGroup::new(
                        [o.text("First"), o.text("Second")],
                        Some(o.n("Selected") as usize),
                    ),
                )
                .with_enabled(o.yes("Enabled"))
                .with_height(Px(72.))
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
            rust: r#"WidgetNode::choice_tabs(ChoiceTabs::new([{First}, {Second}], {Selected})
    .with_variant(ChoiceTabsVariant::{Style})
    .with_animated_selection({Animate})).with_enabled({Enabled})"#,
            preview: |o, _, _, _| {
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
            rust: r#"let items = (1..={Rows}).map(|i| {
    let id = if {Reverse} { {Rows} + 1 - i } else { i };
    ListItem { id, value: format!("{} {id:03}", {Prefix}), enabled: true }
}).collect();
WidgetNode::list("Records", ListModel {
    items, row_height: {Row height}., multi_select: {Multi-select}, ..default()
}).with_height(UiLength::Px({Viewport}.))"#,
            preview: |o, _, _, _| {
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
            rust: r#"let label = WidgetNode::wrapped_label({Text}).text_size({Size}.).with_letter_spacing({Tracking}.)
    .property(UiStyleProperty::Foreground, UiStyleValue::Color(if {Accent} { accent } else { foreground }));
if {Bold} { label.bold() } else { label }"#,
            preview: |o, _, c, _| {
                let label = view::prose(
                    o.text("Text"),
                    if o.yes("Accent") { c.accent } else { c.fg },
                )
                .text_size(o.f("Size"))
                .with_letter_spacing(o.f("Tracking"));
                if o.yes("Bold") { label.bold() } else { label }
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
            rust: r#"Card { padding: {Padding}., ..Card::new(if {Highlight} { selected } else { surface }) }
    .view([WidgetNode::label({Title}).bold(), WidgetNode::wrapped_label({Message})])
    .with_gap({Gap}.)"#,
            preview: |o, _, c, _| {
                box_of(
                    [
                        text(o.text("Title"), 16., c.fg).bold(),
                        view::prose(o.text("Message"), c.fg),
                    ],
                    if o.yes("Highlight") { c.selected } else { c.bg },
                    o.f("Padding"),
                )
                .with_gap(o.f("Gap"))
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
            preview: |o, _, _, _| {
                CodeBlock::new(o.text("Language"), o.text("Source"))
                    .responsive()
                    .with_padding(UiEdges::all(o.f("Padding")))
            },
        },
        "popover" => Recipe {
            fields: &[
                Input("Label", "Open lesson"),
                Input("First", "Text inputs"),
                Input("Second", "Selection"),
                Flag("Enabled", true),
            ],
            rust: r#"WidgetNode::popover({Label}, [
    MenuEntry::command("inputs", {First}),
    MenuEntry::command("selection", {Second}),
]).with_enabled({Enabled})"#,
            preview: |o, _, _, _| {
                N::popover(
                    o.text("Label"),
                    [
                        MenuEntry::command("inputs", o.text("First")),
                        MenuEntry::command("selection", o.text("Second")),
                    ],
                )
                .with_height(Px(40.))
                .with_enabled(o.yes("Enabled"))
            },
        },
        "sample" => Recipe {
            fields: &[
                Range("Time %", 0, 40, 100),
                Range("Peak %", 0, 84, 100),
                Range("End %", 0, 35, 100),
                Choice("Interpolation", &["Smooth", "Linear", "Constant"]),
            ],
            rust: r#"let mut curve = CurveEditor::default();
curve.add_point(0.30, {Peak %}. / 100.);
curve.add_point(0.75, {End %}. / 100.);
curve.interpolation = Interpolation::{Interpolation};
let value = curve.evaluate({Time %}. / 100.);
WidgetNode::progress(value)"#,
            preview: |o, _, c, _| {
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
            rust: r#"let mut ramp = ColorRamp::default();
ramp.add_stop(0.5, Rgba({Red}. / 255., {Green}. / 255., {Blue}. / 255., 1.));
ramp.interpolation = Interpolation::{Interpolation};
let swatches = (0..{Steps}).map(|i| ramp.sample(i as f32 / ({Steps}. - 1.)));"#,
            preview: |o, _, c, _| {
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
            },
        },
        "resolution" => Recipe {
            fields: &[
                Range("Width", 120, 320, 640),
                Range("Height", 80, 180, 360),
                Range("Scale %", 30, 75, 100),
                Range("Columns", 2, 8, 18),
            ],
            rust: r#"let resolution = UVec2::new({Width}, {Height});
let scale = {Scale %}. / 100.;
let cell_width = {Width}. / {Columns}.;
let aspect = resolution.x as f32 / resolution.y as f32;"#,
            preview: |o, _, c, w| {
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
            preview: |o, s, c, _| {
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
            rust: r#"let mut graph = NodeGraph::default();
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
            preview: |o, _, _, _| {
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
            preview: |o, _, _, _| {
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
            },
        },
        "pending" => Recipe {
            fields: &[
                Input("Message", "Uploading files"),
                Range("Height", 8, 16, 44),
                Range("Segments", 2, 8, 36),
                Flag("Busy", true),
            ],
            rust: r#"let bar = if {Busy} { WidgetNode::indeterminate_progress() } else { WidgetNode::progress(1.) };
WidgetNode::column([WidgetNode::label(if {Busy} { {Message} } else { "Complete" }),
    bar.with_height(UiLength::Px({Height}.)).with_progress_style(ProgressStyle::solid(accent).with_segments({Segments}))])"#,
            preview: |o, _, c, _| {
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
                            ProgressStyle::solid(c.accent).with_segments(o.n("Segments") as usize),
                        ),
                ])
                .with_gap(10.)
            },
        },
        _ => return showcase(id),
    })
}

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
fn showcase(id: &str) -> Option<Recipe> {
    Some(match id {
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
            rust: r#"let mut wave = EvaWaveform::new(EvaTheme::new(EvaPreset::{Preset}, kind));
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
            preview: |o, _, c, w| {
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
            rust: r#"let mut coil = EvaSolenoidGraph::new(EvaTheme::new(EvaPreset::{Preset}, kind));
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
            preview: |o, _, c, w| {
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
            },
        },
        "partition" => Recipe {
            fields: &[
                Range("Breach %", 0, 55, 100),
                Range("Computer", 1, 3, 5),
                PRESET,
                Range("Height", 155, 212, 360),
            ],
            rust: r#"let mut display = EvaPartitionDisplay::new(EvaTheme::new(EvaPreset::{Preset}, kind));
display.breach_progress = {Breach %}. / 100.;
display.subcomputer = {Computer};
display.view().with_height(UiLength::Px({Height}.))"#,
            preview: |o, _, c, _| {
                let mut v = bbui_eva::intrusion::EvaPartitionDisplay::new(eva(o, c));
                v.subcomputer = o.n("Computer") as u8;
                v.breach_progress = o.f("Breach %") / 100.;
                v.view().with_height(Px(o.f("Height")))
            },
        },
        "spectrum" => Recipe {
            fields: &[
                Range("Bins", 8, 48, 96),
                Range("Peak %", 0, 35, 100),
                Range("Spread", 2, 18, 60),
                Range("Height", 80, 155, 290),
            ],
            rust: r#"let bins = (0..{Bins}).map(|i| {
    let d = (100. * i as f32 / ({Bins}. - 1.) - {Peak %}.) / {Spread}.;
    (-d*d).exp()
}).collect::<Vec<_>>();
theme.spectrum("Band", &bins)?.with_height(UiLength::Px({Height}.))"#,
            preview: |o, _, c, _| {
                let bins = (0..o.n("Bins"))
                    .map(|i| {
                        let d =
                            (100. * i as f32 / (o.f("Bins") - 1.) - o.f("Peak %")) / o.f("Spread");
                        (-d * d).exp()
                    })
                    .collect::<Vec<_>>();
                let t = LcarsTheme::default();
                t.spectrum("Band", &bins)
                    .unwrap_or_else(|_| text("Invalid bins", 14., c.fg))
                    .with_height(Px(o.f("Height")))
                    .with_theme_scope(t.scope())
            },
        },
        "levels" => Recipe {
            fields: &[
                Range("Engines", 0, 86, 100),
                Range("Shields", 0, 64, 100),
                Range("Sensors", 0, 25, 100),
                Range("Warning %", 0, 35, 100),
            ],
            rust: r#"let levels = [("Engines", {Engines}), ("Shields", {Shields}), ("Sensors", {Sensors})];
let channels = levels.map(|(name,n)| LevelChannel { id:name.into(), label:name.into(), level:n as f32/100. });
theme.level_bars(&channels, {Warning %}. / 100.)"#,
            preview: |o, _, _, _| {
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
            rust: r#"let field = theme.text_input("SHIP", {Call sign});
let band = theme.range_slider({Band}, RangeSlider::new([{Low}., {High}.], 0., 100., {Step}.)?);
WidgetNode::column([field, band]).with_theme_scope(theme.scope())"#,
            preview: |o, _, c, _| {
                let t = LcarsTheme::default();
                let Ok(band) = RangeSlider::new(
                    [o.f("Low").into(), o.f("High").into()],
                    0.,
                    100.,
                    o.f("Step").into(),
                ) else {
                    return text("Invalid band", 14., c.fg);
                };
                N::column([
                    t.text_input("SHIP", o.text("Call sign")),
                    t.range_slider(o.text("Band"), band),
                ])
                .with_gap(10.)
                .with_theme_scope(t.scope())
            },
        },
        _ => return None,
    })
}
