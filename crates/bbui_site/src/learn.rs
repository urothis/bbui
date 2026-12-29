//! Live readouts for the concepts taught in the guide.
use super::*;
use UiLength::{Fill, Px};
use bbui_core::UiDirtyDomain;
use bbui_render::Primitive;
use playground::Settings;
use view::{N, Skin, box_of, row, text};

#[derive(Default)]
pub struct LessonState {
    pub key_runs: HashMap<String, usize>,
    pub pinned: std::collections::HashSet<String>,
    pub favorites: std::collections::HashSet<String>,
    filter: String,
    pub phase: f32,
    pub focus: String,
    pub coarse: bool,
    pub pending: bool,
    pub elapsed: f32,
    sample_time: f32,
    pub playing: bool,
    pub frames: u32,
    pub frame_ms: f32,
    pub mounted: usize,
    pub changes: [u64; 3],
    last: [u64; 3],
    pub runs: u32,
    pub steps: u32,
}
impl LessonState {
    pub fn action(&mut self, world: &World, target: Entity, key: &str) -> bool {
        match key {
            "filter-lessons" => {
                if let Some(field) = world.get::<TextField>(target) {
                    self.filter.clone_from(&field.text)
                }
            }
            "run-motion" => {
                self.elapsed = 0.;
                self.playing = true;
            }
            "paint-change" => {
                self.runs += 1;
                self.steps += 1;
            }
            _ => return false,
        }
        true
    }
}

#[derive(Component, Debug, Clone, PartialEq)]
pub struct MountedRow;

pub fn tick(world: &mut World, s: &mut Site, dt: f32) -> bool {
    let path = s.path.split('/').next().unwrap_or_default();
    if path == "world-space" {
        let surface = Surface::new(s.demos.settings("world-space", "world-space"), s.count());
        for event in &world.resource::<bbui_core::UiRoutedEvents>().events {
            if let bbui_core::UiRoutedEvent::Click {
                target, position, ..
            } = event
                && world
                    .get::<UiKey>(*target)
                    .is_some_and(|key| key.0 == "world-panel")
                && world
                    .get::<UiLayoutResult>(*target)
                    .is_some_and(|layout| surface.hit(layout.rect, *position))
            {
                *s.counts.entry(path.into()).or_default() += 1;
                return true;
            }
        }
    }
    let state = &mut s.learn;
    match path {
        "accessibility" => {
            let name = world
                .resource::<UiFocus>()
                .state(s.window)
                .and_then(|v| v.focused)
                .and_then(|e| world.get::<UiKey>(e))
                .map_or("Outside this group", |key| match key.0.as_str() {
                    "increment" => "Action button",
                    "reset" => "Reset",
                    "demo-check" => "Notify",
                    "demo-name" => "Name",
                    _ => "Outside this group",
                });
            if state.focus != name {
                state.focus = name.into();
                return true;
            }
        }
        "shortcuts" => {
            let actions = world.resource::<UiActions>();
            let pending = actions.pending(s.window);
            let fired = actions
                .events
                .iter()
                .any(|a| a.window == s.window && a.context == "opacity" && a.id == "step");
            state.coarse ^= fired;
            let change = pending != state.pending;
            state.pending = pending;
            return fired || change;
        }
        "architecture" if state.phase < 1.5 => {
            let before = state.phase;
            state.phase = if s.reduced { 1.5 } else { state.phase + dt };
            return (before * 3.) as i32 != (state.phase * 3.) as i32;
        }
        "motion" if state.playing => {
            state.elapsed = if s.reduced { 2. } else { state.elapsed + dt };
            state.playing = state.elapsed < 2.;
            return true;
        }
        "performance" => {
            state.sample_time += dt;
            state.frames += 1;
            if state.sample_time >= 0.6 || (state.mounted == 0 && state.frames >= 2) {
                state.frame_ms = 1000. * state.sample_time / state.frames as f32;
                state.mounted = world.query::<&MountedRow>().iter(world).count();
                state.sample_time = 0.;
                state.frames = 0;
                return true;
            }
        }
        "invalidation" => {
            let dirty = world.resource::<bbui_core::UiDirty>();
            let now = [
                UiDirtyDomain::Layout,
                UiDirtyDomain::Paint,
                UiDirtyDomain::HitTest,
            ]
            .map(|d| dirty.generation(d));
            if state.last != [0; 3] && state.last != now && state.runs > 0 {
                state.changes = std::array::from_fn(|i| now[i].saturating_sub(state.last[i]));
                state.last = now;
                state.runs = 0;
                return true;
            }
            state.last = now;
        }
        _ => {}
    }
    false
}

