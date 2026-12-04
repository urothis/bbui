//! A transport-independent terminal grid for BBUI.
//!
//! Feed PTY output into [`Terminal::feed`], paint its visible rows with
//! [`Terminal::paint`], and send bytes returned by [`Terminal::key`] or
//! [`Terminal::paste`] to the PTY. The crate does not launch a process.

use bbui_render::{ClipRect, DrawItem, Primitive, TextRenderStyle};
use bbui_style::Rgba;
use rio_vt::ansi::CursorShape;
use rio_vt::config::colors::{AnsiColor, NamedColor};
use rio_vt::crosswords::grid::{Scroll, row::Row};
use rio_vt::crosswords::pos::{Column, Line, Pos};
use rio_vt::crosswords::square::{ContentTag, Square, Wide};
use rio_vt::crosswords::style::{Style, StyleFlags};
use rio_vt::crosswords::{Crosswords, CrosswordsSize, Mode};
use rio_vt::event::{TerminalDamage, VoidListener, WindowId};
use rio_vt::performer::handler::Processor;
use rustc_hash::FxHashMap;

mod view;
pub use view::{TerminalInputQueue, TerminalResizeQueue, TerminalView, TerminalViewPlugin};

/// Bundled OFL-compatible terminal font. See `assets/LICENSE-DejaVu`.
pub const MONOSPACE_FONT: &[u8] = include_bytes!("../assets/DejaVuSansMono.ttf");
pub const MONOSPACE_FONT_BOLD: &[u8] = include_bytes!("../assets/DejaVuSansMono-Bold.ttf");
pub const MONOSPACE_FONT_OBLIQUE: &[u8] = include_bytes!("../assets/DejaVuSansMono-Oblique.ttf");
pub const MONOSPACE_FONT_BOLD_OBLIQUE: &[u8] =
    include_bytes!("../assets/DejaVuSansMono-BoldOblique.ttf");

/// Fixed cell metrics measured from the terminal font at the selected size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellMetrics {
    pub width: f32,
    pub height: f32,
}

