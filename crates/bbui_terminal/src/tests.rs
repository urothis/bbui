use super::*;
use alacritty_terminal::event::VoidListener as AlacrittyVoid;
use alacritty_terminal::index::{Column as AlacrittyColumn, Line as AlacrittyLine};
use alacritty_terminal::term::{Config, test::TermSize};

#[test]
fn recorded_output_matches_alacritty_grid() -> Result<(), TerminalSizeError> {
    let fixtures: &[(&str, &[u8])] = &[
        ("plain_and_sgr", b"hello \x1b[31mred\x1b[0m\r\nworld"),
        ("cursor_and_erase", b"abcdef\x1b[3D\x1b[KXY"),
        ("alternate_screen", b"main\x1b[?1049hother\x1b[?1049l"),
        ("wide_and_combining", "A界e\u{301}Z".as_bytes()),
    ];
    for (name, bytes) in fixtures {
        let mut rio = Terminal::new(24, 5)?;
        rio.feed(bytes);
        let mut alacritty =
            alacritty_terminal::Term::new(Config::default(), &TermSize::new(24, 5), AlacrittyVoid);
        let mut parser: alacritty_terminal::vte::ansi::Processor =
            alacritty_terminal::vte::ansi::Processor::new();
        parser.advance(&mut alacritty, bytes);
        for row in 0..5 {
            for col in 0..24 {
                let rio_cell = match rio.core.grid[Line(row)][Column(col)].c() {
                    '\0' => ' ',
                    value => value,
                };
                let alacritty_cell = alacritty.grid()[AlacrittyLine(row)][AlacrittyColumn(col)].c;
                assert_eq!(
                    rio_cell, alacritty_cell,
                    "fixture {name}, row {row}, column {col}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn xterm_modes_drive_input_encoding() -> Result<(), TerminalSizeError> {
    let mut terminal = Terminal::new(24, 5)?;
    assert_eq!(terminal.key(Key::Up, Modifiers::default()), b"\x1b[A");
    terminal.feed(b"\x1b[?1h\x1b[?2004h\x1b[?1000h");
    assert!(terminal.mode().contains(Mode::APP_CURSOR));
    assert!(terminal.mode().contains(Mode::BRACKETED_PASTE));
    assert!(terminal.mode().intersects(Mode::MOUSE_MODE));
    assert_eq!(terminal.key(Key::Up, Modifiers::default()), b"\x1bOA");
    assert_eq!(terminal.paste("a\nb"), b"\x1b[200~a\rb\x1b[201~");
    assert_eq!(
        terminal.key(
            Key::Character('c'),
            Modifiers {
                control: true,
                ..Default::default()
            }
        ),
        vec![3]
    );
    assert_eq!(
        terminal.mouse_button(MouseButton::Left, 2, 3, true, Modifiers::default()),
        Some(b"\x1b[M #$".to_vec())
    );
    terminal.feed(b"\x1b[?1006h");
    assert_eq!(
        terminal.mouse_button(MouseButton::Left, 2, 3, true, Modifiers::default()),
        Some(b"\x1b[<0;3;4M".to_vec())
    );
    assert_eq!(
        terminal.mouse_button(MouseButton::Left, 2, 3, false, Modifiers::default()),
        Some(b"\x1b[<0;3;4m".to_vec())
    );
    terminal.feed(b"\x1b[?1002h");
    assert_eq!(
        terminal.mouse_motion(Some(MouseButton::Left), 2, 3),
        Some(b"\x1b[<32;3;4M".to_vec())
    );
    Ok(())
}

#[test]
fn scrollback_changes_visible_rows() -> Result<(), TerminalSizeError> {
    let mut terminal = Terminal::new(12, 3)?;
    terminal.feed(b"one\r\ntwo\r\nthree\r\nfour\r\n");
    let before = terminal.screen_text();
    terminal.scroll_lines(2);
    let after = terminal.screen_text();
    assert_ne!(before, after);
    assert!(after.starts_with("one") || after.starts_with("two"));
    Ok(())
}

#[test]
fn scrollback_hides_live_cursor_and_repaints_on_offset_change() -> Result<(), TerminalSizeError> {
    let mut terminal = Terminal::new(12, 3)?;
    terminal.feed(b"one\r\ntwo\r\nthree\r\nfour\r\n");
    let bounds = ClipRect {
        x: 0.0,
        y: 0.0,
        width: 120.0,
        height: 60.0,
    };
    let metrics = CellMetrics {
        width: 10.0,
        height: 20.0,
    };
    terminal.paint_delta(bounds, metrics, 0, None, false);
    terminal.scroll_lines(2);
    let delta = terminal.paint_delta(bounds, metrics, 0, None, false);
    assert_eq!(delta.rows.len(), 3);
    assert!(delta.rows.iter().all(|row| {
        !row.items.iter().any(
            |item| matches!(item.primitive, Primitive::RoundedBorder { width, .. } if width == 1.5),
        )
    }));
    Ok(())
}

#[test]
fn wide_and_combining_text_survives_snapshot() -> Result<(), TerminalSizeError> {
    let mut terminal = Terminal::new(24, 5)?;
    terminal.feed("A界e\u{301}".as_bytes());
    assert!(terminal.screen_text().starts_with("A界 e\u{301}"));
    let (items, stats) = terminal.paint(
        ClipRect {
            x: 0.0,
            y: 0.0,
            width: 240.0,
            height: 100.0,
        },
        CellMetrics {
            width: 10.0,
            height: 20.0,
        },
        0,
    );
    assert_eq!(stats.rows, 5);
    assert!(items.iter().any(|item| matches!(&item.primitive, Primitive::TextWrapped { text, .. } if text.contains("e\u{301}"))));
    assert!(items.iter().any(|item| matches!(&item.primitive, Primitive::TextWrapped { text, origin, .. } if text.starts_with("e\u{301}") && origin[0] == 30.0)));
    Ok(())
}

#[test]
fn paint_has_bounded_text_nodes_for_uniform_grid() -> Result<(), TerminalSizeError> {
    let mut terminal = Terminal::new(240, 80)?;
    terminal.feed(b"\x1b[32m");
    for _ in 0..80 {
        terminal.feed(b"The quick brown fox jumps over the lazy dog\r\n");
    }
    let (_, stats) = terminal.paint(
        ClipRect {
            x: 0.0,
            y: 0.0,
            width: 2400.0,
            height: 1600.0,
        },
        CellMetrics {
            width: 10.0,
            height: 20.0,
        },
        0,
    );
    assert!(stats.primitives < 200, "{} primitives", stats.primitives);
    Ok(())
}

#[test]
fn styled_output_paints_background_underline_and_bold_text() -> Result<(), TerminalSizeError> {
    let mut terminal = Terminal::new(10, 2)?;
    terminal.feed(b"\x1b[1;4;31;44mX\x1b[0m");
    let style = TextRenderStyle {
        font: Some(bevy::text::TextFont::from_font_size(16.0)),
        line_height: None,
        letter_spacing: bevy::text::LetterSpacing::default(),
        justify: bevy::text::Justify::Left,
        line_break: bevy::text::LineBreak::NoWrap,
        effect: None,
        horizontal_scale: 1.0,
        transform: None,
    };
    let (items, _) = terminal.paint_with_text_style(
        ClipRect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 40.0,
        },
        CellMetrics {
            width: 10.0,
            height: 20.0,
        },
        0,
        Some(&style),
    );
    assert!(items.iter().any(|item| matches!(&item.primitive, Primitive::RoundedRect { color, .. } if *color == rgb(98, 150, 229))));
    assert!(
        items
            .iter()
            .any(|item| matches!(&item.primitive, Primitive::Line { .. }))
    );
    assert!(items.iter().any(|item| matches!(&item.primitive, Primitive::TextWrapped { text, style: Some(style), .. }
        if text == "X" && style.font.as_ref().is_some_and(|font| font.weight == bevy::text::FontWeight::BOLD))));
    Ok(())
}

#[test]
fn cursor_update_repaints_only_affected_rows() -> Result<(), TerminalSizeError> {
    let mut terminal = Terminal::new(120, 40)?;
    let bounds = ClipRect {
        x: 0.0,
        y: 0.0,
        width: 1200.0,
        height: 800.0,
    };
    let metrics = CellMetrics {
        width: 10.0,
        height: 20.0,
    };
    let initial = terminal.paint_delta(bounds, metrics, 0, None, true);
    assert_eq!(initial.rows.len(), 40);
    let idle = terminal.paint_delta(bounds, metrics, 0, None, false);
    assert!(idle.rows.is_empty());
    terminal.feed(b"\x1b[2;1H");
    let moved = terminal.paint_delta(bounds, metrics, 0, None, false);
    assert_eq!(moved.rows.len(), 2);
    Ok(())
}

#[test]
fn synchronized_output_waits_for_end_marker() -> Result<(), TerminalSizeError> {
    let mut terminal = Terminal::new(12, 3)?;
    let bounds = ClipRect {
        x: 0.0,
        y: 0.0,
        width: 120.0,
        height: 60.0,
    };
    let metrics = CellMetrics {
        width: 10.0,
        height: 20.0,
    };
    terminal.paint_delta(bounds, metrics, 0, None, true);
    terminal.feed(b"\x1b[?2026hhello");
    assert!(
        terminal
            .paint_delta(bounds, metrics, 0, None, false)
            .rows
            .is_empty()
    );
    terminal.feed(b"\x1b[?2026l");
    assert!(
        !terminal
            .paint_delta(bounds, metrics, 0, None, false)
            .rows
            .is_empty()
    );
    Ok(())
}

#[test]
fn invalid_cell_metrics_leave_damage_pending() -> Result<(), TerminalSizeError> {
    let mut terminal = Terminal::new(4, 2)?;
    terminal.feed(b"hello");
    let bounds = ClipRect {
        x: 0.0,
        y: 0.0,
        width: 40.0,
        height: 40.0,
    };
    for invalid in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let metrics = CellMetrics {
            width: invalid,
            height: 20.0,
        };
        assert!(CellMetrics::new(invalid, 20.0).is_none());
        assert!(terminal.paint(bounds, metrics, 0).0.is_empty());
        assert!(
            terminal
                .paint_delta(bounds, metrics, 0, None, false)
                .rows
                .is_empty()
        );
    }
    let valid = CellMetrics::new(10.0, 20.0).ok_or(TerminalSizeError::Zero)?;
    assert!(
        terminal
            .paint(
                ClipRect {
                    width: f32::NAN,
                    ..bounds
                },
                valid,
                0,
            )
            .0
            .is_empty()
    );
    assert!(
        !terminal
            .paint_delta(bounds, valid, 0, None, true)
            .rows
            .is_empty()
    );
    Ok(())
}

#[test]
fn terminal_size_is_bounded_before_allocation() -> Result<(), TerminalSizeError> {
    assert!(matches!(Terminal::new(0, 1), Err(TerminalSizeError::Zero)));
    assert!(matches!(
        Terminal::new(MAX_TERMINAL_COLUMNS + 1, 1),
        Err(TerminalSizeError::TooLarge)
    ));
    assert!(matches!(
        Terminal::new(MAX_TERMINAL_COLUMNS, MAX_TERMINAL_ROWS),
        Err(TerminalSizeError::TooLarge)
    ));
    let mut terminal = Terminal::new(4, 2)?;
    assert_eq!(
        terminal.resize(usize::MAX, usize::MAX),
        Err(TerminalSizeError::TooLarge)
    );
    assert_eq!(terminal.dimensions(), (4, 2));
    Ok(())
}

#[test]
fn cursor_shapes_produce_distinct_primitives() -> Result<(), TerminalSizeError> {
    let mut terminal = Terminal::new(4, 2)?;
    let bounds = ClipRect {
        x: 0.0,
        y: 0.0,
        width: 40.0,
        height: 40.0,
    };
    let metrics = CellMetrics::new(10.0, 20.0).ok_or(TerminalSizeError::Zero)?;
    for (sequence, shape) in [
        (b"\x1b[2 q".as_slice(), CursorShape::Block),
        (b"\x1b[4 q".as_slice(), CursorShape::Underline),
        (b"\x1b[6 q".as_slice(), CursorShape::Beam),
    ] {
        terminal.feed(sequence);
        assert_eq!(terminal.core.cursor().content, shape);
        assert_ne!(shape, CursorShape::Hidden);
        let (items, _) = terminal.paint(bounds, metrics, 0);
        let cursor = items.last().ok_or(TerminalSizeError::Zero)?;
        match shape {
            CursorShape::Block => {
                assert!(matches!(cursor.primitive, Primitive::RoundedBorder { .. }))
            }
            CursorShape::Underline => assert!(
                matches!(cursor.primitive, Primitive::RoundedRect { rect, .. } if rect.height == 2.0)
            ),
            CursorShape::Beam => assert!(
                matches!(cursor.primitive, Primitive::RoundedRect { rect, .. } if rect.width == 2.0)
            ),
            CursorShape::Hidden => {}
        }
    }
    Ok(())
}