pub fn gallery(s: &Site, c: &Skin, w: f32) -> Vec<N> {
    let mut out = vec![
        N::text_field_with_placeholder("Find an editor in any lesson", s.learn.filter.clone())
            .with_key("filter-lessons")
            .with_width(Fill(1.))
            .with_height(Px(42.)),
    ];
    let filter = s.learn.filter.to_lowercase();
    if !filter.is_empty() {
        for page in PAGES {
            for (id, title) in page.named_examples() {
                let label = if page.title == title {
                    title.to_owned()
                } else {
                    format!("{}  ·  {title}", page.title)
                };
                if label.to_lowercase().contains(&filter) || id.contains(&filter) {
                    out.push(
                        c.button(
                            &label,
                            &format!("edit-lesson|go:{}?example={id}", page.path),
                            true,
                        )
                        .with_width(Fill(1.))
                        .with_height(Px(40.)),
                    );
                }
            }
        }
        if out.len() == 1 {
            out.push(text("No matching examples", 15., c.muted));
        }
        return out;
    }
    let pages: Vec<_> = PAGES
        .iter()
        .filter(|p| {
            !matches!(
                p.path,
                "" | "feature-inventory"
                    | "getting-started"
                    | "widgets"
                    | "architecture"
                    | "foundations"
                    | "live-layout"
                    | "invalidation"
                    | "performance"
                    | "shortcuts"
                    | "accessibility"
                    | "world-space"
                    | "lcars"
                    | "eva"
                    | "ornament"
                    | "terminal"
                    | "assistant"
                    | "node-graph"
                    | "curves"
            )
        })
        .collect();
    let cols = if w > 850. {
        3
    } else if w > 560. {
        2
    } else {
        1
    };
    out.push(text(format!("{} components", pages.len()), 14., c.muted));
    for group in pages.chunks(cols) {
        let mut cells = Vec::new();
        for page in group {
            let thumb = match page.path {
                "inputs" => N::text_field_with_placeholder("Project name", "Garden"),
                "buttons" => row([
                    c.button("Add 1", "increment", true),
                    text(s.count().to_string(), 18., c.accent),
                ]),
                "modal-dialog" => c.button("Open dialog", "dialog", true),
                "selection" => N::checkbox("Auto save", true),
                "colors" => {
                    N::progress(0.85).with_progress_style(bbui::widgets::ProgressStyle::gradient([
                        c.accent, c.fg, c.muted,
                    ]))
                }
                "sliders" => N::slider_range("Opacity", 0.65, 0., 1., 0.01),
                "motion" => N::indeterminate_progress(),
                "effects" => text("Chromatic", 21., c.fg).with_text_effects(
                    bbui::widgets::UiTextEffects::gradient([c.accent, c.muted, c.fg, c.accent]),
                ),
                "theme" => c.button(
                    if s.light { "Dark mode" } else { "Light mode" },
                    "theme",
                    true,
                ),
                "collections" => N::choice_tabs(ChoiceTabs::new(["List", "Grid"], 0)),
                "layout" => row([
                    box_of([], c.accent, 0.)
                        .with_width(Px(36.))
                        .with_height(Px(18.)),
                    box_of([], c.line, 0.)
                        .with_width(Fill(1.))
                        .with_height(Px(18.)),
                ]),
                "workspace" => N::choice_tabs(ChoiceTabs::new(["Scene", "Layers"], 0)),
                "chrome" => row([
                    text("Editor", 14., c.fg),
                    text("–     □     ×", 14., c.muted),
                ]),
                "exact-numbers" => N::exact_i64("ID", 9007199254740993),
                "markdown" => Markdown::new("**Hello** from `BBUI`").view(w / cols as f32 - 45.),
                "commands" => N::menu(
                    "Navigate",
                    [
                        bbui::widgets::MenuEntry::command("inputs", "Text inputs"),
                        bbui::widgets::MenuEntry::command("selection", "Selection"),
                    ],
                ),
                "toasts" => text("Changes saved", 14., c.accent)
                    .with_padding(bbui_layout::UiEdges::all(10.))
                    .with_style(view::style(c.accent, c.selected, 14., 6.)),
                _ => N::element(examples::Signal(12)),
            }
            .with_width(Fill(1.))
            .with_height(Px(46.));
            cells.push(
                box_of(
                    [
                        text(page.section, 11., c.muted),
                        thumb,
                        c.button(page.title, &format!("lesson|go:{}", page.path), false)
                            .with_style(view::style(c.accent, c.selected, 14., 6.))
                            .with_height(Px(38.)),
                    ],
                    c.panel,
                    14.,
                )
                .with_width(Fill(1.))
                .with_key(format!("card:{}", page.path)),
            );
        }
        while cells.len() < cols {
            cells.push(N::column([]).with_width(Fill(1.)));
        }
        out.push(N::row(cells).with_gap(12.).with_width(Fill(1.)));
    }
    out
}

