//! Native comparison of the two VT cores on the same recorded output.
//! Run with `cargo run -p bbui_terminal --features native-compare --example core_compare --release`.

use alacritty_terminal::event::VoidListener as AlacrittyVoid;
use alacritty_terminal::term::{Config, test::TermSize};
use rio_vt::ansi::CursorShape;
use rio_vt::crosswords::{Crosswords, CrosswordsSize};
use rio_vt::event::{VoidListener, WindowId};
use rio_vt::performer::handler::Processor;
use stats_alloc::Stats;
use stats_alloc::{INSTRUMENTED_SYSTEM, StatsAlloc};
use std::{alloc::System, time::Instant};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn live_bytes(stats: Stats) -> i128 {
    stats.bytes_allocated as i128 - stats.bytes_deallocated as i128
        + stats.bytes_reallocated as i128
}

fn main() {
    println!(
        "cell storage: rio={} B, alacritty={} B",
        std::mem::size_of::<rio_vt::crosswords::square::Square>(),
        std::mem::size_of::<alacritty_terminal::term::cell::Cell>()
    );
    for (columns, rows) in [(120, 40), (240, 80)] {
        let line = format!(
            "\x1b[32m{:width$}\x1b[0m\r\n",
            "The quick brown fox jumps over the lazy dog",
            width = columns - 1
        );
        let output = line.repeat(rows);

        let before = GLOBAL.stats();
        let started = Instant::now();
        let mut rio = Crosswords::new(
            CrosswordsSize::new(columns, rows),
            CursorShape::Block,
            VoidListener,
            WindowId::from(0),
            0,
            10_000,
        );
        let mut rio_parser = Processor::default();
        rio_parser.advance(&mut rio, output.as_bytes());
        let rio_elapsed = started.elapsed();
        let rio_stats = GLOBAL.stats() - before;
        let rio_damage = rio.peek_damage_event();
        rio.reset_damage();
        rio_parser.advance(&mut rio, b"\x1b[1;1H");
        let rio_cursor_damage = rio.peek_damage_event();
        drop((rio, rio_parser));

        let before = GLOBAL.stats();
        let started = Instant::now();
        let mut alacritty = alacritty_terminal::Term::new(
            Config::default(),
            &TermSize::new(columns, rows),
            AlacrittyVoid,
        );
        let mut alacritty_parser: alacritty_terminal::vte::ansi::Processor =
            alacritty_terminal::vte::ansi::Processor::new();
        alacritty_parser.advance(&mut alacritty, output.as_bytes());
        let alacritty_elapsed = started.elapsed();
        let alacritty_stats = GLOBAL.stats() - before;
        let alacritty_damage = match alacritty.damage() {
            alacritty_terminal::term::TermDamage::Full => "Full",
            alacritty_terminal::term::TermDamage::Partial(_) => "Partial",
        };
        alacritty.reset_damage();
        alacritty_parser.advance(&mut alacritty, b"\x1b[1;1H");
        let alacritty_cursor_damage = match alacritty.damage() {
            alacritty_terminal::term::TermDamage::Full => "Full",
            alacritty_terminal::term::TermDamage::Partial(_) => "Partial",
        };
        drop((alacritty, alacritty_parser));

        println!("{columns}x{rows} ({} output bytes)", output.len());
        println!(
            "  rio:       {rio_elapsed:?}, {} alloc / {} B, {} B live, damage {rio_damage:?} -> {rio_cursor_damage:?}",
            rio_stats.allocations,
            rio_stats.bytes_allocated,
            live_bytes(rio_stats)
        );
        println!(
            "  alacritty: {alacritty_elapsed:?}, {} alloc / {} B, {} B live, damage {alacritty_damage} -> {alacritty_cursor_damage}",
            alacritty_stats.allocations,
            alacritty_stats.bytes_allocated,
            live_bytes(alacritty_stats)
        );
    }
}
