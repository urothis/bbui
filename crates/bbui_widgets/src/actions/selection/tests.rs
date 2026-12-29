use super::*;
use crate::{VirtualList, WidgetNode as N, WidgetTree};

fn start(world: &mut World, root: Entity) -> SelectionModel {
    world.init_resource::<WidgetInteractionState>();
    let leaf = mounted(world, root)[0];
    assert!(begin(world, root, leaf.entity, [0., 0.], false));
    take(world, root).unwrap()
}

fn part(world: &mut World, id: u64, text: &str) -> Entity {
    world
        .spawn((
            SelectionPart(id),
            SelectableText,
            bbui_text::TextDocument::new(text),
            crate::document::Projection(0),
            TextBuffer::new(text),
            crate::Label::new(text),
        ))
        .id()
}
fn children(world: &mut World, root: Entity, nodes: Vec<Entity>) {
    world.increment_change_tick();
    for &e in &nodes {
        world.entity_mut(e).insert(UiParent(root));
    }
    world.entity_mut(root).insert(UiChildren(nodes));
}

#[test]
fn transcript_insert_reflow_and_deleted_endpoint() {
    let mut world = World::new();
    let root = world.spawn(SelectionScope).id();
    let a = part(&mut world, 10, "alpha");
    let b = part(&mut world, 11, "beta");
    children(&mut world, root, vec![a, b]);
    let mut s = start(&mut world, root);
    s.anchor = (0, 0, 1);
    s.extend(&mut world, (0, 1, 3));
    let other = part(&mut world, 12, "alpha");
    children(&mut world, root, vec![other, a, b]);
    crate::document::sync_documents(&mut world);
    assert!(s.refresh_model(&mut world, root));
    assert_eq!(s.copy(&world), "lpha\nbet");
    world.increment_change_tick();
    world
        .get::<bbui_text::TextDocument>(a)
        .unwrap()
        .apply_edits(&[bbui_text::TextEdit::new(
            bbui_text::TextRange::new(0, 0),
            "new ",
        )])
        .unwrap();
    crate::document::sync_documents(&mut world);
    assert!(s.refresh_model(&mut world, root));
    assert_eq!(s.copy(&world), "lpha\nbet");
    let document = world.get::<bbui_text::TextDocument>(a).unwrap().clone();
    let replacement = part(&mut world, 10, "new alpha");
    world.entity_mut(replacement).insert(document);
    children(&mut world, root, vec![other, replacement, b]);
    world.despawn(a);
    crate::document::sync_documents(&mut world);
    assert!(s.refresh_model(&mut world, root));
    assert_eq!(s.copy(&world), "lpha\nbet");
    assert_eq!(s.owner, replacement);
    children(&mut world, root, vec![other, replacement]);
    assert!(!s.refresh_model(&mut world, root));
}

#[test]
fn model_owns_copy_and_reprojects_after_streaming_changes() {
    let mut world = World::new();
    let root = world.spawn(SelectionScope).id();
    let e = part(&mut world, 5, "café");
    children(&mut world, root, vec![e]);
    let mut s = start(&mut world, root);
    s.extend(&mut world, (0, 0, 5));
    world.get_mut::<TextBuffer>(e).unwrap().collapse_to(0);
    assert_eq!(s.copy(&world), "café");
    for _ in 0..100 {
        world.increment_change_tick();
        world.get::<bbui_text::TextDocument>(e).unwrap().append("β");
        crate::document::sync_documents(&mut world);
        assert!(s.refresh_model(&mut world, root));
        assert_eq!(
            world.get::<TextBuffer>(e).unwrap().selected_text(),
            Some("café")
        );
    }
}

#[test]
fn keyed_reordering_keeps_both_endpoints() {
    let mut world = World::new();
    let mut list = VirtualList::items(0..1000, 22.).with_key(|id| *id);
    let tree = |list: &crate::VirtualList<u64>| {
        WidgetTree::new(list.view(|id| N::label(format!("row {id}"))))
    };
    let root = tree(&list).spawn(&mut world, None).unwrap();
    let mut s = start(&mut world, root);
    s.extend(&mut world, (999, 0, 7));
    for n in 0..30 {
        world.increment_change_tick();
        list.insert(0, 1000 + n);
        tree(&list).reconcile(&mut world, root).unwrap();
        crate::document::sync_documents(&mut world);
        assert!(s.refresh_model(&mut world, root));
        assert_eq!(s.copy(&world).lines().count(), 1000);
        assert!(s.copy(&world).starts_with("row 0\nrow 1\n"));
        // Keep the owner visible in this synthetic world.
        list.remove(0);
    }
    world.increment_change_tick();
    list.remove(999);
    tree(&list).reconcile(&mut world, root).unwrap();
    assert!(!s.refresh_model(&mut world, root));
}

