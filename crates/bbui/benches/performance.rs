//! CPU performance measurements across the BBUI workspace.
//! Run with `cargo bench -p bbui --bench performance --locked`.

use criterion::{Criterion, criterion_group, criterion_main};
use std::time::Duration;

#[path = "performance/mod.rs"]
mod suite;

fn workspace_benchmarks(c: &mut Criterion) {
    suite::commands::bench(c);
    suite::chrome::bench(c);
    suite::toasts::bench(c);
    suite::layout::bench(c);
    suite::input::bench(c);
    suite::integration::bench(c);
    suite::render::bench(c);
    suite::widgets::bench(c);
    suite::widgets::bench_panel_sync(c);
    suite::exact_numeric::bench(c);
    suite::text_media::bench(c);
    suite::workspace::bench(c);
    suite::modal::bench(c);
    suite::native_menu::bench(c);
    suite::assistant::bench(c);
    suite::eva::bench(c);
    suite::eva::readouts::bench(c);
    suite::eva::badges::bench(c);
    suite::eva::cards::bench(c);
    suite::eva::disclosures::bench(c);
    suite::eva::catalog::bench(c);
    suite::eva::overlays::bench(c);
    suite::eva::telemetry::bench(c);
    suite::eva::charts::bench(c);
    suite::eva::signals::bench(c);
    suite::eva::sync_block::bench(c);
    suite::eva::waveform::bench(c);
    suite::eva::hex_field::bench(c);
    suite::eva::intrusion::bench(c);
    suite::eva::connectors::bench(c);
    suite::eva::logic_flow::bench(c);
    suite::eva::system_map::bench(c);
    suite::eva::topography::bench(c);
    suite::eva::core_controls::bench(c);
    suite::eva::gauges::bench(c);
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .sample_size(30)
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(2));
    targets = workspace_benchmarks
}
criterion_main!(benches);