pub fn tracks(s: &Site, c: &Skin, w: f32) -> N {
    let t = (s.learn.elapsed / 1.6).clamp(0., 1.);
    let mut nodes = vec![c.button("Play transitions", "run-motion", true)];
    for (label, v) in [
        ("Linear", t),
        ("Ease", t * t * (3. - 2. * t)),
        (
            "Spring",
            if t == 1. {
                1.
            } else {
                1. - (-6. * t).exp() * (12. * t).cos()
            },
        ),
    ] {
        let track = (w - 110.).max(40.);
        nodes.push(row([
            text(label, 14., c.muted).with_width(Px(62.)),
            box_of([], c.accent, 0.)
                .with_height(Px(10.))
                .with_width(Px(8. + track * v * 0.83)),
        ]));
    }
    N::column(nodes).with_gap(10.)
}

// Rotate the surface in 3D, then perspective-divide into the element's viewport.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    yaw: f32,
    width: f32,
    height: f32,
    hits: usize,
    label: String,
    enabled: bool,
}
impl Surface {
    pub fn new(opts: Settings, hits: usize) -> Self {
        Self {
            yaw: opts.f("Yaw").to_radians(),
            width: opts.f("Panel width"),
            height: opts.f("Height"),
            hits,
            label: opts.text("Action").into(),
            enabled: opts.yes("Enabled"),
        }
    }
    fn project(&self, b: Rect, x: f32, y: f32) -> [f32; 2] {
        let point =
            Quat::from_rotation_y(self.yaw) * Vec3::new(x * self.width, y * self.height, 0.);
        let scale =
            (b.width / self.width).min(b.height / self.height) * 0.68 * 380. / (380. - point.z);
        [
            b.x + b.width * 0.5 + point.x * scale,
            b.y + b.height * 0.5 + point.y * scale,
        ]
    }
    pub fn hit(&self, b: Rect, p: [f32; 2]) -> bool {
        let [left, _] = self.project(b, -0.5, 0.);
        let [right, _] = self.project(b, 0.5, 0.);
        let top = self.project(b, -0.5, -0.5)[1];
        let edge = self.project(b, 0.5, -0.5)[1];
        let y = top + (edge - top) * (p[0] - left) / (right - left);
        self.enabled
            && (left..=right).contains(&p[0])
            && p[1] >= y
            && p[1] <= 2. * b.y + b.height - y
    }
}
impl bbui::widgets::Element for Surface {
    fn measure(&self) -> [f32; 2] {
        [320., 240.]
    }
    fn focusable(&self) -> bool {
        true
    }
    fn paint(&self, b: Rect, theme: &Theme) -> Vec<Primitive> {
        let mut lines = vec![];
        for i in 0..=10 {
            let t = i as f32 / 10. - 0.5;
            let edge = i == 0 || i == 10;
            for (a, z) in [((t, -0.5), (t, 0.5)), ((-0.5, t), (0.5, t))] {
                lines.push(Primitive::Line {
                    from: self.project(b, a.0, a.1),
                    to: self.project(b, z.0, z.1),
                    width: if edge { 2. } else { 1. },
                    color: if edge { theme.accent } else { theme.border },
                });
            }
        }
        lines.push(Primitive::Text {
            origin: [b.x + b.width * 0.5 - 44., b.y + b.height * 0.5 - 10.],
            text: format!("{}   {}", self.label, self.hits),
            color: theme.text,
        });
        lines
    }
}