#[test]
fn keyboard_can_reverse_across_parts_and_escape_collapses() {
    let mut world = World::new();
    let root = world.spawn(SelectionScope).id();
    let a = part(&mut world, 1, "猫");
    let b = part(&mut world, 2, "β");
    children(&mut world, root, vec![a, b]);
    let mut s = start(&mut world, root);
    let shift = UiModifiers {
        shift: true,
        ..Default::default()
    };
    for _ in 0..3 {
        s.navigate(&mut world, UiKeyCode::ArrowRight, shift);
    }
    assert_eq!(s.copy(&world), "猫\nβ");
    s.navigate(&mut world, UiKeyCode::Escape, shift);
    assert_eq!(s.copy(&world), "");
    s.navigate(
        &mut world,
        UiKeyCode::Home,
        UiModifiers {
            control: true,
            ..shift
        },
    );
    assert_eq!(s.copy(&world), "猫\nβ");
}

#[test]
fn idle_selection_reuses_topology_until_an_insert() {
    let mut world = World::new();
    let root = world.spawn(SelectionScope).id();
    let a = part(&mut world, 7, "keep");
    children(&mut world, root, vec![a]);
    let mut s = start(&mut world, root);
    s.extend(&mut world, (0, 0, 4));
    world.increment_change_tick();
    crate::document::sync_documents(&mut world);
    assert!(s.refresh_model(&mut world, root));
    let tick = s.last;
    put(&mut world, root, s);
    for _ in 0..100 {
        world.increment_change_tick();
        refresh(&mut world);
    }
    assert_eq!(
        world.resource::<WidgetInteractionState>().selections[&root].last,
        tick
    );
    let before = part(&mut world, 8, "before");
    children(&mut world, root, vec![before, a]);
    refresh(&mut world);
    let s = take(&mut world, root).unwrap();
    assert_eq!(s.anchor, (0, 1, 0));
    assert_eq!(s.copy(&world), "keep");
}

#[test]
fn unmounted_navigation_only_visits_requested_rows() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::Relaxed},
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let list = VirtualList::items(0..100_000, 24.).with_key(|i| *i);
    let node = list.view(move |i| {
        count.fetch_add(1, Relaxed);
        if *i == 99_998 {
            N::column([])
        } else {
            N::label(i.to_string())
        }
    });
    let mounted_count = calls.load(Relaxed);
    let mut world = World::new();
    let root = WidgetTree::new(node).spawn(&mut world, None).unwrap();
    let mut s = start(&mut world, root);
    s.navigate(
        &mut world,
        UiKeyCode::End,
        UiModifiers {
            control: true,
            ..Default::default()
        },
    );
    s.navigate(
        &mut world,
        UiKeyCode::Home,
        UiModifiers {
            shift: true,
            ..Default::default()
        },
    );
    assert_eq!(s.copy(&world), "99999");
    s.navigate(
        &mut world,
        UiKeyCode::ArrowLeft,
        UiModifiers {
            shift: true,
            ..Default::default()
        },
    );
    assert_eq!(s.end, (99_997, 0, 5));
    assert!(mounted_count < 10);
    assert!(calls.load(Relaxed) < mounted_count + 32);
}

#[test]
fn widget_keys_follow_selected_row_across_a_long_move_and_back() {
    let mut world = World::new();
    let mut list = VirtualList::items(0..100, 24.).with_key(|id| *id);
    let tree = |list: &crate::VirtualList<usize>| {
        WidgetTree::new(list.view(|_| N::label("same same same")))
    };
    let root = tree(&list).spawn(&mut world, None).unwrap();
    let mut s = start(&mut world, root);
    s.anchor = (0, 0, 5);
    s.extend(&mut world, (0, 0, 9));
    world.init_resource::<bbui_core::UiFocus>();
    world
        .resource_mut::<bbui_core::UiFocus>()
        .state_mut(root)
        .focused = Some(s.owner);
    world.entity_mut(root).insert(bbui_layout::UiLayoutResult {
        window: root,
        rect: bbui_layout::Rect::new(0., 0., 400., 72.),
        clip: None,
        z: 0,
        content_size: [400., 2400.],
        dpi_scale: 1.,
    });
    for to in [1, 50, 99, 0] {
        world.increment_change_tick();
        crate::virtual_list::sync_lists(&mut world);
        list.move_row(list.position("0").unwrap(), to);
        tree(&list).reconcile(&mut world, root).unwrap();
        crate::document::sync_documents(&mut world);
        assert!(s.refresh_model(&mut world, root));
        assert_eq!(s.anchor, (to, 0, 5));
        assert_eq!(s.copy(&world), "same");
    }
}

