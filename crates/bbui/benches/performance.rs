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
    suite::assistant::bench(c);
    suite::eva::bench(c);
    suite::eva_readouts::bench(c);
    suite::eva_badges::bench(c);
    suite::eva_cards::bench(c);
    suite::eva_disclosures::bench(c);
    suite::eva_catalog::bench(c);
    suite::eva_overlays::bench(c);
    suite::eva_telemetry::bench(c);
    suite::eva_charts::bench(c);
    suite::eva_signals::bench(c);
    suite::eva_sync_block::bench(c);
    suite::eva_waveform::bench(c);
    suite::eva_hex_field::bench(c);
    suite::eva_connectors::bench(c);
    suite::eva_logic_flow::bench(c);
    suite::eva_system_map::bench(c);
    suite::eva_core_controls::bench(c);
    suite::eva_gauges::bench(c);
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