impl CellMetrics {
    pub fn new(width: f32, height: f32) -> Option<Self> {
        let metrics = Self { width, height };
        metrics.is_valid().then_some(metrics)
    }

    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

fn valid_bounds(bounds: ClipRect) -> bool {
    [bounds.x, bounds.y, bounds.width, bounds.height]
        .into_iter()
        .all(f32::is_finite)
        && bounds.width > 0.0
        && bounds.height > 0.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalSizeError {
    Zero,
    TooLarge,
}

/// Keep untrusted viewport dimensions from allocating an unbounded VT grid.
pub const MAX_TERMINAL_COLUMNS: usize = 4_096;
pub const MAX_TERMINAL_ROWS: usize = 2_048;
pub const MAX_TERMINAL_CELLS: usize = 1_048_576;

fn validate_size(columns: usize, rows: usize) -> Result<(), TerminalSizeError> {
    if columns == 0 || rows == 0 {
        return Err(TerminalSizeError::Zero);
    }
    if columns > MAX_TERMINAL_COLUMNS
        || rows > MAX_TERMINAL_ROWS
        || columns
            .checked_mul(rows)
            .is_none_or(|cells| cells > MAX_TERMINAL_CELLS)
    {
        return Err(TerminalSizeError::TooLarge);
    }
    Ok(())
}

/// A keyboard action that can be encoded without depending on a window API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Character(char),
    Enter,
    Tab,
    Backspace,
    Escape,
    Up,
    Down,
    Right,
    Left,
    Home,
    End,
    Insert,
    Delete,
    PageUp,
    PageDown,
    Function(u8),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub alt: bool,
    pub control: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaintStats {
    pub damage: TerminalDamage,
    pub rows: usize,
    pub primitives: usize,
}

#[derive(Debug)]
pub struct RowPaint {
    pub row: usize,
    pub items: Vec<DrawItem>,
}

#[derive(Debug)]
pub struct PaintDelta {
    pub damage: TerminalDamage,
    pub rows: Vec<RowPaint>,
}

/// Rio's VT state and a reusable snapshot buffer. The model is safe to share
/// between native and browser targets because Rio's PTY feature is disabled.
pub struct Terminal {
    core: Crosswords<VoidListener>,
    parser: Processor,
    rows: Vec<Row<Square>>,
    row_styles: Vec<Vec<Style>>,
    extras: FxHashMap<u16, rio_vt::crosswords::square::Extras>,
    last_cursor: Option<Pos>,
    last_display_offset: Option<usize>,
}

impl Terminal {
    pub fn new(columns: usize, rows: usize) -> Result<Self, TerminalSizeError> {
        validate_size(columns, rows)?;
        Ok(Self {
            core: Crosswords::new(
                CrosswordsSize::new(columns, rows),
                CursorShape::Block,
                VoidListener,
                WindowId::from(0),
                0,
                10_000,
            ),
            parser: Processor::default(),
            rows: Vec::new(),
            row_styles: Vec::new(),
            extras: FxHashMap::default(),
            last_cursor: None,
            last_display_offset: None,
        })
    }

    pub fn feed(&mut self, output: &[u8]) {
        self.parser.advance(&mut self.core, output);
    }

    pub fn resize(&mut self, columns: usize, rows: usize) -> Result<(), TerminalSizeError> {
        validate_size(columns, rows)?;
        self.core.resize(CrosswordsSize::new(columns, rows));
        Ok(())
    }

    pub fn dimensions(&self) -> (usize, usize) {
        (self.core.columns(), self.core.screen_lines())
    }

    pub fn mode(&self) -> Mode {
        self.core.mode()
    }

    pub fn scroll_lines(&mut self, delta: i32) {
        self.core.scroll_display(Scroll::Delta(delta));
    }

    /// Copies the visible grid to an allocated string for diagnostics and
    /// recorded-output assertions. Cell width is preserved as spaces.
    pub fn screen_text(&self) -> String {
        let mut text = String::new();
        let offset = self.core.display_offset() as i32;
        for row in 0..self.core.screen_lines() {
            if row > 0 {
                text.push('\n');
            }
            for col in 0..self.core.columns() {
                let pos = Pos::new(Line(row as i32 - offset), Column(col));
                let square = self.core.grid[pos];
                if square.wide() == Wide::Spacer || square.c() == '\0' {
                    text.push(' ');
                } else {
                    text.extend(self.core.grid.cell_text(pos));
                }
            }
        }
        text
    }

    /// Encode a key using the terminal's current cursor-key mode.
    /// Printable text should normally arrive as a committed text event;
    /// `Character` is mainly for modified keys such as Control-C.
    pub fn key(&self, key: Key, modifiers: Modifiers) -> Vec<u8> {
        let mut bytes = match key {
            Key::Character(c) if modifiers.control && c.is_ascii_alphabetic() => {
                vec![(c.to_ascii_uppercase() as u8) & 0x1f]
            }
            Key::Character(c) => c.to_string().into_bytes(),
            Key::Enter => vec![b'\r'],
            Key::Tab if modifiers.shift => b"\x1b[Z".to_vec(),
            Key::Tab => vec![b'\t'],
            Key::Backspace => vec![0x7f],
            Key::Escape => vec![0x1b],
            Key::Up | Key::Down | Key::Right | Key::Left => {
                let suffix = match key {
                    Key::Up => b'A',
                    Key::Down => b'B',
                    Key::Right => b'C',
                    _ => b'D',
                };
                vec![
                    0x1b,
                    if self.mode().contains(Mode::APP_CURSOR) {
                        b'O'
                    } else {
                        b'['
                    },
                    suffix,
                ]
            }
            Key::Home => b"\x1b[H".to_vec(),
            Key::End => b"\x1b[F".to_vec(),
            Key::Insert => b"\x1b[2~".to_vec(),
            Key::Delete => b"\x1b[3~".to_vec(),
            Key::PageUp => b"\x1b[5~".to_vec(),
            Key::PageDown => b"\x1b[6~".to_vec(),
            Key::Function(number) => function_key(number),
        };
        if modifiers.alt {
            bytes.insert(0, 0x1b);
        }
        bytes
    }

    pub fn paste(&self, text: &str) -> Vec<u8> {
        // Newlines in pasted text are sent as carriage returns to a PTY.
        let normalized = text.replace("\r\n", "\n").replace('\n', "\r");
        if self.mode().contains(Mode::BRACKETED_PASTE) {
            let mut bytes = b"\x1b[200~".to_vec();
            bytes.extend_from_slice(normalized.as_bytes());
            bytes.extend_from_slice(b"\x1b[201~");
            bytes
        } else {
            normalized.into_bytes()
        }
    }

    /// Encode a button report in SGR or legacy X10 mouse mode. Coordinates
    /// are zero-based terminal cells; reporting protocols use one-based cells.
    pub fn mouse_button(
        &self,
        button: MouseButton,
        column: usize,
        row: usize,
        pressed: bool,
        modifiers: Modifiers,
    ) -> Option<Vec<u8>> {
        let mode = self.mode();
        if !mode.intersects(Mode::MOUSE_MODE)
            || column >= self.core.columns()
            || row >= self.core.screen_lines()
        {
            return None;
        }
        if !pressed && mode.contains(Mode::MOUSE_REPORT_X10) {
            return None;
        }
        let base = match button {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
            MouseButton::WheelUp => 64,
            MouseButton::WheelDown => 65,
        };
        let code = base
            + if modifiers.shift { 4 } else { 0 }
            + if modifiers.alt { 8 } else { 0 }
            + if modifiers.control { 16 } else { 0 };
        self.mouse_report(code, column, row, pressed)
    }

    pub fn mouse_motion(
        &self,
        button: Option<MouseButton>,
        column: usize,
        row: usize,
    ) -> Option<Vec<u8>> {
        let mode = self.mode();
        if !mode.intersects(Mode::MOUSE_MOTION | Mode::MOUSE_DRAG)
            || column >= self.core.columns()
            || row >= self.core.screen_lines()
        {
            return None;
        }
        let code = if let Some(button) = button {
            if !mode.contains(Mode::MOUSE_DRAG) && !mode.contains(Mode::MOUSE_MOTION) {
                return None;
            }
            match button {
                MouseButton::Left => 32,
                MouseButton::Middle => 33,
                MouseButton::Right => 34,
                MouseButton::WheelUp | MouseButton::WheelDown => return None,
            }
        } else if mode.contains(Mode::MOUSE_MOTION) {
            35
        } else {
            return None;
        };
        self.mouse_report(code, column, row, true)
    }

    fn mouse_report(&self, code: u8, column: usize, row: usize, pressed: bool) -> Option<Vec<u8>> {
        if self.mode().contains(Mode::SGR_MOUSE) {
            let suffix = if pressed { 'M' } else { 'm' };
            Some(format!("\x1b[<{code};{};{}{suffix}", column + 1, row + 1).into_bytes())
        } else {
            let (Ok(x), Ok(y)) = (u8::try_from(column + 33), u8::try_from(row + 33)) else {
                return None;
            };
            Some(vec![
                0x1b,
                b'[',
                b'M',
                (if pressed { code } else { 3 }) + 32,
                x,
                y,
            ])
        }
    }

    /// Returns paint items grouped by contiguous foreground and background
    /// style. The returned items can be published as a BBUI render fragment.
    /// A native host should pass a measured monospace font to its text style.
    pub fn paint(
        &mut self,
        bounds: ClipRect,
        metrics: CellMetrics,
        z: i32,
    ) -> (Vec<DrawItem>, PaintStats) {
        self.paint_with_text_style(bounds, metrics, z, None)
    }

    /// Paint with a host supplied Bevy text style. Use a monospace font and
    /// metrics measured at its actual size; `MONOSPACE_FONT` is bundled for
    /// native and WASM hosts that do not already carry one.
    pub fn paint_with_text_style(
        &mut self,
        bounds: ClipRect,
        metrics: CellMetrics,
        z: i32,
        text_style: Option<&TextRenderStyle>,
    ) -> (Vec<DrawItem>, PaintStats) {
        if !metrics.is_valid() || !valid_bounds(bounds) {
            return (
                Vec::new(),
                PaintStats {
                    damage: TerminalDamage::Noop,
                    rows: 0,
                    primitives: 0,
                },
            );
        }
        let offset = self.core.display_offset();
        let damage = if self.last_display_offset != Some(offset) {
            TerminalDamage::Full
        } else {
            self.core
                .peek_damage_event()
                .unwrap_or(TerminalDamage::Noop)
        };
        self.core.snapshot_visible(
            &damage,
            &mut self.rows,
            &mut self.row_styles,
            &mut self.extras,
        );
        let mut items = Vec::new();
        items.push(DrawItem {
            clip: bounds,
            z,
            primitive: Primitive::RoundedRect {
                rect: bounds,
                radius: 0.0,
                color: palette_background(),
            },
        });
        for row in 0..self.rows.len() {
            self.paint_row(row, bounds, metrics, z + 1, text_style, &mut items);
        }
        let cursor = self.core.cursor();
        if offset == 0 && cursor.pos.row.0 >= 0 && (cursor.pos.row.0 as usize) < self.rows.len() {
            self.paint_cursor(
                cursor.pos,
                cursor.content,
                bounds,
                metrics,
                z + 2,
                &mut items,
            );
        }
        self.last_cursor = (offset == 0).then_some(cursor.pos);
        self.last_display_offset = Some(offset);
        self.core.reset_damage();
        let stats = PaintStats {
            damage,
            rows: self.rows.len(),
            primitives: items.len(),
        };
        (items, stats)
    }

    /// Paint only dirty rows. Publish each returned row as a retained BBUI
    /// fragment keyed by a stable entity. `force_full` must be set when the
    /// viewport, font metrics, or palette changes outside the VT stream.
    pub fn paint_delta(
        &mut self,
        bounds: ClipRect,
        metrics: CellMetrics,
        z: i32,
        text_style: Option<&TextRenderStyle>,
        force_full: bool,
    ) -> PaintDelta {
        if !metrics.is_valid() || !valid_bounds(bounds) {
            return PaintDelta {
                damage: TerminalDamage::Noop,
                rows: Vec::new(),
            };
        }
        if self.mode().contains(Mode::SYNC_UPDATE) && !force_full {
            return PaintDelta {
                damage: TerminalDamage::Noop,
                rows: Vec::new(),
            };
        }
        let display_offset = self.core.display_offset();
        let damage = if self.last_display_offset != Some(display_offset) {
            TerminalDamage::Full
        } else {
            self.core
                .peek_damage_event()
                .unwrap_or(TerminalDamage::Noop)
        };
        let rows = self.core.screen_lines();
        let offset = display_offset as i32;
        let mut dirty = vec![force_full || damage == TerminalDamage::Full; rows];
        if !force_full && damage != TerminalDamage::Full {
            for (row, changed) in dirty.iter_mut().enumerate() {
                *changed = self.core.grid[Line(row as i32 - offset)].dirty;
            }
        }
        let cursor = self.core.cursor();
        let visible_cursor = (display_offset == 0).then_some(cursor.pos);
        if self.last_cursor != visible_cursor || damage == TerminalDamage::CursorOnly {
            for pos in [self.last_cursor, visible_cursor].into_iter().flatten() {
                if pos.row.0 >= 0
                    && let Some(changed) = dirty.get_mut(pos.row.0 as usize)
                {
                    *changed = true;
                }
            }
        }
        self.core.snapshot_visible(
            &damage,
            &mut self.rows,
            &mut self.row_styles,
            &mut self.extras,
        );
        let mut changed_rows = Vec::new();
        for (row, changed) in dirty.into_iter().enumerate() {
            if !changed {
                continue;
            }
            let y = bounds.y + row as f32 * metrics.height;
            let row_rect = ClipRect {
                x: bounds.x,
                y,
                width: bounds.width,
                height: metrics.height.min((bounds.y + bounds.height - y).max(0.0)),
            };
            let mut items = vec![DrawItem {
                clip: bounds,
                z,
                primitive: Primitive::RoundedRect {
                    rect: row_rect,
                    radius: 0.0,
                    color: palette_background(),
                },
            }];
            self.paint_row(row, bounds, metrics, z + 1, text_style, &mut items);
            if display_offset == 0 && cursor.pos.row.0 == row as i32 {
                self.paint_cursor(
                    cursor.pos,
                    cursor.content,
                    bounds,
                    metrics,
                    z + 3,
                    &mut items,
                );
            }
            changed_rows.push(RowPaint { row, items });
        }
        self.last_cursor = visible_cursor;
        self.last_display_offset = Some(display_offset);
        self.core.reset_damage();
        PaintDelta {
            damage,
            rows: changed_rows,
        }
    }

    fn paint_cursor(
        &self,
        position: Pos,
        shape: CursorShape,
        bounds: ClipRect,
        metrics: CellMetrics,
        z: i32,
        items: &mut Vec<DrawItem>,
    ) {
        if shape == CursorShape::Hidden
            || position.row.0 < 0
            || position.col.0 >= self.core.columns()
        {
            return;
        }
        let rect = ClipRect {
            x: bounds.x + position.col.0 as f32 * metrics.width,
            y: bounds.y + position.row.0 as f32 * metrics.height,
            width: metrics.width,
            height: metrics.height,
        };
        let color = Rgba::new(0.75, 0.85, 0.9, 1.0);
        let primitive = match shape {
            CursorShape::Block => Primitive::RoundedBorder {
                rect,
                radius: 0.0,
                width: 1.5,
                color,
            },
            CursorShape::Underline => Primitive::RoundedRect {
                rect: ClipRect {
                    y: rect.y + rect.height - 2.0,
                    height: 2.0,
                    ..rect
                },
                radius: 0.0,
                color,
            },
            CursorShape::Beam => Primitive::RoundedRect {
                rect: ClipRect { width: 2.0, ..rect },
                radius: 0.0,
                color,
            },
            CursorShape::Hidden => return,
        };
        items.push(DrawItem {
            clip: bounds,
            z,
            primitive,
        });
    }

    fn paint_row(
        &self,
        row: usize,
        bounds: ClipRect,
        metrics: CellMetrics,
        z: i32,
        text_style: Option<&TextRenderStyle>,
        items: &mut Vec<DrawItem>,
    ) {
        let visible_cols = self
            .core
            .columns()
            .min((bounds.width / metrics.width).ceil().max(0.0) as usize);
        let y = bounds.y + row as f32 * metrics.height;
        if y >= bounds.y + bounds.height {
            return;
        }
        let mut col = 0;
        while col < visible_cols {
            let cell = self.rows[row][Column(col)];
            let style = self.row_styles[row][col];
            let (fg, bg) = effective_colors(cell, style);
            let start = col;
            let mut text = String::new();
            while col < visible_cols {
                let next = self.rows[row][Column(col)];
                let next_style = self.row_styles[row][col];
                if effective_colors(next, next_style) != (fg, bg) || next_style != style {
                    break;
                }
                // A wide glyph gets its own text primitive so the following
                // cell starts at the VT grid position even when fallback font
                // shaping gives the glyph a different visual advance.
                if col > start && next.wide() != Wide::Narrow {
                    break;
                }
                if next.wide() == Wide::Spacer {
                    text.push(' ');
                    col += 1;
                    break;
                }
                if next.content_tag() == ContentTag::Codepoint && next.c() != '\0' {
                    let pos = Pos::new(
                        Line(row as i32 - self.core.display_offset() as i32),
                        Column(col),
                    );
                    text.extend(self.core.grid.cell_text(pos));
                } else {
                    text.push(' ');
                }
                col += 1;
                if next.wide() == Wide::Wide {
                    if col < visible_cols && self.rows[row][Column(col)].wide() == Wide::Spacer {
                        col += 1;
                    }
                    break;
                }
            }
            let x = bounds.x + start as f32 * metrics.width;
            if bg != palette_background() {
                items.push(DrawItem {
                    clip: bounds,
                    z,
                    primitive: Primitive::RoundedRect {
                        rect: ClipRect {
                            x,
                            y,
                            width: (col - start) as f32 * metrics.width,
                            height: metrics.height,
                        },
                        radius: 0.0,
                        color: bg,
                    },
                });
            }
            if !text.trim().is_empty() {
                let mut style_for_text = text_style.cloned();
                if let Some(font) = style_for_text
                    .as_mut()
                    .and_then(|style| style.font.as_mut())
                {
                    if style.flags.contains(StyleFlags::BOLD) {
                        font.weight = bevy::text::FontWeight::BOLD;
                    }
                    if style.flags.contains(StyleFlags::ITALIC) {
                        font.style = bevy::text::FontStyle::Italic;
                    }
                }
                items.push(DrawItem {
                    clip: bounds,
                    z: z + 1,
                    primitive: Primitive::TextWrapped {
                        origin: [x, y],
                        text,
                        color: fg,
                        max_width: (col - start) as f32 * metrics.width,
                        wrap: false,
                        style: style_for_text,
                    },
                });
            }
            if style.flags.intersects(StyleFlags::ALL_UNDERLINES) {
                let underline = style.underline_color.map(color).unwrap_or(fg);
                let line_y = y + metrics.height - 2.0;
                items.push(DrawItem {
                    clip: bounds,
                    z: z + 2,
                    primitive: Primitive::Line {
                        from: [x, line_y],
                        to: [x + (col - start) as f32 * metrics.width, line_y],
                        width: 1.0,
                        color: underline,
                    },
                });
                if style.flags.contains(StyleFlags::DOUBLE_UNDERLINE) {
                    items.push(DrawItem {
                        clip: bounds,
                        z: z + 2,
                        primitive: Primitive::Line {
                            from: [x, line_y - 3.0],
                            to: [x + (col - start) as f32 * metrics.width, line_y - 3.0],
                            width: 1.0,
                            color: underline,
                        },
                    });
                }
            }
            if style.flags.contains(StyleFlags::STRIKEOUT) {
                let strike_y = y + metrics.height * 0.52;
                items.push(DrawItem {
                    clip: bounds,
                    z: z + 2,
                    primitive: Primitive::Line {
                        from: [x, strike_y],
                        to: [x + (col - start) as f32 * metrics.width, strike_y],
                        width: 1.0,
                        color: fg,
                    },
                });
            }
        }
    }
}

fn function_key(number: u8) -> Vec<u8> {
    match number {
        1..=4 => vec![0x1b, b'O', b'P' + number - 1],
        5 => b"\x1b[15~".to_vec(),
        6 => b"\x1b[17~".to_vec(),
        7 => b"\x1b[18~".to_vec(),
        8 => b"\x1b[19~".to_vec(),
        9 => b"\x1b[20~".to_vec(),
        10 => b"\x1b[21~".to_vec(),
        11 => b"\x1b[23~".to_vec(),
        12 => b"\x1b[24~".to_vec(),
        _ => Vec::new(),
    }
}

fn effective_colors(square: Square, style: Style) -> (Rgba, Rgba) {
    let mut foreground = color(style.fg);
    let mut background = match square.content_tag() {
        ContentTag::BgPalette => color(AnsiColor::Indexed(square.bg_palette_index())),
        ContentTag::BgRgb => {
            let (r, g, b) = square.bg_rgb();
            rgb(r, g, b)
        }
        ContentTag::Codepoint => color(style.bg),
    };
    if style.flags.contains(StyleFlags::INVERSE) {
        std::mem::swap(&mut foreground, &mut background);
    }
    if style.flags.contains(StyleFlags::DIM) {
        foreground = foreground.mix(background, 0.45);
    }
    if style.flags.contains(StyleFlags::HIDDEN) {
        foreground = background;
    }
    (foreground, background)
}

fn palette_background() -> Rgba {
    rgb(12, 17, 24)
}

fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        1.0,
    )
}