#[test]
fn repeated_text_tracks_explicit_edits_and_never_guesses_after_replacement() {
    let mut world = World::new();
    let root = world.spawn(SelectionScope).id();
    let e = part(&mut world, 10, "yes yes yes");
    children(&mut world, root, vec![e]);
    let mut s = start(&mut world, root);
    s.anchor = (0, 0, 7);
    s.extend(&mut world, (0, 0, 4));
    for _ in 0..16 {
        world.increment_change_tick();
        world
            .get::<bbui_text::TextDocument>(e)
            .unwrap()
            .apply_edits(&[bbui_text::TextEdit::new(
                bbui_text::TextRange::new(0, 0),
                "yes ",
            )])
            .unwrap();
        crate::document::sync_documents(&mut world);
        assert!(s.refresh_model(&mut world, root));
        assert_eq!(s.copy(&world), "yes");
    }
    assert_eq!(s.end, (0, 0, 68));
    world.increment_change_tick();
    world
        .entity_mut(e)
        .insert(bbui_text::TextDocument::new("yes yes yes"));
    assert!(!s.refresh_model(&mut world, root));
}

#[test]
fn automatic_rows_follow_unmounted_document_edits_and_deferred_reveal() {
    use crate::virtual_list::sync_lists;
    use bbui_text::{TextDocument, TextEdit, TextRange};
    let mut world = World::new();
    let doc = TextDocument::new("same same same");
    let mut rows = VirtualList::items(0..100, 24.)
        .with_key(|id| *id)
        .overscan(0.);
    let render = doc.clone();
    let root = WidgetTree::new(
        rows.view(move |id| {
            if *id == 0 {
                N::document(&render)
            } else {
                N::label(id.to_string())
            }
        })
        .with_key("root"),
    )
    .spawn(&mut world, None)
    .unwrap();
    world.entity_mut(root).insert(bbui_layout::UiLayoutResult {
        window: root,
        rect: bbui_layout::Rect::new(0., 0., 400., 72.),
        clip: None,
        z: 0,
        content_size: [400., 2400.],
        dpi_scale: 1.,
    });
    sync_lists(&mut world);
    let mut selection = start(&mut world, root);
    let original = selection.owner;
    selection.anchor = (0, 0, 5);
    selection.extend(&mut world, (0, 0, 9));
    world.init_resource::<bbui_core::UiFocus>();
    world
        .resource_mut::<bbui_core::UiFocus>()
        .state_mut(root)
        .focused = Some(original);
    world.increment_change_tick();
    rows.move_row(0, 99);
    rows.scroll_to(0);
    sync_lists(&mut world);
    assert!(world.get_entity(original).is_err());
    assert!(selection.refresh_model(&mut world, root));
    assert_eq!(selection.owner, root);
    doc.apply_edits(&[TextEdit::new(TextRange::new(0, 0), "same ")])
        .unwrap();
    assert!(selection.refresh_model(&mut world, root));
    assert_eq!(selection.anchor, (99, 0, 10));
    assert_eq!(selection.copy(&world), "same");
    selection.reveal_end(&mut world);
    world.increment_change_tick();
    rows.move_row(99, 50);
    sync_lists(&mut world);
    assert_eq!(rows.visible().start, 50);
    assert!(selection.refresh_model(&mut world, root));
    assert_eq!(selection.anchor, (50, 0, 10));
    assert_ne!(original, selection.owner);
    assert_eq!(
        world
            .get::<TextBuffer>(selection.owner)
            .unwrap()
            .selected_text(),
        Some("same")
    );
    rows.scroll_to(50);
    rows.move_row(50, 17);
    sync_lists(&mut world);
    assert_eq!(rows.visible().start, 17);
}

#[test]
fn two_styled_labels_share_edits_and_keep_their_own_selections() {
    use bbui_text::{TextEdit, TextRange, UiTextRuns};
    let doc = crate::document::RichText::new()
        .text("first ")
        .strong("second")
        .to_document();
    let mut world = World::new();
    let tree = || WidgetTree::new(N::document(&doc));
    let a = tree().spawn(&mut world, None).unwrap();
    let b = tree().spawn(&mut world, None).unwrap();
    let mut s = start(&mut world, a);
    s.anchor = (0, 0, 6);
    s.extend(&mut world, (0, 0, 12));
    world.increment_change_tick();
    doc.apply_edits(&[TextEdit::new(TextRange::new(0, 0), "x ")])
        .unwrap();
    crate::document::sync_documents(&mut world);
    assert!(s.refresh_model(&mut world, a));
    assert_eq!(s.copy(&world), "second");
    assert_eq!(world.get::<TextBuffer>(b).unwrap().selected_text(), None);
    for e in [a, b] {
        assert_eq!(
            world.get::<TextBuffer>(e).unwrap().as_str(),
            "x first second"
        );
        let runs = world.get::<UiTextRuns>(e).unwrap();
        assert!(runs.valid_for("x first second"));
        assert_eq!(runs.0[0].end, 8);
    }
}

