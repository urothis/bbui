//! Exercise the compiled website example, including Bevy scheduling and reconciliation.
use criterion::Criterion;

mod counter {
    #[allow(dead_code)]
    mod source {
        include!("../../../bbui_site/examples/counter.rs");

        #[expect(clippy::panic, reason = "an invalid fixture must fail the benchmark")]
        pub(super) fn fixture() -> (App, Entity) {
            let mut app = App::new();
            app.add_plugins(bbui_widgets::WidgetPlugin)
                .register_view::<Counter>()
                .add_systems(Startup, setup);
            app.world_mut().spawn(PrimaryWindow);
            app.update();
            let world = app.world_mut();
            let Some(target) = world
                .query::<(Entity, &Action)>()
                .iter(world)
                .find_map(|(e, a)| (*a == Action::Add).then_some(e))
            else {
                panic!("missing counter button")
            };
            (app, target)
        }
    }
    pub(super) fn frame(count: usize) -> impl FnMut() {
        let (mut app, target) = source::fixture();
        move || {
            app.world_mut()
                .resource_mut::<bbui_widgets::WidgetEventQueue>()
                .0
                .extend(std::iter::repeat_n(
                    bbui_widgets::WidgetEvent::Activated { target },
                    count,
                ));
            app.update();
        }
    }
}
pub fn bench(c: &mut Criterion) {
    for count in [0, 1, 32] {
        c.bench_function(&format!("views/counter_frame/{count}"), |b| {
            b.iter(counter::frame(count))
        });
    }
}
