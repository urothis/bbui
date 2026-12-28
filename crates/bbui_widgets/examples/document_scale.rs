//! Standalone, opt-in benchmark. See docs/document-scale.md.
use bbui_text::TextDocument;
use bbui_widgets::{VirtualList, WidgetNode as N, WidgetPlugin, WidgetTree};
use bevy_app::App;
#[cfg(not(target_arch = "wasm32"))]
#[global_allocator]
static ALLOC: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;

#[allow(clippy::unwrap_used)]
fn measure<T>(name: &str, f: impl FnOnce() -> T) -> T {
    #[cfg(not(target_arch = "wasm32"))]
    let (region, start) = (stats_alloc::Region::new(ALLOC), std::time::Instant::now());
    #[cfg(target_arch = "wasm32")]
    let clock = web_sys::window().unwrap().performance().unwrap();
    #[cfg(target_arch = "wasm32")]
    let start = clock.now();
    let value = std::hint::black_box(f());
    #[cfg(not(target_arch = "wasm32"))]
    {
        let elapsed = start.elapsed();
        let s = region.change();
        println!(
            "{name} {elapsed:?} allocations={} bytes={} freed={}",
            s.allocations, s.bytes_allocated, s.bytes_deallocated
        );
    }
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&format!("{name} {}ms", clock.now() - start).into());
    value
}
#[allow(clippy::unwrap_used)]
fn main() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let doc = TextDocument::markdown(("word ".repeat(99) + "**last**\n\n").repeat(1000));
    measure("mount", || {
        WidgetTree::new(N::document(&doc))
            .spawn(app.world_mut(), None)
            .unwrap();
        app.update();
    });
    app.update();
    for _ in 0..7 {
        measure("append", || {
            doc.append(" next");
            app.update();
        });
    }
    for _ in 0..5 {
        measure("idle", || app.update());
    }
    drop(app);
    let count = if cfg!(target_arch = "wasm32") {
        100_000
    } else {
        10_000_000
    };
    let mut list = measure("index", || {
        VirtualList::items(0usize..count, 24.).with_key(|i| *i)
    });
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    measure("mount_list", || {
        let root = WidgetTree::new(list.view(|i| N::label(i.to_string())))
            .spawn(app.world_mut(), None)
            .unwrap();
        app.world_mut()
            .entity_mut(root)
            .insert(bbui_layout::UiLayoutResult {
                window: root,
                rect: bbui_layout::Rect::new(0., 0., 600., 480.),
                clip: None,
                z: 0,
                content_size: [600., list.total_height()],
                dpi_scale: 1.,
            });
        app.update();
    });
    for i in 1..=7 {
        measure("jump", || {
            list.scroll_to(count * i / 8);
            app.update();
        });
        assert!(list.visible().contains(&(count * i / 8)));
    }
    assert_eq!(list.position("42"), Some(42));
    drop(app);
    drop(list);
    // Indexed-only workload. Omit this section on releases before indexed().
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::Relaxed},
    };
    let requests = Arc::new(AtomicUsize::new(0));
    let fetches = requests.clone();
    let lazy = measure("indexed_10m", || {
        VirtualList::indexed(10_000_000, 24., move |i| {
            fetches.fetch_add(1, Relaxed);
            Arc::new(i)
        })
    });
    assert_eq!(requests.load(Relaxed), 0);
    let node = measure("indexed_view", || {
        lazy.view(|row| N::label(row.to_string()))
    });
    std::hint::black_box(node);
    assert!((1..10).contains(&requests.load(Relaxed)));
    assert_eq!(lazy.position("9999999"), Some(9_999_999));
}