#[test]
fn replacing_a_document_with_equal_text_clears_selection() {
    let mut world = World::new();
    let root = world.spawn(SelectionScope).id();
    let old = part(&mut world, 1, "same");
    children(&mut world, root, vec![old]);
    let mut s = start(&mut world, root);
    s.extend(&mut world, (0, 0, 4));
    let replacement = part(&mut world, 1, "same");
    children(&mut world, root, vec![replacement]);
    world.despawn(old);
    assert!(!s.refresh_model(&mut world, root));
}

#[test]
fn markdown_anchors_follow_repeated_words_through_formatting_and_reflow() {
    use bbui_text::{TextDocument, TextEdit, TextRange};
    let doc = TextDocument::markdown("one same same");
    let mut world = World::new();
    let root = WidgetTree::new(N::column([N::document(&doc)]).with_component(SelectionScope))
        .spawn(&mut world, None)
        .unwrap();
    let mut s = start(&mut world, root);
    s.anchor = (0, 0, 9);
    s.extend(&mut world, (0, 0, 13));
    for edits in [
        vec![
            TextEdit::new(TextRange::new(9, 9), "**"),
            TextEdit::new(TextRange::new(15, 15), "**"),
        ],
        vec![TextEdit::new(TextRange::new(0, 0), "prefix\n\n")],
    ] {
        world.increment_change_tick();
        doc.apply_edits(&edits).unwrap();
        crate::document::sync_documents(&mut world);
        assert!(s.refresh_model(&mut world, root));
        assert_eq!(s.copy(&world), "same");
        assert_eq!(s.anchor.2, 9);
    }
}

#[test]
fn indexed_selection_refetches_evicted_rows_and_remounts_the_endpoint() {
    use crate::virtual_list::sync_lists;
    use std::sync::{Arc, Mutex};
    let mut world = World::new();
    // Keep only one page. Offscreen copy must cross a page boundary even
    // when neither endpoint is in the viewport or the cache.
    let page = Arc::new(Mutex::new(Vec::<Arc<usize>>::new()));
    let cache = page.clone();
    let mut list = VirtualList::indexed(10_000_000, 24., move |i| {
        let mut rows = cache.lock().unwrap();
        let start = i / 8 * 8;
        if rows.first().map(|v| **v) != Some(start) {
            *rows = (start..start + 8).map(Arc::new).collect();
        }
        rows[i % 8].clone()
    })
    .overscan(0.);
    let root = WidgetTree::new(list.view(|i| N::label(format!("row {i}"))))
        .spawn(&mut world, None)
        .unwrap();
    world.entity_mut(root).insert(bbui_layout::UiLayoutResult {
        window: root,
        rect: bbui_layout::Rect::new(0., 0., 400., 72.),
        clip: None,
        z: 0,
        content_size: [400., list.total_height()],
        dpi_scale: 1.,
    });
    sync_lists(&mut world);
    let mut selection = start(&mut world, root);
    selection.anchor = (7, 0, 4);
    selection.extend(&mut world, (9, 0, 5));
    page.lock().unwrap().clear();
    assert_eq!(selection.copy(&world), "7\nrow 8\nrow 9");
    for index in [7, 1_000_000, 7] {
        world.increment_change_tick();
        list.scroll_to(index);
        sync_lists(&mut world);
        page.lock().unwrap().clear();
        assert!(selection.refresh_model(&mut world, root));
        assert_eq!(selection.copy(&world), "7\nrow 8\nrow 9");
    }
    assert_ne!(selection.owner, root);
}

impl SelectionModel {
    fn copy(&self, world: &World) -> String {
        let Some(mut job) = self.virtual_copy(world) else {
            return self.mounted_copy(world);
        };
        while !job.advance() {}
        job.text
    }
}

#[test]
fn virtual_clipboard_publishes_once_and_only_after_the_last_chunk() {
    let mut world = World::new();
    let list = VirtualList::indexed(1100, 20., std::sync::Arc::new);
    let root = WidgetTree::new(list.view(|i| N::label(i.to_string())))
        .spawn(&mut world, None)
        .unwrap();
    let mut s = start(&mut world, root);
    s.anchor = (0, 0, 0);
    s.extend(&mut world, (1099, 0, 4));
    world.insert_resource(s.virtual_copy(&world).unwrap());
    let mut events = vec![];
    advance_copy(&mut world, &mut events);
    assert!(events.is_empty());
    while world.contains_resource::<CopyJob>() {
        assert!(events.is_empty());
        advance_copy(&mut world, &mut events);
    }
    assert!(
        matches!(events.as_slice(),[WidgetEvent::ClipboardWrite{target,text}] if *target==root && text.lines().count()==1100 && text.ends_with("1099"))
    );
}