fn color(color: AnsiColor) -> Rgba {
    const BASIC: [(u8, u8, u8); 16] = [
        (20, 25, 32),
        (225, 85, 84),
        (80, 190, 130),
        (230, 190, 95),
        (98, 150, 229),
        (194, 119, 210),
        (93, 190, 207),
        (213, 220, 229),
        (91, 100, 112),
        (255, 117, 116),
        (118, 220, 157),
        (255, 215, 125),
        (137, 180, 245),
        (219, 151, 235),
        (135, 218, 228),
        (245, 248, 250),
    ];
    match color {
        AnsiColor::Spec(value) => rgb(value.r, value.g, value.b),
        AnsiColor::Named(NamedColor::Background) => palette_background(),
        AnsiColor::Named(NamedColor::Foreground) => rgb(218, 226, 233),
        AnsiColor::Named(named) => {
            let index = named as usize;
            if index < BASIC.len() {
                let (r, g, b) = BASIC[index];
                rgb(r, g, b)
            } else {
                rgb(218, 226, 233)
            }
        }
        AnsiColor::Indexed(index) if index < 16 => {
            let (r, g, b) = BASIC[index as usize];
            rgb(r, g, b)
        }
        AnsiColor::Indexed(index) if index < 232 => {
            let index = index - 16;
            let channel = |part: u8| if part == 0 { 0 } else { 55 + 40 * part };
            rgb(
                channel(index / 36),
                channel((index / 6) % 6),
                channel(index % 6),
            )
        }
        AnsiColor::Indexed(index) => {
            let value = 8 + (index - 232) * 10;
            rgb(value, value, value)
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
