//! Controlled connector wall state and source-matched geometry.

use std::sync::OnceLock;

use super::EvangelionTheme;
use crate::{WidgetNode, WidgetSpec};
use bbui_style::Rgba;
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::{Component, Resource};

pub const CONNECTORS_TOTAL: usize = 95;
pub const CONNECTORS_WALL_WIDTH: f32 = 1060.0;
pub const CONNECTORS_WALL_HEIGHT: f32 = 520.0;
pub const CONNECTORS_SWEEP_MS: u32 = 2652;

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
            text: p.text,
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
