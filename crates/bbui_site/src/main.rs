//! Single-window BBUI documentation application.
mod browser;
mod catalog;
mod document;
mod examples;
mod learn;
mod player;
mod playground;
use bbui::widgets::ProgressStyle;
mod view;

use bbui::{
    prelude::*,
    widgets::{TextField, WidgetEvent},
};
use bbui_core::{UiFocus, UiKey};
use bbui_layout::{Rect, UiLayoutResult, UiScroll};
use bbui_ornament::*;
use bevy::{prelude::*, window::PrimaryWindow};
use catalog::{PAGES, page};
use std::collections::HashMap;

#[derive(Resource)]
struct Site {
    github_icon: u64,
    expanded: std::collections::HashSet<String>,
    learn: learn::LessonState,
    window: Entity,
    root: Entity,
    focus_search: bool,
    size: Vec2,
    path: String,
    light: bool,
    drawer: bool,
    query: String,
    selected: usize,
    active: Option<String>,
    last_scroll: Option<f32>,
    counts: HashMap<String, usize>,
    player: player::Player,
    demos: playground::Playgrounds,
    list: VirtualList<usize>,
    anchors: examples::AnchorDemo,
    scale_up: bool,
    waiting: bool,
    timed_out: bool,
    chat: bbui::widgets::assistant::ConversationView,
    toasts: ToastCenter,
    positions: HashMap<String, f32>,
    pending: Option<String>,
    artwork: HashMap<&'static str, Handle<OrnamentMaterial>>,
    elapsed: f32,
    reduced: bool,
}
impl Site {
    fn count(&self) -> usize {
        self.counts.get(self.current()).copied().unwrap_or_default()
    }
    fn current(&self) -> &str {
        self.path.split('/').next().unwrap_or_default()
    }
    fn art(&self, id: &str) -> Ornament {
        let opt = self.demos.settings(self.current(), id);
        let palette = match opt.text("Palette") {
            "Plum" => Palette::Plum,
            "Linen" => Palette::Linen,
            "Lagoon" => Palette::Lagoon,
            "Ember" => Palette::Ember,
            "Iris" => Palette::Iris,
            "Moss" => Palette::Moss,
            _ => Palette::Original,
        };
        let stage = match opt.text("Stage") {
            "Seeds" => Stage::Seeds,
            "Cells" => Stage::Cells,
            "Branches" => Stage::Branches,
            "Placement" => Stage::Placement,
            _ => Stage::Finished,
        };
        let base = Ornament {
            seed: opt.n("Seed") as u32,
            density: opt.f("Density"),
            growth: opt.f("Growth %") / 100.,
            ..default()
        };
        if id == "stages" {
            return Ornament {
                stage,
                design: Design::Verdant,
                palette: Palette::Plum,
                branching: opt.f("Branching %") / 100.,
                curvature: opt.f("Curvature %") / 100.,
                ..base
            };
        }
        if id == "circuit" {
            return Ornament {
                design: Design::Circuit,
                palette,
                flowers: opt.f("Flowers %") / 100.,
                stroke: opt.f("Stroke ×100") / 100.,
                hue: opt.f("Hue °") / 360.,
                ..base
            };
        }
        let growth = if self.reduced {
            1.
        } else {
            (self.elapsed * 1000. / opt.f("Duration ms")).min(1.)
        };
        Ornament {
            design: match opt.text("Design") {
                "Gilded" => Design::Gilded,
                "Porcelain" => Design::Porcelain,
                "Circuit" => Design::Circuit,
                "Nocturne" => Design::Nocturne,
                "Illuminated" => Design::Illuminated,
                _ => Design::Verdant,
            },
            palette: if self.current().is_empty() {
                Palette::Lagoon
            } else {
                palette
            },
            stage,
            seed: opt.n("Seed") as u32,
            density: opt.f("Density"),
            flowers: opt.f("Flowers %") / 100.,
            curvature: opt.f("Curvature %") / 100.,
            branching: opt.f("Branching %") / 100.,
            hue: opt.f("Hue °") / 360.,
            stroke: opt.f("Stroke ×100") / 100.,
            growth: growth * opt.f("Growth %") / 100.,
            seconds: self.elapsed,
            pointer: None,
        }
    }
    fn page_size(&self) -> usize {
        ((self.size.y - 230.) / 135.).floor().clamp(1., 10.) as usize
    }
    fn results(&self) -> SearchResults {
        let mut results = SearchResults::find(
            &self.query,
            PAGES.iter().map(|p| (p.path, p.title, p.section, p.source)),
        );
        for hit in &mut results.hits {
            hit.key.insert_str(0, "go:");
        }
        results.select(self.selected);
        results
    }
}
fn background(light: bool) -> ClearColor {
    ClearColor(if light {
        Color::srgb(0.98, 0.99, 0.99)
    } else {
        Color::srgb(0.031, 0.055, 0.105)
    })
}
fn register_github_icon(world: &mut World) -> Result<u64> {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let mask = include_bytes!(concat!(env!("OUT_DIR"), "/github.alpha"));
    let pixels = mask.iter().flat_map(|&a| [255, 255, 255, a]).collect();
    let image = Image::new(
        Extent3d {
            width: 120,
            height: 120,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );
    let handle = world.resource_mut::<Assets<Image>>().add(image);
    let mut registry = world.resource_mut::<bbui_render::ImageRegistry>();
    let id = registry.allocate_id().ok_or("no image IDs available")?;
    registry.insert(id, handle);
    Ok(id)
}
fn setup(world: &mut World) -> Result {
    world.spawn(Camera2d);
    let (window, state) = world
        .query_filtered::<(Entity, &Window), With<PrimaryWindow>>()
        .single(world)?;
    let size = state.resolution.size();
    let mut demos = playground::Playgrounds::default();
    demos.open_home();
    demos.set_light(browser::theme(None));
    let path = demos.route(browser::route());
    let artwork = ["ornament", "stages", "circuit"]
        .into_iter()
        .map(|id| {
            (
                id,
                world
                    .resource_mut::<Assets<OrnamentMaterial>>()
                    .add(OrnamentMaterial::from(Ornament::default())),
            )
        })
        .collect();
    let light = demos.settings("", "signal").yes("Theme");
    let mut site = Site {
        github_icon: register_github_icon(world)?,
        player: player::Player::new(world, &demos, light),
        expanded: default(),
        learn: default(),
        window,
        root: window,
        focus_search: false,
        size,
        path,
        artwork,
        light,
        drawer: false,
        query: String::new(),
        selected: 0,
        active: None,
        last_scroll: None,
        counts: default(),
        demos,
        scale_up: false,
        waiting: false,
        timed_out: false,
        list: VirtualList::items(0..10000, 46.).with_key(|i| *i),
        anchors: examples::AnchorDemo::new(),
        chat: examples::conversation(),
        toasts: ToastCenter::default(),
        positions: default(),
        pending: None,
        elapsed: 0.,
        reduced: browser::reduced(),
    };
    world.insert_resource(background(site.light));
    view::prepare(&mut site);
    let tree = WidgetTree::new(site.view());
    site.root = ViewMount::mount(world, tree, None)
        .map_err(|e| format!("{e:?}"))?
        .0;
    world.entity_mut(site.root).insert(UiLayoutRoot::new(
        window,
        Rect::new(0., 0., size.x, size.y),
        1.,
    ));
    site.pending = Some(site.path.clone());
    examples::mount_sessions(world, &site);
    world.insert_resource(UiReducedMotion(site.reduced));
    let mount = ViewMount(site.root);
    site.bind(world, mount);
    Ok(())
}
fn restore(world: &mut World, site: &mut Site) {
    if let Some(key) = &site.demos.jump {
        if let Some(body) = ViewMount(site.root).keyed(world, "reading")
            && let Some(target) = ViewMount(site.root).keyed(world, key)
            && ScrollAnchor::jump(world, body, target, 12.).is_some()
        {
            site.demos.jump = None;
            site.pending = None;
        }
        return;
    }
    let Some(path) = site.pending.as_ref() else {
        return;
    };
    let Some(body) = ViewMount(site.root).keyed(world, "reading") else {
        return;
    };
    if let Some((_, anchor)) = path.split_once('/')
        && let Some(e) = ViewMount(site.root).keyed(world, &format!("section:{anchor}"))
    {
        if ScrollAnchor::jump(world, body, e, 16.).is_none() {
            return;
        }
    } else if let Some(mut scroll) = world.get_mut::<UiScroll>(body) {
        scroll.offset[1] = site.positions.get(path).copied().unwrap_or_default();
    }
    site.pending = None;
}
impl ViewModel for Site {
    const CONTINUOUS: bool = true;
    fn view(&self) -> WidgetNode {
        view::tree(self).root
    }
    fn update(frame: ViewFrame<Self>) -> bool {
        frame.scope(|s, world, events| {
            let restoring = s.pending.is_some();
            restore(world, s);
            let Some(window) = world.get::<Window>(s.window) else {
                return false;
            };
            let size = window.resolution.size();
            let mut redraw = size != s.size;
            s.size = size;
            let dt = if window.focused {
                world.resource::<Time>().delta_secs()
            } else {
                0.
            };

            let keys = world.resource::<ButtonInput<KeyCode>>();
            let ctrl = keys.any_pressed([
                KeyCode::ControlLeft,
                KeyCode::ControlRight,
                KeyCode::SuperLeft,
                KeyCode::SuperRight,
            ]);
            let mut focus = browser::shortcut()
                || ctrl && keys.any_just_pressed([KeyCode::KeyK, KeyCode::KeyF]);
            if keys.just_pressed(KeyCode::Escape) && (s.drawer || !s.query.is_empty()) {
                s.drawer = false;
                s.query.clear();
                redraw = true;
            }
            let raw = browser::route();
            redraw |= s.demos.route_changed(&raw);
            let mut next = s.demos.route(raw);
            if !cfg!(target_arch = "wasm32") {
                next = s.path.clone();
            }
            let mut go = None;
            let actions = world.resource::<UiActions>();
            let anchor_action = actions
                .events
                .iter()
                .find(|a| a.window == s.window && a.context == "selection-demo")
                .map(|a| a.id.clone());
            if actions
                .events
                .iter()
                .any(|a| a.window == s.window && a.context == "practice" && a.id == "run")
                && s.demos.settings(s.current(), "keycap").yes("Enabled")
            {
                let page = s.current().to_owned();
                *s.learn.key_runs.entry(page).or_default() += 1;
                redraw = true;
            }
            if s.current() == "live-layout" {
                let waiting = actions.pending(s.window);
                let completed = actions
                    .events
                    .iter()
                    .any(|a| a.window == s.window && a.context == "live-layout" && a.id == "scale");
                if waiting != s.waiting || completed {
                    s.timed_out = s.waiting
                        && !waiting
                        && !completed
                        && window.focused
                        && keys.get_just_pressed().next().is_none();
                    s.waiting = waiting;
                    s.scale_up ^= completed;
                    redraw = true;
                }
            }
            for action in &actions.events {
                if action.window != s.window
                    || action.context != "site.search"
                    || s.query.is_empty()
                {
                    continue;
                }
                let mut results = s.results();
                match action.id.as_str() {
                    "next" | "previous" => {
                        results.select(if action.id == "next" {
                            s.selected + 1
                        } else {
                            s.selected.saturating_sub(1)
                        });
                        s.selected = results.selected;
                        redraw = true;
                    }
                    "open" => {
                        go = results
                            .current()
                            .and_then(|hit| hit.key.strip_prefix("go:"))
                            .map(str::to_owned)
                    }
                    _ => {}
                }
            }
            redraw |= learn::tick(world, s, dt);

            if s.current() == "toasts" {
                let before = s.toasts.generation();
                s.toasts.advance(std::time::Duration::from_secs_f32(dt));
                redraw |= before != s.toasts.generation();
            }
            for event in events {
                if s.demos.handle(world, &event) {
                    if let Some(id) = s.demos.reset.take() {
                        let page = s.current().to_owned();
                        match id.as_str() {
                            "signal" => s.player.reset(),
                            "action" => {
                                s.learn.pinned.remove(&page);
                            }
                            "hint" => {
                                s.learn.favorites.remove(&page);
                            }
                            "keycap" => {
                                s.learn.key_runs.remove(&page);
                            }
                            "shortcuts" => {
                                s.learn.coarse = false;
                                s.learn.pending = false;
                                s.scale_up = false;
                                s.waiting = false;
                                s.timed_out = false;
                            }
                            "selection-identity" => s.anchors = examples::AnchorDemo::new(),
                            "assistant" => s.chat = examples::conversation(),
                            "toasts" => s.toasts = ToastCenter::default(),
                            "workspace" => {
                                world.remove_resource::<Workspace>();
                            }
                            "foundations" | "performance" => {
                                s.list = VirtualList::items(0..10000, 46.).with_key(|i| *i)
                            }
                            "ornament" | "eva" => s.elapsed = 0.,
                            "motion" => {
                                s.learn.elapsed = 0.;
                                s.learn.playing = false;
                            }
                            "invalidation" => {
                                s.learn.steps = 0;
                                s.learn.runs = 0;
                                s.learn.changes = [0; 3];
                            }
                            "buttons" | "layout" | "accessibility" | "theme" | "lcars"
                            | "world-space" | "architecture" | "widget-packages" => {
                                s.counts.remove(&page);
                                s.learn.phase = 0.;
                            }
                            _ => {}
                        }
                    }
                    if s.current() == "assistant" {
                        use bbui_style::{UiStyleProperty as P, UiStyleValue as V};
                        let opts = s.demos.settings("assistant", "assistant");
                        let mut appearance =
                            bbui::widgets::assistant::AssistantAppearance::default();
                        appearance
                            .assistant
                            .set(P::CornerRadius, V::Scalar(opts.f("Reply radius")));
                        appearance
                            .user
                            .set(P::CornerRadius, V::Scalar(opts.f("User radius")));
                        appearance
                            .assistant
                            .set(P::BorderWidth, V::Scalar(opts.f("Border")));
                        s.chat.set_appearance(appearance);
                    }
                    redraw = true;
                    continue;
                }
                if s.current() == "toasts" && s.toasts.handle_widget_event(world, &event).is_some()
                {
                    redraw = true;
                    continue;
                }
                if s.current() == "assistant" {
                    use bbui::widgets::assistant::{
                        ConversationAction, GeneratedCatalog, MessageRole,
                    };
                    let rev = s.chat.revision;
                    if let Some(ConversationAction::Send { text, .. }) =
                        s.chat
                            .route_event(world, &event, &GeneratedCatalog::default())
                    {
                        examples::message(&mut s.chat, MessageRole::User, text);
                        examples::message(
                            &mut s.chat,
                            MessageRole::Assistant,
                            s.demos
                                .settings("assistant", "assistant")
                                .text("Reply")
                                .into(),
                        );
                    }
                    redraw |= s.chat.revision != rev;
                }
                if let WidgetEvent::MenuCommand { command_id, .. } = &event
                    && page(command_id).is_some()
                {
                    go = Some(command_id.clone());
                    continue;
                }
                let target = match event {
                    WidgetEvent::TextChanged { target, .. }
                    | WidgetEvent::Activated { target }
                    | WidgetEvent::ValueChanged { target, .. } => target,
                    _ => continue,
                };
                if let Some(link) = world.get::<Hyperlink>(target) {
                    let dest = document::link(s.current(), &link.destination);
                    if let Some(url) = dest.strip_prefix("url:") {
                        browser::open(url);
                    } else if let Some(path) = dest.strip_prefix("go:") {
                        go = Some(path.into());
                    }
                    continue;
                }
                let Some(key) = world.get::<UiKey>(target).map(|k| k.0.clone()) else {
                    continue;
                };
                let action = key
                    .split_once('|')
                    .map_or(key.as_str(), |(_, action)| action);
                if action.starts_with("detail:") {
                    if !s.expanded.remove(action) {
                        s.expanded.insert(action.to_string());
                    }
                    redraw = true;
                    continue;
                }
                if s.learn.action(world, target, action) {
                    redraw = true;
                    continue;
                }
                match action {
                    "query" => {
                        if let Some(field) = world.get::<TextField>(target) {
                            s.query = field.text.clone();
                            s.selected = 0;
                            redraw = true;
                        }
                    }
                    "search" => focus = true,
                    "previous-results" => {
                        s.selected = s.selected.saturating_sub(s.page_size());
                        redraw = true;
                    }
                    "next-results" => {
                        s.selected = (s.selected + s.page_size())
                            .min(s.results().hits.len().saturating_sub(1));
                        redraw = true;
                    }
                    "menu" => {
                        s.drawer = !s.drawer;
                        redraw = true;
                    }
                    "audio" => {
                        s.player.toggle();
                        redraw = true;
                    }
                    "theme" => {
                        s.demos.set_light(!s.light);
                        redraw = true;
                    }
                    "key-action" => {
                        let page = s.current().to_owned();
                        *s.learn.key_runs.entry(page).or_default() += 1;
                        redraw = true;
                    }
                    "pin" | "favorite" => {
                        let page = s.current().to_owned();
                        let active = if action == "pin" {
                            &mut s.learn.pinned
                        } else {
                            &mut s.learn.favorites
                        };
                        if !active.remove(&page) {
                            active.insert(page);
                        }
                        redraw = true;
                    }
                    "increment" => {
                        s.learn.phase = 0.;
                        let page = s.current().to_owned();
                        let step = match page.as_str() {
                            "lcars" => s.demos.settings(&page, "lcars").n("Scans per tap"),
                            "feature-inventory" | "layout" | "accessibility" | "theme"
                            | "architecture" | "world-space" | "widget-packages" => 1,
                            _ => s.demos.settings(&page, "buttons").n("Increment"),
                        };
                        *s.counts.entry(page).or_default() += step as usize;
                        redraw = true;
                    }
                    "reset" => {
                        let page = s.current().to_owned();
                        s.counts.remove(&page);
                        redraw = true;
                    }
                    "replay" => s.elapsed = 0.,
                    "notify" => {
                        let opts = s.demos.settings("toasts", "toasts");
                        let severity = match opts.text("Severity") {
                            "Warning" => ToastSeverity::Warning,
                            "Error" => ToastSeverity::Error,
                            "Info" => ToastSeverity::Info,
                            _ => ToastSeverity::Success,
                        };
                        let lifetime = if opts.yes("Persistent") {
                            ToastLifetime::Persistent
                        } else {
                            ToastLifetime::For(std::time::Duration::from_secs(
                                opts.n("Seconds") as u64
                            ))
                        };
                        s.toasts.post(
                            s.window,
                            severity,
                            Some(opts.text("Title").into()),
                            opts.text("Message"),
                            lifetime,
                        );
                        redraw = true;
                    }
                    "dialog" => {
                        let opts = s.demos.settings("modal-dialog", "modal-dialog");
                        let mut dialog = ModalDialog::new(
                            opts.text("Title"),
                            opts.text("Message"),
                            [
                                ModalAction::new("save", opts.text("Confirm")),
                                ModalAction::new("cancel", "Cancel"),
                                ModalAction::new("discard", "Discard"),
                            ]
                            .into_iter()
                            .take(opts.n("Actions") as usize)
                            .collect(),
                        )
                        .with_escape_dismissal(opts.yes("Escape"));
                        dialog.full_screen = opts.yes("Full screen");
                        if let Err(e) = dialog.show(world, s.window) {
                            warn!("{e:?}");
                        }
                    }
                    _ => {
                        if let Some(dest) = action.strip_prefix("go:") {
                            go = Some(dest.to_owned());
                        } else if let Some(url) = action.strip_prefix("url:") {
                            browser::open(url);
                        } else if let Some(design) = action.strip_prefix("design:") {
                            s.demos.choose("ornament", "ornament", "Design", design);
                            s.elapsed = 0.;
                            redraw = true;
                        }
                    }
                }
            }
            if focus {
                s.drawer = true;
                redraw = true;
            }
            if let Some(path) = go {
                browser::go(&path);
                next = s.demos.route(path);
                s.drawer = false;
                s.query.clear();
                redraw = true;
            }
            if next != s.path {
                if s.query.is_empty()
                    && let Some(e) = ViewMount(s.root).keyed(world, "reading")
                    && let Some(scroll) = world.get::<UiScroll>(e)
                {
                    s.positions.insert(s.path.clone(), scroll.offset[1]);
                }
                s.path = next;
                s.active = None;
                s.last_scroll = None;
                s.pending = Some(s.path.clone());
                s.elapsed = 0.;
                s.drawer = false;
                s.query.clear();
                redraw = true;
            }
            if !s.query.is_empty()
                && let Some(body) = ViewMount(s.root).keyed(world, "reading")
                && redraw
                && let Some(mut scroll) = world.get_mut::<UiScroll>(body)
            {
                scroll.offset[1] = 0.;
            }
            if !restoring
                && s.pending.is_none()
                && ViewMount(s.root).keyed(world, "outline").is_some()
                && !s.current().is_empty()
                && s.query.is_empty()
                && let Some(body) = ViewMount(s.root).keyed(world, "reading")
                && let Some(scroll) = world.get::<UiScroll>(body)
                && (redraw || s.last_scroll != Some(scroll.offset[1]))
            {
                s.last_scroll = Some(scroll.offset[1]);
                let active = ScrollAnchor::current(world, body, "section:", 24.);
                if s.active != active {
                    s.active = active;
                    redraw = true;
                }
            }
            if s.current() == "foundations"
                && let Some(action) = anchor_action
            {
                redraw |= s.anchors.apply(world, s.root, &action);
            }
            let light = s.demos.settings("", "signal").yes("Theme");
            if s.light != light {
                s.light = light;
                browser::theme(Some(light));
                world.insert_resource(background(light));
                redraw = true;
            }
            redraw |= player::update(world, s, dt);

            s.focus_search = focus;
            if redraw {
                view::prepare(s);
            }
            redraw
        })
    }
    fn refresh(frame: ViewFrame<Self>) -> Result<(), bbui::widgets::WidgetTreeError> {
        frame.scope(|site, world, _| {
            view::tree(site).reconcile(world, site.root)?;
            examples::mount_sessions(world, site);
            if std::mem::take(&mut site.focus_search)
                && let Some(input) = ViewMount(site.root).keyed(world, "query")
            {
                world
                    .resource_mut::<UiFocus>()
                    .state_mut(site.window)
                    .focused = Some(input);
            }
            Ok(())
        })
    }
    fn after_frame(frame: ViewFrame<Self>) {
        frame.scope(|s, world, _| {
            let Some(window) = world.get::<Window>(s.window) else {
                return;
            };
            let size = s.size;
            let dt = if window.focused {
                world.resource::<Time>().delta_secs()
            } else {
                0.
            };
            let cursor = window.cursor_position();
            if s.current() == "ornament" {
                for (&id, handle) in &s.artwork {
                    let Some(e) = ViewMount(s.root).keyed(world, &format!("art:{id}")) else {
                        continue;
                    };
                    let Some(rect) = world.get::<UiLayoutResult>(e).map(|l| l.rect) else {
                        continue;
                    };
                    if rect.y + rect.height <= 64. || rect.y >= size.y {
                        continue;
                    }
                    if id == "ornament" {
                        s.elapsed += dt;
                    }
                    let mut art = s.art(id);
                    art.pointer = cursor
                        .filter(|_| s.demos.settings(s.current(), id).yes("Pointer"))
                        .map(|p| {
                            (p - Vec2::new(rect.x, rect.y)) / Vec2::new(rect.width, rect.height)
                        })
                        .filter(|p| p.min_element() >= 0. && p.max_element() <= 1.);
                    let mut assets = world.resource_mut::<Assets<OrnamentMaterial>>();
                    if let Some(m) = assets.get(handle) {
                        let next = m.updated_for_size(art, Vec2::new(rect.width, rect.height));
                        if next != *m
                            && let Some(mut m) = assets.get_mut(handle)
                        {
                            *m = next;
                        }
                    }
                }
            }
            if s.current() == "eva" && !s.reduced {
                for (mut wave, rect) in world
                    .query::<(&mut bbui_eva::waveform::EvaWaveform, &UiLayoutResult)>()
                    .iter_mut(world)
                {
                    if !wave.paused && rect.rect.y + rect.rect.height > 64. && rect.rect.y < size.y
                    {
                        let _ = wave.advance(dt);
                    }
                }
                for (mut coil, rect) in world
                    .query::<(&mut bbui_eva::solenoid::EvaSolenoidGraph, &UiLayoutResult)>()
                    .iter_mut(world)
                {
                    if !coil.paused && rect.rect.y + rect.rect.height > 64. && rect.rect.y < size.y
                    {
                        let _ = coil.advance(dt);
                    }
                }
            }
            if s.current() == "eva"
                && !s.reduced
                && s.demos.settings("eva", "eva").yes("Animate")
                && let Some(e) = ViewMount(s.root).keyed(world, "field")
                && world
                    .get::<UiLayoutResult>(e)
                    .is_some_and(|r| r.rect.y + r.rect.height > 64. && r.rect.y < size.y)
            {
                s.elapsed += dt;
                for mut field in world
                    .query::<&mut bbui_eva::hex_field::EvaHexField>()
                    .iter_mut(world)
                {
                    let opts = s.demos.settings("eva", "eva");
                    field.animation_seconds = s.elapsed * opts.f("Speed %") / 100.;
                    field.progress = (opts.f("Progress %") / 100.
                        + 0.23 * (field.animation_seconds * 0.8).sin())
                    .clamp(0., 1.);
                }
            }
        });
    }
}
fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.06, 0.07, 0.10)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI".into(),
                resolution: (1360, 850).into(),
                #[cfg(target_arch = "wasm32")]
                canvas: Some("#bbui".into()),
                #[cfg(target_arch = "wasm32")]
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            BbuiPlugin,
            bbui::UiInspectorPlugin,
            OrnamentPlugin,
            player::install,
            bbui_eva::EvaPlugin,
            bbui_lcars::LcarsPlugin,
        ))
        .register_element::<examples::Signal>()
        .register_element::<learn::Surface>()
        .add_systems(Startup, setup)
        .register_view::<Site>()
        .run();
}
