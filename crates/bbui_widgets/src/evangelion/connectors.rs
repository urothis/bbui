//! Controlled connector wall state and source-matched geometry.

use std::sync::OnceLock;

use super::{EvangelionPreset, EvangelionTheme};
use crate::{WidgetNode, WidgetSpec};
use bbui_style::Rgba;
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::{Component, Resource};

pub const CONNECTORS_TOTAL: usize = 95;
pub const CONNECTORS_WALL_WIDTH: f32 = 1060.0;
pub const CONNECTORS_WALL_HEIGHT: f32 = 520.0;
pub const CONNECTORS_SWEEP_MS: u32 = 2652;

/// Static source wiring in wall units. Paths are prepared once and shared by
/// every wall; a seating or sweep update only changes connector paint.
pub(crate) struct ConnectorWiring {
    pub traces: Vec<Vec<[f32; 2]>>,
    pub absolute_traces: Vec<Vec<[f32; 2]>>,
    pub nodes: Vec<[f32; 2]>,
    pub labels: Vec<ConnectorWiringLabel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectorLabelKind {
    Code,
    Number,
    Note,
    Caption,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectorLabelAlign {
    Left,
    Right,
    Center,
}

pub(crate) struct ConnectorWiringLabel {
    pub at: [f32; 2],
    pub text: String,
    pub kind: ConnectorLabelKind,
    pub align: ConnectorLabelAlign,
    pub absolute: bool,
}

/// Snapshot of the static wall layer. It changes only with styling, wiring
/// visibility, or layout, never with the seating/sweep animation.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub(crate) struct ConnectorWiringPaint {
    pub colors: ConnectorColors,
    pub preset: super::EvangelionPreset,
    pub traces: bool,
    pub absolute_lines: bool,
    pub labels: ConnectorLabels,
    pub font: bbui_text::UiFontFace,
    pub number_color: Rgba,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConnectorFrame {
    pub origin: [f32; 2],
    pub scale: f32,
}

pub fn connector_frame(bounds: [f32; 4]) -> Option<ConnectorFrame> {
    let [x, y, width, height] = bounds;
    if !bounds.into_iter().all(f32::is_finite) || width < 300.0 || height < 160.0 {
        return None;
    }
    let scale = (width / CONNECTORS_WALL_WIDTH).min(height / CONNECTORS_WALL_HEIGHT);
    Some(ConnectorFrame {
        origin: [x, y + (height - CONNECTORS_WALL_HEIGHT * scale) * 0.5],
        scale,
    })
}

pub fn connector_at(frame: ConnectorFrame, position: [f32; 2]) -> Option<usize> {
    let x = (position[0] - frame.origin[0]) / frame.scale;
    let y = (position[1] - frame.origin[1]) / frame.scale;
    connector_order()
        .iter()
        .enumerate()
        .filter_map(|(index, bar)| {
            let t = (x - bar.x) / 78.0;
            if !(0.0..=1.0).contains(&t) {
                return None;
            }
            let rise = if bar.slope < 0.0 {
                -bar.slope * (1.0 - t)
            } else {
                bar.slope * t
            };
            let distance = (y - (bar.band + 13.0 + rise)).abs();
            (distance <= 16.0).then_some((index, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorPreset {
    Standby,
    Contact,
    Critical,
    Berserk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorVariant {
    Slab,
    Coupling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorLabels {
    All,
    Codes,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorError {
    UnknownId,
    InvalidIndex,
    InvalidProgress,
    InvalidTiming,
    InvalidColors,
}

/// Host-clocked source autoplay. `tick` advances once per `step_ms` while the
/// surface is visible; a paused or reduced-motion host simply keeps tick at 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnectorAutoplay {
    pub step_ms: u32,
    pub seated_hold_ms: u32,
    pub severed_hold_ms: u32,
}

impl Default for ConnectorAutoplay {
    fn default() -> Self {
        Self {
            step_ms: 60,
            seated_hold_ms: 2600,
            severed_hold_ms: 900,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConnectorColors {
    pub background: Rgba,
    pub seated: [Rgba; 2],
    pub severed: [Rgba; 2],
    pub contact: Rgba,
    pub traces: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub plate: Rgba,
}

impl ConnectorColors {
    pub fn from_theme(theme: &EvangelionTheme) -> Self {
        let p = theme.palette;
        Self {
            background: p.background,
            seated: [p.live, p.caution],
            severed: [p.danger, p.danger],
            contact: p.live,
            traces: p.border,
            text: if theme.preset == EvangelionPreset::Original {
                p.live
            } else {
                p.caution
            },
            muted: p.muted,
            plate: p.caution,
        }
    }

    fn valid(self) -> bool {
        [
            self.background,
            self.seated[0],
            self.seated[1],
            self.severed[0],
            self.severed[1],
            self.contact,
            self.traces,
            self.text,
            self.muted,
            self.plate,
        ]
        .into_iter()
        .all(Rgba::is_finite)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConnectorSeating {
    bits: [u32; 3],
}

impl ConnectorSeating {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn preset(preset: ConnectorPreset) -> Self {
        let mut state = Self::empty();
        for (index, bar) in connector_order().iter().enumerate() {
            let row = bar.row;
            let seated = match preset {
                ConnectorPreset::Standby => true,
                ConnectorPreset::Contact => {
                    !((bar.column == 'j' && row >= 8)
                        || (bar.column == 'k' && row >= 9)
                        || (bar.column == 'i' && row == 7)
                        || (bar.column == 'c' && row >= 9))
                }
                ConnectorPreset::Critical => {
                    !(bar.column == 'j'
                        || bar.column == 'k'
                        || (bar.column == 'i' && row >= 4)
                        || (bar.column == 'c' && row > 6)
                        || (bar.column == 'g' && row == 1))
                }
                ConnectorPreset::Berserk => {
                    bar.column == 'a'
                        || bar.column == 'b'
                        || (bar.column == 'c' && row < 6)
                        || (bar.column == 'd' && row < 3)
                }
            };
            state.set_index(index, seated);
        }
        state
    }

    pub fn from_ids<'a>(ids: impl IntoIterator<Item = &'a str>) -> Result<Self, ConnectorError> {
        let mut state = Self::empty();
        for id in ids {
            let Some(index) = connector_order().iter().position(|bar| bar.id == id) else {
                return Err(ConnectorError::UnknownId);
            };
            state.set_index(index, true);
        }
        Ok(state)
    }

    pub fn is_seated(self, index: usize) -> bool {
        index < CONNECTORS_TOTAL && (self.bits[index / 32] & (1 << (index % 32))) != 0
    }

    pub fn set_index(&mut self, index: usize, seated: bool) -> bool {
        if index >= CONNECTORS_TOTAL {
            return false;
        }
        let bit = 1 << (index % 32);
        let entry = &mut self.bits[index / 32];
        let before = (*entry & bit) != 0;
        if seated {
            *entry |= bit
        } else {
            *entry &= !bit
        }
        before != seated
    }

    pub fn set_id(&mut self, id: &str, seated: bool) -> Result<bool, ConnectorError> {
        let index = connector_order()
            .iter()
            .position(|bar| bar.id == id)
            .ok_or(ConnectorError::UnknownId)?;
        Ok(self.set_index(index, seated))
    }

    pub fn count(self) -> usize {
        self.bits
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum()
    }

    pub fn ids(self) -> impl Iterator<Item = &'static str> {
        connector_order()
            .iter()
            .enumerate()
            .filter(move |(index, _)| self.is_seated(*index))
            .map(|(_, bar)| bar.id.as_str())
    }

    /// Source-order sweep from severed to the target state. The host owns elapsed time.
    pub fn sweep(target: Self, progress: f32) -> Result<Self, ConnectorError> {
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(ConnectorError::InvalidProgress);
        }
        let elapsed_ms = progress * CONNECTORS_SWEEP_MS as f32;
        let mut state = Self::empty();
        for (index, bar) in connector_order().iter().enumerate() {
            let delay_ms = bar.step as f32 * 230.0 + bar.row as f32 * 16.0 + 160.0;
            if target.is_seated(index) && elapsed_ms >= delay_ms {
                state.set_index(index, true);
            }
        }
        Ok(state)
    }

    /// The published autoplay sequence: seated hold, left-to-right severing,
    /// severed hold, then left-to-right seating. No widget clock is scheduled.
    pub fn autoplay(
        target: Self,
        tick: u64,
        options: ConnectorAutoplay,
    ) -> Result<Self, ConnectorError> {
        if options.step_ms == 0 {
            return Err(ConnectorError::InvalidTiming);
        }
        if tick == 0 {
            return Ok(target);
        }
        let count = target.count() as u64;
        let rest = (options.seated_hold_ms as f64 / options.step_ms as f64)
            .round()
            .max(1.0) as u64;
        let dark = (options.severed_hold_ms as f64 / options.step_ms as f64)
            .round()
            .max(1.0) as u64;
        let at = tick % (rest + count * 2 + dark);
        if at < rest {
            return Ok(target);
        }
        if at >= rest + count && at < rest + count + dark {
            return Ok(Self::empty());
        }
        let mut state = Self::empty();
        let mut ordinal = 0_u64;
        for index in 0..CONNECTORS_TOTAL {
            if !target.is_seated(index) {
                continue;
            }
            let seated = if at < rest + count {
                ordinal > at - rest
            } else {
                ordinal <= at - rest - count - dark
            };
            state.set_index(index, seated);
            ordinal += 1;
        }
        Ok(state)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConnectorBar {
    pub id: String,
    pub code: String,
    pub column: char,
    pub row: u8,
    pub x: f32,
    pub band: f32,
    pub slope: f32,
    pub step: u8,
}

/// Screen-reader representation of one painted connector. The wall keeps its
/// single roving keyboard target; these children expose per-link pressed state.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(summary_tick)]
pub struct ConnectorLinkControl {
    pub owner: Entity,
    pub index: usize,
    pub code: String,
    pub seated: bool,
    pub enabled: bool,
}

/// Enable virtual AccessKit buttons for each connector when an accessibility
/// bridge is installed. The regular wall retains a single roving keyboard target.
#[derive(Resource, Default)]
pub struct ConnectorLinkAccessibility;

pub fn connector_link_bounds(frame: ConnectorFrame, bar: &ConnectorBar, height: f32) -> [f32; 4] {
    let start_y = bar.band + 13.0 + if bar.slope < 0.0 { -bar.slope } else { 0.0 };
    let end_y = bar.band + 13.0 + if bar.slope > 0.0 { bar.slope } else { 0.0 };
    [
        frame.origin[0] + bar.x * frame.scale,
        frame.origin[1] + (start_y.min(end_y) - height * 0.5) * frame.scale,
        78.0 * frame.scale,
        ((start_y - end_y).abs() + height) * frame.scale,
    ]
}

#[derive(Clone, Copy)]
struct Column {
    id: char,
    x: f32,
    y0: f32,
    rows: u8,
    slope: f32,
    step: u8,
    pitch: f32,
    plate_at: Option<u8>,
}

const COLUMNS: [Column; 11] = [
    Column {
        id: 'a',
        x: -6.0,
        y0: -34.0,
        rows: 13,
        slope: 25.0,
        step: 0,
        pitch: 44.0,
        plate_at: None,
    },
    Column {
        id: 'b',
        x: 124.0,
        y0: 4.0,
        rows: 10,
        slope: -25.0,
        step: 1,
        pitch: 44.0,
        plate_at: None,
    },
    Column {
        id: 'c',
        x: 240.0,
        y0: -18.0,
        rows: 12,
        slope: -25.0,
        step: 2,
        pitch: 44.0,
        plate_at: Some(6),
    },
    Column {
        id: 'd',
        x: 356.0,
        y0: -4.0,
        rows: 8,
        slope: 25.0,
        step: 3,
        pitch: 44.0,
        plate_at: None,
    },
    Column {
        id: 'e',
        x: 446.0,
        y0: -4.0,
        rows: 8,
        slope: -25.0,
        step: 4,
        pitch: 44.0,
        plate_at: None,
    },
    Column {
        id: 'f',
        x: 362.0,
        y0: 394.0,
        rows: 2,
        slope: 0.0,
        step: 5,
        pitch: 36.0,
        plate_at: None,
    },
    Column {
        id: 'g',
        x: 452.0,
        y0: 394.0,
        rows: 2,
        slope: 0.0,
        step: 5,
        pitch: 36.0,
        plate_at: None,
    },
    Column {
        id: 'h',
        x: 640.0,
        y0: 6.0,
        rows: 10,
        slope: -25.0,
        step: 6,
        pitch: 44.0,
        plate_at: None,
    },
    Column {
        id: 'i',
        x: 782.0,
        y0: 6.0,
        rows: 8,
        slope: 25.0,
        step: 7,
        pitch: 44.0,
        plate_at: None,
    },
    Column {
        id: 'j',
        x: 892.0,
        y0: -26.0,
        rows: 12,
        slope: 25.0,
        step: 8,
        pitch: 44.0,
        plate_at: None,
    },
    Column {
        id: 'k',
        x: 980.0,
        y0: -26.0,
        rows: 12,
        slope: -25.0,
        step: 9,
        pitch: 44.0,
        plate_at: None,
    },
];

pub(crate) fn connector_wiring() -> &'static ConnectorWiring {
    static WIRING: OnceLock<ConnectorWiring> = OnceLock::new();
    WIRING.get_or_init(|| {
        let band = |column: Column, row: u8| column.y0 + f32::from(row) * column.pitch;
        let (b, c, d, e, f, g, h, i, j, k) = (
            COLUMNS[1],
            COLUMNS[2],
            COLUMNS[3],
            COLUMNS[4],
            COLUMNS[5],
            COLUMNS[6],
            COLUMNS[7],
            COLUMNS[8],
            COLUMNS[9],
            COLUMNS[10],
        );
        let mut traces = Vec::new();
        let mut absolute_traces = Vec::new();
        let mut nodes = Vec::new();
        let mut labels = Vec::new();
        macro_rules! label {
            ($x:expr, $y:expr, $text:expr, $kind:expr, $align:expr, $absolute:expr) => {
                labels.push(ConnectorWiringLabel {
                    at: [$x, $y],
                    text: ($text).into(),
                    kind: $kind,
                    align: $align,
                    absolute: $absolute,
                })
            };
        }
        for column in [b, c, h, j] {
            let x = column.x + 78.0 * 0.82;
            traces.push(vec![[x, -10.0], [x, CONNECTORS_WALL_HEIGHT + 10.0]]);
        }
        for row in 0..b.rows {
            let low = band(b, row) + 25.0 + 26.0;
            traces.push(vec![[b.x - 58.0, low - 1.0], [b.x, low - 1.0]]);
            label!(
                b.x - 6.0,
                low - 14.0,
                (61 + u32::from(row)).to_string(),
                ConnectorLabelKind::Number,
                ConnectorLabelAlign::Right,
                false
            );
            label!(
                b.x - 3.0,
                band(b, row) + 21.0,
                format!("E{}", 13 + u32::from(row)),
                ConnectorLabelKind::Code,
                ConnectorLabelAlign::Right,
                false
            );
        }
        for (b_row, c_row) in [(1, 0), (2, 1)] {
            traces.push(vec![
                [b.x + 78.0, band(b, b_row) + 8.0],
                [c.x - 4.0, band(c, c_row) + 25.0 + 4.0],
            ]);
        }
        label!(
            214.0,
            band(b, 1) + 30.0,
            "KGTC01001",
            ConnectorLabelKind::Note,
            ConnectorLabelAlign::Center,
            false
        );
        for row in 0..c.rows {
            if c.plate_at
                .is_some_and(|plate| row == plate || row == plate + 1)
            {
                continue;
            }
            label!(
                c.x - 4.0,
                band(c, row) + 31.0,
                format!("F{}", 21 + u32::from(row)),
                ConnectorLabelKind::Code,
                ConnectorLabelAlign::Right,
                false
            );
        }
        let plate = band(c, 6);
        absolute_traces.push(vec![
            [c.x - 16.0, plate + 25.0 + 14.0],
            [c.x - 42.0, plate + 25.0 + 14.0],
            [c.x - 42.0, plate + 25.0 + 26.0],
            [c.x - 30.0, plate + 25.0 + 26.0],
            [c.x - 30.0, CONNECTORS_WALL_HEIGHT + 10.0],
        ]);
        absolute_traces.push(vec![
            [c.x - 30.0, plate + 25.0 + 14.0],
            [c.x - 30.0, plate + 25.0 + 4.0],
        ]);
        for (start_y, top_x) in [(12.0, 16.0), (20.0, 30.0)] {
            absolute_traces.push(vec![
                [c.x + 78.0 + 6.0, plate + start_y],
                [c.x + 78.0 + top_x, plate + start_y],
                [c.x + 78.0 + top_x, -10.0],
            ]);
        }
        label!(
            c.x + 4.0,
            plate + 44.0 + 25.0 + 10.0,
            "ABSOLUTE-L",
            ConnectorLabelKind::Caption,
            ConnectorLabelAlign::Left,
            true
        );
        for x in [c.x + 87.0, c.x + 101.0] {
            label!(
                x,
                plate - 74.0,
                "ABSOLUTE-LINE",
                ConnectorLabelKind::Vertical,
                ConnectorLabelAlign::Left,
                true
            );
        }
        let c_bus = 344.0;
        traces.push(vec![
            [c_bus, band(d, 0) + 6.0],
            [c_bus, band(d, d.rows - 1) + 40.0],
        ]);
        for row in 0..d.rows {
            let y = band(d, row) + 8.0;
            traces.push(vec![[c_bus, y], [d.x, y]]);
            nodes.push([c_bus, y]);
        }
        label!(
            c_bus + 4.0,
            band(d, d.rows - 1) + 58.0,
            "ATCK01100",
            ConnectorLabelKind::Note,
            ConnectorLabelAlign::Left,
            false
        );
        for row in 0..2 {
            let y = band(f, row) + 13.0;
            traces.push(vec![[c_bus, y], [f.x, y]]);
            traces.push(vec![[f.x + 78.0, y], [g.x, y]]);
            traces.push(vec![
                [g.x + 78.0, y],
                [g.x + 96.0, y],
                [g.x + 96.0, y + 30.0 - f32::from(row) * 15.0],
                [h.x - 60.0, y + 30.0 - f32::from(row) * 15.0],
            ]);
            nodes.push([g.x + 96.0, y]);
        }
        traces.push(vec![
            [c_bus, band(d, d.rows - 1) + 40.0],
            [c_bus, band(f, 1) + 13.0],
        ]);
        label!(
            f.x + 6.0,
            band(f, 1) + 48.0,
            "GTGA0110101",
            ConnectorLabelKind::Note,
            ConnectorLabelAlign::Left,
            false
        );
        let address_bus = 590.0;
        traces.push(vec![
            [address_bus, band(h, 0) + 25.0 + 6.0],
            [address_bus, CONNECTORS_WALL_HEIGHT + 10.0],
        ]);
        for row in 0..8 {
            let y = band(h, row) + 25.0 + 8.0;
            traces.push(vec![[address_bus, y], [h.x, y]]);
            label!(
                address_bus - 6.0,
                y,
                format!("K{:04}", 131 + u32::from(row)),
                ConnectorLabelKind::Code,
                ConnectorLabelAlign::Right,
                false
            );
            label!(
                address_bus + 6.0,
                y - 10.0,
                format!("{:05b}", 9 + u32::from(row)),
                ConnectorLabelKind::Note,
                ConnectorLabelAlign::Left,
                false
            );
        }
        for row in (0..e.rows).step_by(2) {
            let y = band(e, row) + 8.0;
            traces.push(vec![
                [e.x + 78.0, y],
                [e.x + 96.0, y],
                [e.x + 96.0, y + 10.0],
                [address_bus - 46.0, y + 10.0],
            ]);
        }
        let bracket = band(h, 8) + 25.0 + 8.0;
        traces.extend([
            vec![[address_bus, bracket], [address_bus + 22.0, bracket]],
            vec![
                [address_bus + 22.0, bracket - 20.0],
                [address_bus + 22.0, bracket + 40.0],
            ],
            vec![[address_bus + 22.0, bracket - 20.0], [h.x, bracket - 20.0]],
            vec![[address_bus + 22.0, bracket + 40.0], [h.x, bracket + 40.0]],
        ]);
        nodes.extend([
            [address_bus, bracket],
            [address_bus, band(h, 0) + 25.0 + 8.0],
        ]);
        for row in 0..i.rows {
            label!(
                (h.x + 78.0 + i.x) * 0.5,
                band(h, row) + 8.0,
                format!("KS-{:05}", 2351 + u32::from(row)),
                ConnectorLabelKind::Code,
                ConnectorLabelAlign::Center,
                false
            );
        }
        label!(
            i.x + 10.0,
            band(i, i.rows - 1) + 72.0,
            "GTGC0100 1010",
            ConnectorLabelKind::Note,
            ConnectorLabelAlign::Left,
            false
        );
        traces.push(vec![
            [h.x + 78.0, band(h, 8) + 10.0],
            [i.x + 84.0, band(h, 8) + 10.0],
            [i.x + 84.0, band(i, i.rows - 1) + 56.0],
        ]);
        traces.push(vec![
            [i.x + 22.0, band(i, i.rows - 1) + 92.0],
            [i.x + 22.0, band(i, i.rows - 1) + 126.0],
            [i.x + 4.0, band(i, i.rows - 1) + 126.0],
        ]);
        for (y, text) in [
            (band(i, i.rows - 1) + 100.0, "KTA"),
            (band(i, i.rows - 1) + 116.0, "01011"),
        ] {
            label!(
                i.x + 30.0,
                y,
                text,
                ConnectorLabelKind::Code,
                ConnectorLabelAlign::Left,
                false
            );
        }
        let g_bus = 878.0;
        traces.push(vec![[g_bus, -10.0], [g_bus, CONNECTORS_WALL_HEIGHT + 10.0]]);
        for row in 0..j.rows {
            let y = band(j, row) + 9.0;
            traces.push(vec![[g_bus, y], [j.x, y]]);
            if row > 0 && row < j.rows - 1 {
                label!(
                    g_bus - 5.0,
                    y,
                    format!("G{}", 22 + u32::from(row)),
                    ConnectorLabelKind::Code,
                    ConnectorLabelAlign::Right,
                    false
                );
            }
        }
        for row in (0..i.rows).step_by(3) {
            let y = band(i, row) + 25.0 + 10.0;
            traces.push(vec![
                [i.x + 78.0, y],
                [i.x + 86.0, y],
                [i.x + 86.0, y + 14.0],
                [g_bus, y + 14.0],
            ]);
            nodes.push([g_bus, y + 14.0]);
        }
        traces.push(vec![
            [k.x + 80.0, band(k, 1)],
            [k.x + 80.0, band(k, 10)],
            [k.x + 38.0, band(k, 10)],
        ]);
        ConnectorWiring {
            traces,
            absolute_traces,
            nodes,
            labels,
        }
    })
}

pub fn connector_order() -> &'static [ConnectorBar] {
    static BARS: OnceLock<Vec<ConnectorBar>> = OnceLock::new();
    BARS.get_or_init(|| {
        let mut bars = Vec::with_capacity(CONNECTORS_TOTAL);
        for col in COLUMNS {
            for row in 0..col.rows {
                if col
                    .plate_at
                    .is_some_and(|plate| row == plate || row == plate + 1)
                {
                    continue;
                }
                let code = match col.id {
                    'a' => format!("R-{:04}", 301 + row as u32),
                    'b' => format!("E{}", 13 + row as u32),
                    'c' => format!("F{}", 21 + row as u32),
                    'd' => format!("C{}", 40 + row as u32),
                    'e' => format!("C{}", 48 + row as u32),
                    'f' => format!("MTA-{:03}", 31 + row as u32),
                    'g' => format!("MTA-{:03}", 41 + row as u32),
                    'h' => format!("KS-{:05}", 2351 + row as u32),
                    'i' => format!("KS-{:05}", 2451 + row as u32),
                    'j' => format!("G{}", 22 + row as u32),
                    _ => format!("G{}", 40 + row as u32),
                };
                bars.push(ConnectorBar {
                    id: format!("{}{}", col.id, row),
                    code,
                    column: col.id,
                    row,
                    x: col.x,
                    band: col.y0 + row as f32 * col.pitch,
                    slope: col.slope,
                    step: col.step,
                });
            }
        }
        debug_assert_eq!(bars.len(), CONNECTORS_TOTAL);
        bars
    })
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvangelionConnectors {
    pub theme: EvangelionTheme,
    pub seating: ConnectorSeating,
    pub variant: ConnectorVariant,
    pub traces: bool,
    pub border_line: bool,
    pub absolute_lines: bool,
    pub labels: ConnectorLabels,
    pub interactive: bool,
    /// Roving keyboard position in the published connector order.
    pub focused_index: usize,
    /// Optional host-clocked sweep position, from 0 to 1.
    pub sweep_front: Option<f32>,
    pub colors: ConnectorColors,
    pub accessible_name: String,
}

impl EvangelionConnectors {
    pub fn new(theme: EvangelionTheme) -> Self {
        let colors = ConnectorColors::from_theme(&theme);
        Self {
            theme,
            seating: ConnectorSeating::preset(ConnectorPreset::Critical),
            variant: ConnectorVariant::Slab,
            traces: true,
            border_line: true,
            absolute_lines: true,
            labels: ConnectorLabels::All,
            interactive: true,
            focused_index: 0,
            sweep_front: None,
            colors,
            accessible_name: "Neural connector wall".into(),
        }
    }

    pub fn validate(&self) -> Result<(), ConnectorError> {
        if self.focused_index >= CONNECTORS_TOTAL {
            return Err(ConnectorError::InvalidIndex);
        }
        if !self.colors.valid() {
            return Err(ConnectorError::InvalidColors);
        }
        if self
            .sweep_front
            .is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
        {
            return Err(ConnectorError::InvalidProgress);
        }
        Ok(())
    }

    pub fn view(self) -> WidgetNode {
        let name = self.accessible_name.clone();
        WidgetNode::new(WidgetSpec::EvangelionConnectors {
            wall: Box::new(self),
        })
        .with_role("group")
        .with_accessible_name(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_and_presets_are_bounded() {
        let bars = connector_order();
        assert_eq!(bars.len(), CONNECTORS_TOTAL);
        assert_eq!(bars[0].id, "a0");
        assert_eq!(bars[13].id, "b0");
        assert_eq!(bars.last().map(|bar| bar.id.as_str()), Some("k11"));
        assert_eq!(
            ConnectorSeating::preset(ConnectorPreset::Standby).count(),
            CONNECTORS_TOTAL
        );
        assert!(
            ConnectorSeating::preset(ConnectorPreset::Critical).count()
                < ConnectorSeating::preset(ConnectorPreset::Contact).count()
        );
        assert!(
            ConnectorSeating::preset(ConnectorPreset::Berserk).count()
                < ConnectorSeating::preset(ConnectorPreset::Critical).count()
        );
        let target = ConnectorSeating::preset(ConnectorPreset::Contact);
        assert_eq!(
            ConnectorSeating::sweep(target, 0.0),
            Ok(ConnectorSeating::empty())
        );
        assert_eq!(ConnectorSeating::sweep(target, 1.0), Ok(target));
        assert_eq!(
            ConnectorSeating::sweep(target, f32::NAN),
            Err(ConnectorError::InvalidProgress)
        );
        assert_eq!(
            ConnectorSeating::from_ids(["a0", "bogus"]),
            Err(ConnectorError::UnknownId)
        );
    }

    #[test]
    fn source_wiring_paths_are_static_and_complete() {
        let wiring = connector_wiring();
        assert_eq!(wiring.traces.len(), 68);
        assert_eq!(wiring.absolute_traces.len(), 4);
        assert_eq!(wiring.nodes.len(), 15);
        assert_eq!(wiring.labels.len(), 73);
        assert!((wiring.traces[0][0][0] - 187.96).abs() < 0.001);
        assert_eq!(wiring.traces[0][0][1], -10.0);
        assert_eq!(wiring.traces[0][1][1], 530.0);
        assert_eq!(
            wiring.absolute_traces[0],
            vec![
                [224.0, 285.0],
                [198.0, 285.0],
                [198.0, 297.0],
                [210.0, 297.0],
                [210.0, 530.0],
            ]
        );
        assert_eq!(
            wiring.traces.last().and_then(|path| path.last()),
            Some(&[1018.0, 414.0])
        );
    }

    #[test]
    fn autoplay_matches_source_hold_sever_and_reseat_order() {
        let target = ConnectorSeating::from_ids(["a0", "b0", "c0"]).unwrap();
        let timing = ConnectorAutoplay {
            step_ms: 100,
            seated_hold_ms: 200,
            severed_hold_ms: 100,
        };
        assert_eq!(ConnectorSeating::autoplay(target, 0, timing), Ok(target));
        assert_eq!(ConnectorSeating::autoplay(target, 1, timing), Ok(target));
        assert_eq!(
            ConnectorSeating::autoplay(target, 2, timing)
                .unwrap()
                .ids()
                .collect::<Vec<_>>(),
            vec!["b0", "c0"]
        );
        assert_eq!(
            ConnectorSeating::autoplay(target, 3, timing)
                .unwrap()
                .ids()
                .collect::<Vec<_>>(),
            vec!["c0"]
        );
        assert_eq!(
            ConnectorSeating::autoplay(target, 5, timing),
            Ok(ConnectorSeating::empty())
        );
        assert_eq!(
            ConnectorSeating::autoplay(target, 6, timing)
                .unwrap()
                .ids()
                .collect::<Vec<_>>(),
            vec!["a0"]
        );
        assert_eq!(ConnectorSeating::autoplay(target, 8, timing), Ok(target));
        assert_eq!(ConnectorSeating::autoplay(target, 9, timing), Ok(target));
        assert_eq!(
            ConnectorSeating::autoplay(
                target,
                2,
                ConnectorAutoplay {
                    step_ms: 0,
                    ..timing
                }
            ),
            Err(ConnectorError::InvalidTiming)
        );
    }
}
