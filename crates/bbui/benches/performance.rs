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
    suite::evangelion::bench(c);
    suite::evangelion_readouts::bench(c);
    suite::evangelion_badges::bench(c);
    suite::evangelion_cards::bench(c);
    suite::evangelion_disclosures::bench(c);
    suite::evangelion_catalog::bench(c);
    suite::evangelion_overlays::bench(c);
    suite::evangelion_telemetry::bench(c);
    suite::evangelion_charts::bench(c);
    suite::evangelion_signals::bench(c);
    suite::evangelion_sync_block::bench(c);
    suite::evangelion_waveform::bench(c);
    suite::evangelion_hex_field::bench(c);
    suite::evangelion_connectors::bench(c);
    suite::evangelion_logic_flow::bench(c);
    suite::evangelion_system_map::bench(c);
    suite::evangelion_core_controls::bench(c);
    suite::evangelion_gauges::bench(c);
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
