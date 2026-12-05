//! CPU-side terminal measurements. This does not measure GPU frame time.
//! Run with `cargo run -p bbui_terminal --features native-compare --example terminal_bench --release`.

use bbui_render::ClipRect;
use bbui_terminal::{CellMetrics, Terminal};
use stats_alloc::{INSTRUMENTED_SYSTEM, StatsAlloc};
use std::{alloc::System, time::Instant};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn main() -> Result<(), String> {
    for (cols, rows) in [(120, 40), (240, 80)] {
        let mut terminal = Terminal::new(cols, rows).map_err(|error| format!("{error:?}"))?;
        let line = format!(
            "\x1b[32m{:width$}\x1b[0m\r\n",
            "The quick brown fox jumps over the lazy dog",
            width = cols - 1
        );
        let output = line.repeat(rows);
        let bounds = ClipRect {
            x: 0.0,
            y: 0.0,
            width: cols as f32 * 9.0,
            height: rows as f32 * 18.0,
        };
        let metrics = CellMetrics {
            width: 9.0,
            height: 18.0,
        };

        let before = GLOBAL.stats();
        let started = Instant::now();
        terminal.feed(output.as_bytes());
        let parse_time = started.elapsed();
        let parse_alloc = GLOBAL.stats() - before;

        let before = GLOBAL.stats();
        let started = Instant::now();
        let delta = terminal.paint_delta(bounds, metrics, 0, None, true);
        let paint_time = started.elapsed();
        let paint_alloc = GLOBAL.stats() - before;

        terminal.feed(b"\x1b[1;1H");
        let before = GLOBAL.stats();
        let started = Instant::now();
        let cursor_delta = terminal.paint_delta(bounds, metrics, 0, None, false);
        let cursor_time = started.elapsed();
        let cursor_alloc = GLOBAL.stats() - before;

        println!(
            "{cols}x{rows}: parse={parse_time:?} {} alloc / {} B; paint={paint_time:?} {} alloc / {} B, {} items, damage={:?}; cursor={cursor_time:?} {} alloc / {} B, damage={:?}",
            parse_alloc.allocations,
            parse_alloc.bytes_allocated,
            paint_alloc.allocations,
            paint_alloc.bytes_allocated,
            delta.rows.iter().map(|row| row.items.len()).sum::<usize>(),
            delta.damage,
            cursor_alloc.allocations,
            cursor_alloc.bytes_allocated,
            cursor_delta.damage,
        );
        println!(
            "  updated rows: first={}, cursor={}",
            delta.rows.len(),
            cursor_delta.rows.len()
        );
    }
    Ok(())
}
