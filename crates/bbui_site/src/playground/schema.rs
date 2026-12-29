//! Editable parameters and Rust fragments for the site examples.
use super::Field::{self, *};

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
const PROGRESS: &str = r#"let mut style = if {Gradient} { ProgressStyle::gradient([accent, text]) } else { ProgressStyle::solid(accent) };
if {Segments} > 0 { style = style.with_segments({Segments}); }
if {Ticks} > 0 { style = style.with_ticks({Ticks}); }
let bar = if {Indeterminate} { WidgetNode::indeterminate_progress() } else { WidgetNode::progress({Progress %}.0 / 100.) };
bar.with_progress_style(style).with_height(UiLength::Px({Bar height}.0))"#;
type Schema = (&'static [Field], &'static str);
pub(super) fn schema(id: &str) -> Schema {
    match id {
        "layout" => (
            &[
                Flag("Stack", false),
                Range("Gap", 0, 12, 28),
                Range("Padding", 0, 16, 28),
                Range("Radius", 0, 8, 24),
            ],
            r#"let group = if {Stack} { WidgetNode::column(controls) } else { WidgetNode::row(controls) };
group.with_gap({Gap}.).with_padding(UiEdges::all({Padding}.)).with_rect_fill(background, {Radius}.)"#,
        ),
        "buttons" => (
            &[
                Range("Increment", 1, 1, 20),
                Input("Label", "Add"),
                Range("Height", 30, 36, 60),
                Range("Text size", 12, 14, 20),
                Range("Radius", 0, 6, 24),
                Flag("Primary", true),
                Flag("Enabled", true),
                Flag("Show reset", true),
            ],
            r#"let button = WidgetNode::button(format!("{} {}", {Label}, {Increment}))
    .with_height(UiLength::Px({Height}.0))
    .text_size({Text size}.0)
    .property(UiStyleProperty::CornerRadius, UiStyleValue::Scalar({Radius}.0))
    .with_enabled({Enabled});
let button = if {Primary} { button.primary() } else { button.surface() };
let show_reset = {Show reset};
count += {Increment};"#,
        ),
        "ornament" => (
            &[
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
            r#"ornament.design = Design::{Design};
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
        ),
        "eva" => (
            &[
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
            r#"let mut field = EvaHexField::new(EvaTheme::new(EvaPreset::{Preset}, kind));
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
        ),
        "lcars" => (
            &[
                Range("Scans per tap", 1, 1, 10),
                Input("Readout", "SCIENCE"),
                Input("Action", "SCAN"),
                Choice("Color", &["upper", "lower", "accent"]),
                Range("Rail", 50, 98, 125),
                Range("Turn", 80, 104, 160),
                Range("Bar", 7, 12, 20),
                Range("Gap", 0, 3, 6),
            ],
            r#"theme.geometry = LcarsGeometry::new({Rail}., {Turn}., {Bar}., {Gap}.)?;
let color = theme.palette.{Color};
let label = theme.label_in(TextRole::Readout, {Readout}, theme.highlight);
let scan = theme.pill_button({Action}, color);
scans += {Scans per tap};"#,
        ),
        "inputs" => (
            &[
                Range("Notes height", 72, 112, 240),
                Input("Placeholder", "Type something"),
                Input("Initial text", ""),
                Input("Notes", "A native multiline text field."),
                Range("Field height", 32, 40, 64),
                Range("Text size", 12, 16, 22),
                Flag("Enabled", true),
            ],
            r#"let input = WidgetNode::text_field_with_placeholder({Placeholder}, {Initial text})
    .with_height(UiLength::Px({Field height}.0))
    .text_size({Text size}.0).with_enabled({Enabled});
let notes = WidgetNode::text_area("Notes", {Notes})
    .with_height(UiLength::Px({Notes height}.0))
    .text_size({Text size}.0).with_enabled({Enabled});"#,
        ),
        "selection" => (
            &[
                Range("Tab width", 140, 164, 240),
                Flag("Notifications", true),
                Flag("Auto save", false),
                Choice("View", &["List", "Grid"]),
                Choice("Variant", &["Pill", "Outline", "Underline"]),
                Flag("Animate", true),
                Flag("Enabled", true),
            ],
            r#"let switch = WidgetNode::switch("Notifications", {Notifications});
let checkbox = WidgetNode::checkbox("Auto save", {Auto save});
let tabs = ChoiceTabs::new(["List","Grid"], usize::from("{View}" == "Grid"))
    .with_variant(ChoiceTabsVariant::{Variant})
    .with_animated_selection({Animate});
WidgetNode::choice_tabs(tabs).with_width(UiLength::Px({Tab width}.0)).with_enabled({Enabled})"#,
        ),
        "sliders" | "shortcuts" => (
            &[
                Range("Step (%)", 1, 1, 25),
                Input("Label", "Opacity"),
                Range("Initial %", 0, 65, 100),
                Range("Min %", -100, 0, 0),
                Range("Max %", 100, 100, 200),
                Range("Columns", 1, 3, 8),
                Flag("Filled", false),
                Flag("Enabled", true),
            ],
            r#"let slider = WidgetNode::slider_range({Label}, {Initial %}.0/100., {Min %}.0/100., {Max %}.0/100., {Step (%)}.0/100.)
    .with_enabled({Enabled});
let slider = if {Filled} { slider.with_role("filled-slider") } else { slider };
let columns = WidgetNode::stepper("Columns", {Columns}., 1., 8., 1.);"#,
        ),
        "exact-numbers" => (
            &[
                Range("Offset", -99, 1, 99),
                Input("Label", "Integer"),
                Range("Exponent", 0, 53, 62),
                Flag("Unsigned", false),
                Flag("Enabled", true),
            ],
            r#"let n = (1_i64 << {Exponent}) + {Offset};
let field = if {Unsigned} { WidgetNode::exact_u64({Label}, n.unsigned_abs()) }
    else { WidgetNode::exact_i64({Label}, n) };
field.with_enabled({Enabled})"#,
        ),
        "colors" => (
            &[
                Range("Stop (%)", 5, 50, 95),
                Choice("Interpolation", &["Linear", "Constant", "Smooth"]),
                Range("Red %", 0, 16, 100),
                Range("Green %", 0, 75, 100),
                Range("Blue %", 0, 69, 100),
                Range("Alpha %", 0, 100, 100),
                Flag("Match wheel", false),
                Flag("Show wheel", true),
            ],
            r#"let color = Rgba({Red %}.0/100., {Green %}.0/100., {Blue %}.0/100., {Alpha %}.0/100.);
ramp.interpolation = Interpolation::{Interpolation};
ramp.add_stop({Stop (%)}.0 / 100., color);
let wheel = {Show wheel}.then(|| WidgetNode::hsv_color("Color",
    if {Match wheel} { color } else { Rgba(1.,0.,0.,1.) }));"#,
        ),
        "collections" => (
            &[
                Range("Row height", 24, 32, 54),
                Range("Layer width", 85, 145, 220),
                Range("Index width", 65, 110, 160),
                Flag("Multi-select", false),
                Flag("Expanded", true),
                Flag("Tree enabled", true),
            ],
            r#"table.row_height = {Row height};
table.columns = vec![TableColumn::new("Layer", {Layer width}.), TableColumn::new("Index", {Index width}.)];
table.multi_select = {Multi-select};
root.expanded = {Expanded};
tree.with_enabled({Tree enabled})"#,
        ),
        "modal-dialog" => (
            &[
                Range("Actions", 1, 2, 3),
                Input("Title", "Save changes?"),
                Input("Message", "Try Tab to move focus or Escape to dismiss."),
                Input("Confirm", "Save"),
                Flag("Escape", true),
                Flag("Full screen", false),
            ],
            r#"actions[0] = ModalAction::new("save", {Confirm});
actions.truncate({Actions});
let dialog = ModalDialog::new({Title}, {Message}, actions).with_escape_dismissal({Escape});
let dialog = if {Full screen} { dialog.full_screen() } else { dialog };"#,
        ),
        "toasts" => (
            &[
                Range("Seconds", 1, 4, 12),
                Choice("Severity", &["Success", "Info", "Warning", "Error"]),
                Input("Title", "Export"),
                Input("Message", "Preview saved"),
                Flag("Persistent", false),
            ],
            r#"let lifetime = if {Persistent} { ToastLifetime::Persistent }
    else { ToastLifetime::For(Duration::from_secs({Seconds})) };
toasts.post(window, ToastSeverity::{Severity}, Some({Title}.into()), {Message}, lifetime);"#,
        ),
        "commands" => (
            &[
                Range("Destinations", 2, 3, 6),
                Input("Label", "Navigate to"),
                Flag("Uppercase", true),
                Flag("Reverse", false),
                Flag("Enabled", true),
            ],
            r#"if {Reverse} { destinations.reverse(); }
let entries = destinations.into_iter().take({Destinations}).map(|id| MenuEntry::command(id, if {Uppercase} { id.to_uppercase() } else { id.to_owned() }));
WidgetNode::menu({Label}, entries).with_enabled({Enabled})"#,
        ),
        "effects" => (
            &[
                Range("Text size", 18, 36, 60),
                Input("Text", "Chromatic"),
                Range("Cycle (s)", 1, 3, 12),
                Range("Tracking", 0, 0, 5),
                Flag("Animate", true),
                Flag("Reverse", false),
            ],
            r#"if {Reverse} { colors.reverse(); }
let mut effect = UiTextEffects::gradient(colors);
if {Animate} { effect = effect.with_cycle({Cycle (s)}.); }
WidgetNode::label({Text}).text_size({Text size}.).with_letter_spacing({Tracking}.).with_text_effects(effect)"#,
        ),
        "motion" => (&MOTION, PROGRESS),
        "invalidation" => (&INVALIDATION, PROGRESS),
        "assistant" => (
            &[
                Range("Chat height", 430, 510, 740),
                Range("Reply radius", 0, 16, 28),
                Range("User radius", 0, 14, 28),
                Range("Border", 0, 1, 4),
                Input(
                    "Reply",
                    "Received locally. This example uses a **recorded reply** and sends nothing to a server.",
                ),
            ],
            r#"appearance.assistant.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar({Reply radius}.));
appearance.user.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar({User radius}.));
appearance.assistant.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar({Border}.));
chat.set_appearance(appearance);
let reply = {Reply};
root.with_height(UiLength::Px({Chat height}.0))"#,
        ),
        "ansi" => (
            &[
                Input("Text", "BUILD COMPLETE"),
                Range("Foreground", 30, 36, 37),
                Range("Background", 40, 40, 47),
                Flag("Bold", true),
                Range("Font size", 10, 15, 19),
                Range("Leading", 1, 4, 10),
                Range("Rows", 2, 3, 8),
                Range("Columns", 18, 36, 72),
            ],
            r#"let mut term = Terminal::new({Columns}, {Rows})?;
let weight = if {Bold} { 1 } else { 22 };
term.feed(format!("\x1b[{weight};{Foreground};{Background}m {} \x1b[0m\r\nNormal text", {Text}).as_bytes());
TerminalView::new(term, CellMetrics { width:{Font size}. * 0.57, height:{Font size}. + {Leading}. }, {Font size}.)"#,
        ),
        "log" => (
            &[
                Input("Task", "Rendering"),
                Range("Lines", 2, 18, 80),
                Range("Warning every", 2, 5, 10),
                Range("Rows", 3, 6, 14),
                Range("Columns", 20, 42, 90),
                Range("Font size", 10, 13, 18),
                Range("Leading", 1, 4, 10),
            ],
            r#"let mut term = Terminal::new({Columns}, {Rows})?;
for i in 1..={Lines} {
    let flag = if i % {Warning every} == 0 { "\x1b[33mWARN" } else { "\x1b[32m OK " };
    term.feed(format!("{flag}\x1b[0m {} {i:02}\r\n", {Task}).as_bytes());
}
TerminalView::new(term, CellMetrics { width:{Font size}. * 0.57, height:{Font size}. + {Leading}. }, {Font size}.)"#,
        ),
        "stages" => (
            &[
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
            r#"Ornament { stage:Stage::{Stage}, design:Design::Verdant, palette:Palette::Plum, seed:{Seed}, density:{Density}., branching:{Branching %}. / 100., curvature:{Curvature %}. / 100., growth:{Growth %}. / 100., ..default() }"#,
        ),
        "circuit" => (
            &[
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
            r#"Ornament { design:Design::Circuit, palette:Palette::{Palette}, seed:{Seed}, density:{Density}., stroke:{Stroke ×100}. / 100., hue:{Hue °}. / 360., growth:{Growth %}. / 100., flowers:{Flowers %}. / 100., ..default() }"#,
        ),
        "terminal" => (
            &[
                Range("Font size", 10, 14, 19),
                Range("Rows", 5, 7, 16),
                Range("Columns", 24, 60, 100),
                Range("Leading", 1, 5, 12),
                Input("Command", "cargo check"),
                Flag("Color", true),
            ],
            r#"let mut term = Terminal::new({Columns}, {Rows})?;
let (green, reset) = if {Color} { ("\x1b[32m", "\x1b[0m") } else { ("", "") };
term.feed(format!("$ {}\r\n{green}Checking{reset} bbui", {Command}).as_bytes());
TerminalView::new(term, CellMetrics { width: {Font size}. * 0.57, height: {Font size}. + {Leading}. }, {Font size}.)"#,
        ),
        "node-graph" => (
            &[
                Range("Zoom (%)", 60, 100, 120),
                Range("Pan X", -80, 0, 80),
                Range("Pan Y", -80, 0, 80),
                Input("Source", "Noise"),
                Input("Target", "Ramp"),
                Flag("Connected", true),
                Range("Height", 260, 350, 550),
            ],
            r#"graph.zoom = {Zoom (%)}.0/100.;
graph.pan = [{Pan X}., {Pan Y}.];
let a = graph.add_node_with_category({Source}, [20.,40.], vec![NodeSocket::output("Value", SocketType::Float)], NodeCategory::Texture);
let b = graph.add_node_with_category({Target}, [250.,100.], vec![NodeSocket::input("Factor", SocketType::Float)], NodeCategory::Color);
if {Connected} { graph.create_link(a, 0, b, 0)?; }
WidgetNode::node_graph("Shader graph", graph).with_height(UiLength::Px({Height}.))"#,
        ),
        "curves" => (
            &[
                Range("Midpoint (%)", 0, 65, 100),
                Range("Position %", 5, 50, 95),
                Choice("Interpolation", &["Linear", "Constant", "Smooth"]),
                Range("Zoom %", 50, 100, 200),
                Range("Pan X", -50, 0, 50),
                Range("Pan Y", -50, 0, 50),
                Input("Label", "Envelope"),
            ],
            r#"curve.add_point({Position %}.0/100., {Midpoint (%)}.0/100.);
curve.interpolation = Interpolation::{Interpolation};
curve.zoom = {Zoom %}.0/100.;
curve.pan = [{Pan X}.0/100., {Pan Y}.0/100.];
WidgetNode::curve_editor({Label}, curve)"#,
        ),
        "foundations" | "performance" => (
            &[
                Range("List height", 150, 285, 480),
                Range("Meter", 0, 12, 20),
                Range("Spacing", 0, 1, 5),
                Range("Padding", 0, 2, 5),
                Range("Detail every", 1, 3, 10),
                Input("Prefix", "Entry"),
            ],
            r#"let meter = Signal({Meter});
let title = format!("{} {:05}", {Prefix}, i + 1);
let detail = i.is_multiple_of({Detail every});
let row = WidgetNode::column(children).gap({Spacing}).p({Padding});
list.with_height(UiLength::Px({List height}.))"#,
        ),
        "selection-identity" => (
            &[
                Range("Row padding", 6, 14, 22),
                Range("Text size", 12, 17, 22),
                Range("Key width", 80, 115, 180),
                Flag("Highlight", true),
            ],
            r#"let key = label.with_width(UiLength::Px({Key width}.));
let body = body.text_size({Text size}.);
let highlight = {Highlight};
card.with_padding(UiEdges::all({Row padding}.))"#,
        ),
        "live-layout" => (
            &[
                Range("Local font", 12, 15, 28),
                Range("Viewport %", 5, 36, 85),
                Range("Em", 3, 16, 34),
                Range("Rem", 3, 18, 34),
                Range("Timeout ms", 250, 1200, 4000),
            ],
            r#"let widths = [UiUnits::vw({Viewport %}.), UiUnits::em({Em}.), UiUnits::rem({Rem}.)];
let sample = sample.text_size({Local font}.);
context.with_timeout(Duration::from_millis({Timeout ms}))"#,
        ),
        "selection-surface" => (
            &[
                Range("Text size", 12, 16, 26),
                Input(
                    "Markdown",
                    "**BBUI** keeps the original text available for [selection](live-layout.md) and copying.",
                ),
                Flag("Accent", false),
                Flag("Hide title", false),
                Flag("Anchors", false),
            ],
            r#"let mut markdown = Markdown::new({Markdown});
markdown.size = {Text size}.;
markdown.foreground = {Accent}.then_some(accent);
markdown.hide_title = {Hide title};
markdown.anchors = {Anchors};"#,
        ),
        "chrome" => (
            &[
                Range("Bar height", 40, 48, 84),
                Input("Title", "BBUI editor"),
                Input("Menu", "Go to"),
                Range("Gap", 0, 6, 20),
                Range("Inset", 0, 10, 24),
                Range("Vertical", 0, 6, 9),
            ],
            r#"appearance.height = {Bar height}.;
appearance.menu_label = {Menu}.into();
appearance.gap = {Gap}.;
appearance.padding = UiEdges::horizontal_vertical({Inset}., {Vertical}.);
appearance.show_window_controls = false;
DesktopChrome::new({Title}).view_with(&registry, &appearance)"#,
        ),
        "workspace" => (
            &[
                Range("Pane height", 160, 248, 440),
                Choice("Active", &["scene", "layers"]),
                Flag("Reorder", true),
                Flag("Movable", true),
                Flag("Allow drops", true),
                Flag("Single tab", true),
            ],
            r#"group.active = Some("{Active}".into());
group.options.reorderable = {Reorder};
group.options.movable = {Movable};
group.options.accepts_drops = {Allow drops};
group.options.show_single_tab = {Single tab};
host.with_height(UiLength::Px({Pane height}.))"#,
        ),
        "theme" => (
            &[
                Range("Corner radius", 0, 8, 24),
                Range("Text size", 12, 16, 24),
                Range("Height", 38, 54, 80),
                Input("Accent hex", "79e5cf"),
                Input("Label", "Add one"),
                Flag("Enabled", true),
            ],
            r#"theme.corner_radius = {Corner radius}.;
let accent = u32::from_str_radix({Accent hex}.trim_start_matches('#'), 16)?;
WidgetNode::button({Label}).text_size({Text size}.).with_height(UiLength::Px({Height}.)).with_enabled({Enabled})"#,
        ),
        "accessibility" => (
            &[
                Range("Target height", 32, 44, 80),
                Input("Label", "Activate"),
                Input("Name", "Increment activation count"),
                Flag("Enabled", true),
                Range("Text size", 12, 14, 24),
            ],
            r#"WidgetNode::button({Label}).with_accessible_name({Name})
    .with_enabled({Enabled}).text_size({Text size}.)
    .with_height(UiLength::Px({Target height}.))"#,
        ),
        "world-space" => (
            &[
                Range("Panel width", 180, 240, 260),
                Range("Height", 100, 120, 240),
                Range("Yaw", -65, 25, 65),
                Input("Action", "Activate"),
                Flag("Enabled", true),
            ],
            r#"surface.resolution = UVec2::new({Panel width}, {Height});
let action = WidgetNode::button({Action}).with_enabled({Enabled});
let rotation = Quat::from_rotation_y(({Yaw}_f32).to_radians());"#,
        ),
        "architecture" | "widget-packages" => (
            &[
                Range("Spacing", 0, 10, 32),
                Input("Title", "Widget tree"),
                Input("Action", "Dispatch event"),
                Range("Padding", 0, 0, 24),
                Flag("Enabled", true),
                Flag("Show events", true),
            ],
            r#"let title = WidgetNode::label({Title});
let action = WidgetNode::button({Action}).with_enabled({Enabled});
let show_events = {Show events};
WidgetNode::column(children).with_gap({Spacing}.).with_padding(UiEdges::all({Padding}.))"#,
        ),
        _ => super::practice::schema(id),
    }
}
