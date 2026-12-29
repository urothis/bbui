//! Single-window BBUI documentation application.
mod browser;
mod catalog;
mod document;
mod examples;
mod playground;
mod view;

use bbui::{
    prelude::*,
    widgets::{TextField, WidgetEvent, WidgetEventQueue},
};
use bbui_core::{UiFocus, UiKey};
use bbui_layout::{Rect, UiLayoutResult, UiScroll};
use bbui_ornament::*;
use bevy::{prelude::*, window::PrimaryWindow};
use catalog::{PAGES, page};
use std::collections::HashMap;

#[derive(Resource)]
struct Site {
    window: Entity,
    root: Entity,
    size: Vec2,
    path: String,
    light: bool,
    drawer: bool,
    query: String,
    selected: usize,
    active: Option<String>,
    last_scroll: Option<f32>,
    counts: HashMap<String, usize>,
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
    design: Design,
    handle: Handle<OrnamentMaterial>,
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
    fn art(&self) -> Ornament {
        Ornament {
            design: if self.current().is_empty() {
                Design::Verdant
            } else {
                self.design
            },
            palette: if self.current().is_empty() {
                Palette::Lagoon
            } else {
                Palette::Original
            },
            density: self.demos.value(self.current(), "ornament") as f32,
            stroke: 1.,
            seconds: self.elapsed,
            growth: if self.reduced {
                1.
            } else {
                (self.elapsed / 2.7).min(1.)
            },
            ..default()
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
        Color::srgb(0.055, 0.075, 0.102)
    })
}
fn setup(world: &mut World) -> Result {
    world.spawn(Camera2d);
    let (window, state) = world
        .query_filtered::<(Entity, &Window), With<PrimaryWindow>>()
        .single(world)?;
    let size = state.resolution.size();
    let path = browser::route();
    let handle = world
        .resource_mut::<Assets<OrnamentMaterial>>()
        .add(OrnamentMaterial::from(Ornament::default()));
    let mut site = Site {
        window,
        root: window,
        size,
        path,
        handle,
        light: browser::theme(None),
        drawer: false,
        query: String::new(),
        selected: 0,
        active: None,
        last_scroll: None,
        counts: default(),
        demos: default(),
        scale_up: false,
        waiting: false,
        timed_out: false,
        list: VirtualList::items(0..10000, 46.).with_key(|i| *i),
        anchors: examples::AnchorDemo::new(),
        chat: examples::conversation(),
        toasts: ToastCenter::default(),
        positions: default(),
        pending: None,
        design: Design::Verdant,
        elapsed: 0.,
        reduced: browser::reduced(),
    };
    world.insert_resource(background(site.light));
    let tree = view::tree(&mut site);
    site.root = tree.spawn(world, None).map_err(|e| format!("{e:?}"))?;
    world.entity_mut(site.root).insert(UiLayoutRoot::new(
        window,
        Rect::new(0., 0., size.x, size.y),
        1.,
    ));
    site.pending = Some(site.path.clone());
    examples::mount_sessions(world, &site);
    world.insert_resource(site);
    Ok(())
}
fn keyed(world: &mut World, k: &str) -> Option<Entity> {
    world
        .query::<(Entity, &UiKey)>()
        .iter(world)
        .find_map(|(e, key)| (key.0 == k).then_some(e))
}
fn restore(world: &mut World, site: &mut Site) {
    let Some(path) = site.pending.as_ref() else {
        return;
    };
    let Some(body) = keyed(world, "reading") else {
        return;
    };
    if let Some((_, anchor)) = path.split_once('/')
        && let Some(e) = keyed(world, &format!("section:{anchor}"))
    {
        if ScrollAnchor::jump(world, body, e, 16.).is_none() {
            return;
        }
    } else if let Some(mut scroll) = world.get_mut::<UiScroll>(body) {
        scroll.offset[1] = site.positions.get(path).copied().unwrap_or_default();
    }
    site.pending = None;
}
fn update(world: &mut World) {
    world.resource_scope(|world, mut state: Mut<Site>| update_site(world, &mut state));
}
fn update_site(world: &mut World, s: &mut Site) {
    let restoring = s.pending.is_some();
    restore(world, s);
    let Some(window) = world.get::<Window>(s.window) else {
        return;
    };
    let size = window.resolution.size();
    let mut redraw = size != s.size;
    s.size = size;
    let dt = if window.focused {
        world.resource::<Time>().delta_secs()
    } else {
        0.
    };
    let cursor = window.cursor_position();
    let keys = world.resource::<ButtonInput<KeyCode>>();
    let ctrl = keys.any_pressed([
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ]);
    let mut focus =
        browser::shortcut() || ctrl && keys.any_just_pressed([KeyCode::KeyK, KeyCode::KeyF]);
    if keys.just_pressed(KeyCode::Escape) && (s.drawer || !s.query.is_empty()) {
        s.drawer = false;
        s.query.clear();
        redraw = true;
    }
    let mut next = browser::route();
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
        if action.window != s.window || action.context != "site.search" || s.query.is_empty() {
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
    let events = world.resource_mut::<WidgetEventQueue>().take();
    if s.current() == "toasts" {
        let before = s.toasts.generation();
        s.toasts.advance(std::time::Duration::from_secs_f32(dt));
        redraw |= before != s.toasts.generation();
    }
    for event in events {
        if s.demos.handle(world, &event) {
            redraw = true;
            continue;
        }
        if s.current() == "toasts" && s.toasts.handle_widget_event(world, &event).is_some() {
            redraw = true;
            continue;
        }
        if s.current() == "assistant" {
            use bbui::widgets::assistant::{ConversationAction, GeneratedCatalog, MessageRole};
            let rev = s.chat.revision;
            if let Some(ConversationAction::Send { text, .. }) =
                s.chat
                    .route_event(world, &event, &GeneratedCatalog::default())
            {
                examples::message(&mut s.chat, MessageRole::User, text);
                examples::message(&mut s.chat,MessageRole::Assistant,"Received locally. This example uses a **recorded reply** and sends nothing to a server.".into());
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
                s.selected =
                    (s.selected + s.page_size()).min(s.results().hits.len().saturating_sub(1));
                redraw = true;
            }
            "menu" => {
                s.drawer = !s.drawer;
                redraw = true;
            }
            "theme" => {
                s.light = !s.light;
                browser::theme(Some(s.light));
                world.insert_resource(background(s.light));
                redraw = true;
            }
            "increment" => {
                let page = s.current().to_owned();
                let step = match page.as_str() {
                    "lcars" => s.demos.value(&page, "lcars"),
                    "accessibility" | "theme" | "architecture" | "world-space"
                    | "widget-packages" => 1,
                    _ => s.demos.value(&page, "buttons"),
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
                s.toasts.post(
                    s.window,
                    ToastSeverity::Success,
                    Some("Export".into()),
                    "Preview saved",
                    ToastLifetime::For(std::time::Duration::from_secs(
                        s.demos.value("toasts", "toasts") as u64,
                    )),
                );
                redraw = true;
            }
            "dialog" => {
                if let Err(e) = ModalDialog::new(
                    "Save changes?",
                    "Try Tab to move focus or Escape to dismiss.",
                    [
                        ModalAction::new("save", "Save"),
                        ModalAction::new("cancel", "Cancel"),
                        ModalAction::new("discard", "Discard"),
                    ]
                    .into_iter()
                    .take(s.demos.value("modal-dialog", "modal-dialog") as usize)
                    .collect(),
                )
                .show(world, s.window)
                {
                    warn!("{e:?}");
                }
            }
            _ => {
                if let Some(dest) = action.strip_prefix("go:") {
                    go = Some(dest.to_owned());
                } else if let Some(url) = action.strip_prefix("url:") {
                    browser::open(url);
                } else if let Some(design) = action.strip_prefix("design:") {
                    s.design = match design {
                        "Gilded" => Design::Gilded,
                        "Porcelain" => Design::Porcelain,
                        "Circuit" => Design::Circuit,
                        "Nocturne" => Design::Nocturne,
                        "Illuminated" => Design::Illuminated,
                        _ => Design::Verdant,
                    };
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
        next = path;
        s.drawer = false;
        s.query.clear();
        redraw = true;
    }
    if next != s.path {
        if s.query.is_empty()
            && let Some(e) = keyed(world, "reading")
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
        && let Some(body) = keyed(world, "reading")
        && redraw
        && let Some(mut scroll) = world.get_mut::<UiScroll>(body)
    {
        scroll.offset[1] = 0.;
    }
    if !restoring
        && s.pending.is_none()
        && keyed(world, "outline").is_some()
        && !s.current().is_empty()
        && s.query.is_empty()
        && let Some(body) = keyed(world, "reading")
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
        redraw |= s.anchors.apply(world, &action);
    }
    if redraw {
        let tree = view::tree(s);
        if let Err(e) = tree.reconcile(world, s.root) {
            error!("site reconciliation {e:?}");
        }
        examples::mount_sessions(world, s);
        if focus && let Some(input) = keyed(world, "query") {
            world.resource_mut::<UiFocus>().state_mut(s.window).focused = Some(input);
        }
    }
    if matches!(s.current(), "" | "ornament")
        && let Some(e) = keyed(world, "art")
        && let Some(layout) = world.get::<UiLayoutResult>(e)
    {
        let rect = layout.rect;
        if rect.y + rect.height > 64. && rect.y < size.y {
            s.elapsed += dt;
            let mut art = s.art();
            art.pointer = cursor
                .map(|p| (p - Vec2::new(rect.x, rect.y)) / Vec2::new(rect.width, rect.height))
                .filter(|p| p.min_element() >= 0. && p.max_element() <= 1.);
            let mut assets = world.resource_mut::<Assets<OrnamentMaterial>>();
            if let Some(m) = assets.get(&s.handle) {
                let next = m.updated_for_size(art, Vec2::new(rect.width, rect.height));
                if next != *m
                    && let Some(mut m) = assets.get_mut(&s.handle)
                {
                    *m = next;
                }
            }
        }
    }
    if s.current() == "eva"
        && !s.reduced
        && let Some(e) = keyed(world, "field")
        && world
            .get::<UiLayoutResult>(e)
            .is_some_and(|r| r.rect.y + r.rect.height > 64. && r.rect.y < size.y)
    {
        s.elapsed += dt;
        for mut field in world
            .query::<&mut bbui_eva::hex_field::EvaHexField>()
            .iter_mut(world)
        {
            field.animation_seconds = s.elapsed;
            field.progress = 0.38 + 0.23 * (s.elapsed * 0.8).sin();
        }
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
            bbui_eva::EvaPlugin,
            bbui_lcars::LcarsPlugin,
        ))
        .register_element::<examples::Signal>()
        .add_systems(Startup, setup)
        .add_systems(Last, update)
        .run();
}
