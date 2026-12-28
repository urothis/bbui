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
    assert!(s.refresh_model(&mut world, root));
    assert_eq!(s.copy(&world), "lpha\nbet");
    let replacement = part(&mut world, 10, "new alpha");
    children(&mut world, root, vec![other, replacement, b]);
    world.despawn(a);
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
        world.get_mut::<crate::Label>(e).unwrap().text.push('β');
        let text = world.get::<crate::Label>(e).unwrap().text.clone();
        world.entity_mut(e).insert(TextBuffer::new(text));
        assert!(s.refresh_model(&mut world, root));
        assert_eq!(
            world.get::<TextBuffer>(e).unwrap().selected_text(),
            Some("café")
        );
    }
}

#[test]
fn keyed_reordering_keeps_both_endpoints_and_skips_visual_work() {
    let mut world = World::new();
    let mut list = VirtualList::new(0, 22.);
    let tree = |list: &VirtualList, ids: Vec<u64>| {
        let copy = ids.clone();
        WidgetTree::new(list.view_with_text(
            |i| N::label(format!("row {}", ids[i])),
            move |i| vec![format!("row {}", copy[i])],
        ))
    };
    let mut ids: Vec<u64> = (0..1000).collect();
    list.set_keys(ids.clone());
    let root = tree(&list, ids.clone()).spawn(&mut world, None).unwrap();
    let mut s = start(&mut world, root);
    s.extend(&mut world, (999, 0, 7));
    for n in 0..30 {
        world.increment_change_tick();
        ids.insert(0, 1000 + n);
        list.set_keys(ids.clone());
        tree(&list, ids.clone())
            .reconcile(&mut world, root)
            .unwrap();
        assert!(s.refresh_model(&mut world, root));
        assert_eq!(s.copy(&world).lines().count(), 1000);
        assert!(s.copy(&world).starts_with("row 0\nrow 1\n"));
        // Keep the owner visible in this synthetic world.
        ids.remove(0);
    }
    world.increment_change_tick();
    ids.pop();
    list.set_keys(ids.clone());
    tree(&list, ids).reconcile(&mut world, root).unwrap();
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
fn unmounted_navigation_and_copy_never_call_a_provided_visual_builder() {
    let mut calls = 0;
    let list = VirtualList::new(100_000, 24.);
    let node = list.view_with_text(
        |i| {
            calls += 1;
            N::label(i.to_string())
        },
        |i| {
            if i == 99_998 {
                vec![]
            } else {
                vec![i.to_string()]
            }
        },
    );
    let mounted_count = calls;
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
    assert_eq!(calls, mounted_count);
}
