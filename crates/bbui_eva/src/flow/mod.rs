//! Host-owned register graph and deterministic intrusion schedule.

use super::{EvaPreset, EvaTheme};
use bbui_core::{UiFocusable, UiTabIndex};
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_style::Rgba;
use bbui_widgets::{WidgetDefinition, WidgetNode};
use bevy_ecs::{
    entity::Entity,
    prelude::{Component, Resource, World},
};

mod accessibility;
mod runtime;
pub(crate) use accessibility::sync_flow_cell_views;
pub(crate) use runtime::*;
pub use runtime::{FlowEvent, FlowProxyActions};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

pub const FLOW_MAX_NODES: usize = 64;
pub const FLOW_MAX_CELLS: usize = 256;
pub const FLOW_MAX_LINKS: usize = 256;
pub const FLOW_LISTING_LINE: f32 = 10.0;
pub const FLOW_LISTING_ROLL_LINES: usize = 12;
pub const FLOW_LISTING_SCAN_MS_PER_LINE: u32 = 10;

/// One semantic switch for a painted stack cell or listing port. The host
/// still owns the graph and receives the same breach event as a pointer click.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(summary_tick)]
pub struct FlowCellControl {
    pub owner: Entity,
    pub id: String,
    pub label: String,
    pub index: usize,
    pub count: usize,
    pub breached: bool,
    pub selected: bool,
    pub enabled: bool,
}

/// Enable per-cell AccessKit children when installing a custom accessibility
/// bridge. `BbuiPlugin` enables this automatically.
#[derive(Resource, Default)]
pub struct FlowCellAccessibility;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowError {
    TooManyNodes,
    TooManyCells,
    TooManyLinks,
    DuplicateNode,
    DuplicateCell,
    DuplicateLink,
    MissingNode,
    MissingCell,
    InvalidGeometry,
    InvalidTimeline,
    InvalidColors,
    InvalidStyle,
}

/// Per-graph visual controls. Geometry and input continue to share one camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowStyle {
    /// Multiplies source link weights, including doubled links.
    pub link_width: f32,
    /// Multiplies stack, listing, and tag outline widths.
    pub frame_width: f32,
    /// Multiplies text sizes, combined with `EvaTheme::font_scale`.
    pub text_scale: f32,
    /// Strength of the Original background field; zero disables it.
    pub field_strength: f32,
    /// Strength of an optional halo behind graph links.
    pub link_glow: f32,
    /// Multiplies the vertical banner's type and line spacing.
    pub banner_scale: f32,
}

impl Default for FlowStyle {
    fn default() -> Self {
        Self {
            link_width: 1.0,
            frame_width: 1.0,
            text_scale: 1.0,
            field_strength: 1.0,
            link_glow: 0.0,
            banner_scale: 1.0,
        }
    }
}

impl FlowStyle {
    pub fn valid(self) -> bool {
        (0.0..=3.0).contains(&self.link_width)
            && (0.0..=3.0).contains(&self.frame_width)
            && (0.65..=1.5).contains(&self.text_scale)
            && (0.0..=2.0).contains(&self.field_strength)
            && (0.0..=1.0).contains(&self.link_glow)
            && (0.5..=1.5).contains(&self.banner_scale)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlowCell {
    pub id: String,
    pub label: String,
    pub fixed_breach: bool,
}
impl FlowCell {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            fixed_breach: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlowTag {
    pub at: usize,
    pub label: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct FlowBanner {
    pub text: String,
    pub sub: Vec<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct FlowStack {
    pub id: String,
    pub position: [f32; 2],
    pub name: String,
    pub large: bool,
    pub name_top: bool,
    pub gutter_width: Option<f32>,
    pub cell_width: Option<f32>,
    pub tags: Vec<FlowTag>,
    pub cells: Vec<FlowCell>,
    pub banner: Option<FlowBanner>,
}
impl FlowStack {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        position: [f32; 2],
        cells: Vec<FlowCell>,
    ) -> Self {
        Self {
            id: id.into(),
            position,
            name: name.into(),
            large: false,
            name_top: false,
            gutter_width: None,
            cell_width: None,
            tags: Vec::new(),
            cells,
            banner: None,
        }
    }
    pub fn pitch(&self) -> f32 {
        if self.large { 19.0 } else { 16.0 }
    }
    pub fn gap(&self) -> f32 {
        if self.large { 3.5 } else { 3.0 }
    }
    pub fn gutter(&self) -> f32 {
        self.gutter_width
            .unwrap_or(if self.large { 36.0 } else { 34.0 })
    }
    pub fn cell_width(&self) -> f32 {
        self.cell_width
            .unwrap_or(if self.large { 82.0 } else { 70.0 })
    }
    pub fn body_y(&self) -> f32 {
        if self.name_top && !self.name.is_empty() {
            30.0
        } else {
            0.0
        }
    }
    pub fn body_height(&self) -> f32 {
        self.cells.len() as f32 * self.pitch()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlowPort {
    pub id: String,
    pub at: usize,
}
#[derive(Debug, Clone, PartialEq)]
pub struct FlowListingSection {
    pub at: usize,
    pub label: String,
    pub rows: Vec<String>,
}
impl FlowListingSection {
    pub fn new(at: usize, label: impl Into<String>) -> Self {
        Self {
            at,
            label: label.into(),
            rows: Vec::new(),
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct FlowListing {
    pub id: String,
    pub position: [f32; 2],
    pub title: String,
    pub width: f32,
    pub side_width: f32,
    pub lines: Vec<String>,
    /// Up to 12 extra lines that enter below the clipped listing during the
    /// source's stepped breach roll. `generated` supplies all 12.
    pub roll_lines: Vec<String>,
    pub sections: Vec<FlowListingSection>,
    pub ports: Vec<FlowPort>,
    pub fixed_breach: bool,
}
impl FlowListing {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        position: [f32; 2],
        lines: Vec<String>,
    ) -> Self {
        Self {
            id: id.into(),
            position,
            title: title.into(),
            width: 220.0,
            side_width: 96.0,
            lines,
            roll_lines: Vec::new(),
            sections: Vec::new(),
            ports: Vec::new(),
            fixed_breach: false,
        }
    }
    pub fn generated(
        id: impl Into<String>,
        title: impl Into<String>,
        position: [f32; 2],
        seed: u32,
        count: usize,
    ) -> Self {
        const OPS: [&str; 25] = [
            "mov.l", "mov.w", "ldq", "stq", "add", "sub", "cmp/eq", "cmp/hs", "bf", "bt", "jsr",
            "rts", "lds", "sts.l", "shll2", "and", "or", "xor", "tst", "nop", "bra", "mova",
            "extu.b", "dt", "trapa",
        ];
        const REGS: [&str; 15] = [
            "r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r12", "r14", "r15", "pr", "gbr",
            "mach",
        ];
        const SYMS: [&str; 15] = [
            "kq_vect", "dmactl", "sync_tab", "rdbuf", "irq_mask", "kst_hdr", "lp_cnt", "vbr_base",
            "frm_ofs", "kio_req", "sem_wait", "blk_tbl", "trc_ptr", "cfg_word", "page_lo",
        ];
        const COMMENTS: [&str; 5] = ["chk", "save", "init", "wait", "flush"];
        struct Rng(u32);
        impl Rng {
            fn next(&mut self) -> f64 {
                self.0 = self.0.wrapping_add(0x6d2b79f5);
                let mut t = self.0;
                t = (t ^ (t >> 15)).wrapping_mul(t | 1);
                t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
                (t ^ (t >> 14)) as f64 / 4_294_967_296.0
            }
            fn pick<'a>(&mut self, values: &'a [&'a str]) -> &'a str {
                values[(self.next() * values.len() as f64) as usize]
            }
        }
        let mut rng = Rng(seed);
        let count = count.min(64);
        let lines: Vec<String> = (0..count + FLOW_LISTING_ROLL_LINES)
            .map(|_| {
                let r = rng.next();
                if r < 0.08 {
                    return String::new();
                }
                if r < 0.16 {
                    return format!("{}:", rng.pick(&SYMS));
                }
                if r < 0.26 {
                    let symbol = rng.pick(&SYMS);
                    return format!("  .data.l {symbol}, {:04x}", (rng.next() * 65535.0) as u32);
                }
                if r < 0.34 {
                    let symbol = rng.pick(&SYMS);
                    let comment = rng.pick(&COMMENTS);
                    return format!("  ; {symbol} {comment} {}", (rng.next() * 99.0) as u32);
                }
                let op = rng.pick(&OPS);
                let a = if rng.next() < 0.3 {
                    format!("#{}", (rng.next() * 64.0) as u32)
                } else if rng.next() < 0.5 {
                    let offset = (rng.next() * 32.0) as u32 * 4;
                    format!("@({offset},{})", rng.pick(&REGS))
                } else {
                    rng.pick(&REGS).to_owned()
                };
                let b = if rng.next() < 0.15 {
                    rng.pick(&SYMS)
                } else {
                    rng.pick(&REGS)
                };
                let tail = if rng.next() < 0.22 {
                    format!("   {}", rng.pick(&SYMS))
                } else {
                    String::new()
                };
                format!("  {op:<7}{a},{b}{tail}")
            })
            .collect();
        let mut listing = Self::new(id, title, position, lines[..count].to_vec());
        listing.roll_lines = lines[count..].to_vec();
        listing
    }
    pub fn with_roll_lines(mut self, lines: impl IntoIterator<Item = String>) -> Self {
        self.roll_lines = lines.into_iter().take(FLOW_LISTING_ROLL_LINES).collect();
        self
    }
    /// Pure source sample: 10 ms per visible line, a 12-step roll, and a
    /// linear scan. Hosts publish elapsed time only while the listing moves.
    pub fn motion_sample(&self, elapsed_ms: u32, reduced_motion: bool) -> FlowListingMotionSample {
        let duration = self.scan_duration_ms();
        if reduced_motion || duration == 0 {
            return FlowListingMotionSample {
                scroll_rows: 0,
                fallen_rows: self.lines.len(),
                scan_y: None,
            };
        }
        let elapsed = elapsed_ms.min(duration);
        let scroll_steps = self.roll_lines.len().min(FLOW_LISTING_ROLL_LINES);
        let scroll_rows = ((elapsed as u64 * FLOW_LISTING_ROLL_LINES as u64) / duration as u64)
            .min(scroll_steps as u64) as usize;
        FlowListingMotionSample {
            scroll_rows,
            fallen_rows: if elapsed == duration {
                self.lines.len() + self.roll_lines.len()
            } else {
                (elapsed / FLOW_LISTING_SCAN_MS_PER_LINE) as usize
            },
            scan_y: (elapsed < duration).then_some(elapsed as f32),
        }
    }
    pub fn scan_duration_ms(&self) -> u32 {
        (self.lines.len() as u32).saturating_mul(FLOW_LISTING_SCAN_MS_PER_LINE)
    }
    pub fn body_y(&self) -> f32 {
        if self.title.is_empty() { 0.0 } else { 32.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowListingMotionSample {
    pub scroll_rows: usize,
    pub fallen_rows: usize,
    pub scan_y: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FlowNode {
    Stack(FlowStack),
    Listing(FlowListing),
}
impl FlowNode {
    pub fn id(&self) -> &str {
        match self {
            Self::Stack(node) => &node.id,
            Self::Listing(node) => &node.id,
        }
    }
    pub fn position(&self) -> [f32; 2] {
        match self {
            Self::Stack(node) => node.position,
            Self::Listing(node) => node.position,
        }
    }
    pub fn len(&self) -> usize {
        match self {
            Self::Stack(node) => node.cells.len(),
            Self::Listing(node) => node.lines.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn element_id(&self, index: usize) -> Option<&str> {
        match self {
            Self::Stack(node) => node.cells.get(index).map(|cell| cell.id.as_str()),
            Self::Listing(node) => node
                .ports
                .iter()
                .find(|port| port.at == index)
                .map(|port| port.id.as_str()),
        }
    }
    pub fn size(&self) -> [f32; 2] {
        match self {
            Self::Stack(node) => {
                let name_height = if node.name.is_empty() { 0.0 } else { 32.0 };
                let banner_height = node.banner.as_ref().map_or(0.0, |banner| {
                    16.0 + banner.text.chars().count() as f32 * 74.0
                        + if banner.sub.is_empty() {
                            0.0
                        } else {
                            10.0 + banner.sub.len() as f32 * 15.0
                        }
                });
                [
                    node.gutter() + node.cell_width() + 60.0,
                    node.body_height() + name_height + banner_height,
                ]
            }
            Self::Listing(node) => [
                node.side_width + node.width,
                node.body_y() + node.lines.len() as f32 * FLOW_LISTING_LINE + 14.0,
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowEndpoint {
    pub node: String,
    pub cell: String,
}
impl FlowEndpoint {
    pub fn new(node: impl Into<String>, cell: impl Into<String>) -> Self {
        Self {
            node: node.into(),
            cell: cell.into(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowLink {
    pub id: String,
    pub from: FlowEndpoint,
    pub to: FlowEndpoint,
    pub from_left: bool,
    pub to_right: bool,
    pub double: bool,
    pub weight: u8,
}
impl FlowLink {
    pub fn new(id: impl Into<String>, from: FlowEndpoint, to: FlowEndpoint) -> Self {
        Self {
            id: id.into(),
            from,
            to,
            from_left: false,
            to_right: false,
            double: false,
            weight: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlowGraph {
    nodes: Vec<FlowNode>,
    links: Vec<FlowLink>,
    node_index: HashMap<String, usize>,
    element_index: HashMap<String, (usize, usize)>,
    link_index: HashMap<String, usize>,
}
impl FlowGraph {
    pub fn new(nodes: Vec<FlowNode>, links: Vec<FlowLink>) -> Result<Self, FlowError> {
        if nodes.len() > FLOW_MAX_NODES {
            return Err(FlowError::TooManyNodes);
        }
        if links.len() > FLOW_MAX_LINKS {
            return Err(FlowError::TooManyLinks);
        }
        let mut node_index = HashMap::with_capacity(nodes.len());
        let mut element_index = HashMap::new();
        let mut elements = 0;
        for (node_at, node) in nodes.iter().enumerate() {
            if !node.position().into_iter().all(f32::is_finite)
                || node.size().into_iter().any(|n| !n.is_finite() || n <= 0.0)
            {
                return Err(FlowError::InvalidGeometry);
            }
            if node_index.insert(node.id().to_owned(), node_at).is_some() {
                return Err(FlowError::DuplicateNode);
            }
            if let FlowNode::Listing(listing) = node {
                if listing.roll_lines.len() > FLOW_LISTING_ROLL_LINES
                    || listing.width < 120.0
                    || listing.side_width < 0.0
                    || listing.width > 1000.0
                    || listing.side_width > 500.0
                {
                    return Err(FlowError::InvalidGeometry);
                }
                if listing
                    .ports
                    .iter()
                    .any(|port| port.at >= listing.lines.len())
                    || listing.sections.iter().any(|section| {
                        section.at >= listing.lines.len()
                            || section
                                .at
                                .checked_add(section.rows.len())
                                .is_none_or(|end| end > listing.lines.len())
                    })
                {
                    return Err(FlowError::MissingCell);
                }
            }
            if let FlowNode::Stack(stack) = node
                && (stack.tags.iter().any(|tag| tag.at >= stack.cells.len())
                    || stack.gutter_width.is_some_and(|width| {
                        !width.is_finite() || !(16.0..=128.0).contains(&width)
                    })
                    || stack.cell_width.is_some_and(|width| {
                        !width.is_finite() || !(24.0..=256.0).contains(&width)
                    }))
            {
                return Err(FlowError::InvalidGeometry);
            }
            for row in 0..node.len() {
                if let Some(id) = node.element_id(row) {
                    if element_index
                        .insert(id.to_owned(), (node_at, row))
                        .is_some()
                    {
                        return Err(FlowError::DuplicateCell);
                    }
                    elements += 1;
                }
            }
        }
        if elements > FLOW_MAX_CELLS {
            return Err(FlowError::TooManyCells);
        }
        let mut link_index = HashMap::with_capacity(links.len());
        for (index, link) in links.iter().enumerate() {
            if link_index.insert(link.id.clone(), index).is_some() {
                return Err(FlowError::DuplicateLink);
            }
            if !(1..=3).contains(&link.weight) {
                return Err(FlowError::InvalidGeometry);
            }
            for endpoint in [&link.from, &link.to] {
                let Some(&node_at) = node_index.get(&endpoint.node) else {
                    return Err(FlowError::MissingNode);
                };
                if element_index
                    .get(&endpoint.cell)
                    .is_none_or(|(owner, _)| *owner != node_at)
                {
                    return Err(FlowError::MissingCell);
                }
            }
        }
        Ok(Self {
            nodes,
            links,
            node_index,
            element_index,
            link_index,
        })
    }
    pub fn nodes(&self) -> &[FlowNode] {
        &self.nodes
    }
    pub fn links(&self) -> &[FlowLink] {
        &self.links
    }
    pub fn link(&self, id: &str) -> Option<&FlowLink> {
        self.link_index.get(id).and_then(|&at| self.links.get(at))
    }
    pub fn node(&self, id: &str) -> Option<&FlowNode> {
        self.node_index.get(id).and_then(|&at| self.nodes.get(at))
    }
    pub fn element(&self, id: &str) -> Option<(usize, usize)> {
        self.element_index.get(id).copied()
    }
    pub fn contains_element(&self, id: &str) -> bool {
        self.element_index.contains_key(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowEdgeBreach {
    Both,
    Either,
    Source,
}
impl FlowEdgeBreach {
    pub fn active(self, from: bool, to: bool) -> bool {
        match self {
            Self::Both => from && to,
            Self::Either => from || to,
            Self::Source => from,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlowIntrusionOptions {
    pub origin: String,
    pub seed: u32,
    pub protect: BTreeSet<String>,
    pub interval_ms: u32,
    pub extent: f32,
}
impl FlowIntrusionOptions {
    pub fn new(origin: impl Into<String>, seed: u32) -> Self {
        Self {
            origin: origin.into(),
            seed,
            protect: BTreeSet::new(),
            interval_ms: 66,
            extent: 0.9,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct FlowIntrusion {
    hits: Vec<(u32, String)>,
    total_ms: u32,
}
impl FlowIntrusion {
    pub fn new(graph: &FlowGraph, options: &FlowIntrusionOptions) -> Result<Self, FlowError> {
        let Some(&origin) = graph.node_index.get(&options.origin) else {
            return Err(FlowError::MissingNode);
        };
        if options.interval_ms == 0
            || !options.extent.is_finite()
            || !(0.0..=1.0).contains(&options.extent)
        {
            return Err(FlowError::InvalidTimeline);
        }
        let mut arrivals = vec![u32::MAX; graph.nodes.len()];
        arrivals[origin] = 0;
        for _ in 0..graph.nodes.len() {
            let mut changed = false;
            for link in &graph.links {
                let from = graph.node_index[&link.from.node];
                let to = graph.node_index[&link.to.node];
                if arrivals[from] == u32::MAX {
                    continue;
                }
                let row = graph.element_index[&link.from.cell].1 as u32;
                let delay = 150
                    + ((options.seed ^ (row.wrapping_mul(31)) ^ (to as u32).wrapping_mul(97))
                        % 101);
                let arrival = arrivals[from]
                    .saturating_add(row.saturating_mul(options.interval_ms))
                    .saturating_add(delay);
                if arrival < arrivals[to] {
                    arrivals[to] = arrival;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let mut hits = Vec::new();
        for (node_at, node) in graph.nodes.iter().enumerate() {
            if arrivals[node_at] == u32::MAX {
                continue;
            }
            for row in 0..node.len() {
                let Some(id) = node.element_id(row) else {
                    continue;
                };
                if options.protect.contains(id) {
                    continue;
                }
                let jitter = (options.seed
                    ^ (row as u32).wrapping_mul(13)
                    ^ (node_at as u32).wrapping_mul(7))
                    % options.interval_ms.min(16);
                hits.push((
                    arrivals[node_at]
                        .saturating_add(row as u32 * options.interval_ms)
                        .saturating_add(jitter),
                    id.to_owned(),
                ));
            }
        }
        hits.sort_by_key(|(ms, _)| *ms);
        hits.truncate(((hits.len() as f32 * options.extent).ceil() as usize).min(hits.len()));
        let total_ms = hits
            .last()
            .map_or(0, |(ms, _)| ms.saturating_add(options.interval_ms));
        Ok(Self { hits, total_ms })
    }
    pub fn total_ms(&self) -> u32 {
        self.total_ms
    }
    pub fn step(&self, elapsed_ms: u32) -> usize {
        self.hits.partition_point(|(at, _)| *at <= elapsed_ms)
    }
    pub fn total(&self) -> usize {
        self.hits.len()
    }
    pub fn done(&self, elapsed_ms: u32) -> bool {
        elapsed_ms >= self.total_ms
    }
    pub fn breached_at(&self, elapsed_ms: u32) -> BTreeSet<String> {
        self.hits[..self.step(elapsed_ms)]
            .iter()
            .map(|(_, id)| id.clone())
            .collect()
    }
    pub fn complete(&self) -> BTreeSet<String> {
        self.hits.iter().map(|(_, id)| id.clone()).collect()
    }
    pub fn first_hit_ms(&self, id: &str) -> Option<u32> {
        self.hits
            .iter()
            .find(|(_, hit)| hit == id)
            .map(|(at, _)| *at)
    }
    pub fn recent_hits(&self, elapsed_ms: u32, window_ms: u32) -> &[(u32, String)] {
        let end = self.hits.partition_point(|(at, _)| *at <= elapsed_ms);
        let start =
            self.hits[..end].partition_point(|(at, _)| elapsed_ms.saturating_sub(*at) >= window_ms);
        &self.hits[start..end]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowColors {
    pub background: Rgba,
    pub grid: Rgba,
    pub cell: Rgba,
    pub breached: Rgba,
    pub cell_gradient: Option<[Rgba; 2]>,
    pub breached_gradient: Option<[Rgba; 2]>,
    pub text: Rgba,
    pub muted: Rgba,
    pub link: Rgba,
    pub link_gradient: Option<[Rgba; 2]>,
    pub breached_link_gradient: Option<[Rgba; 2]>,
    pub border: Rgba,
}
impl FlowColors {
    pub fn from_theme(theme: &EvaTheme) -> Self {
        let p = theme.palette;
        if theme.preset == EvaPreset::Original && theme.kind == bbui_style::ThemeKind::Dark {
            // Logic Flow has its own phosphor palette in the published CSS.
            // Preserve each source role until its corresponding semantic
            // palette field changes; overriding one field must not reset all
            // the other roles to the general Eva palette.
            let preset = crate::EvaPalette::preset(theme.preset, theme.kind);
            let choose = |value: Rgba, original: Rgba, source: Rgba| {
                if value == original { source } else { value }
            };
            let rgb = |r: u8, g: u8, b: u8| {
                Rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
            };
            return Self {
                background: choose(p.background, preset.background, rgb(1, 3, 2)),
                grid: choose(p.border, preset.border, rgb(25, 52, 35)),
                cell: choose(p.live, preset.live, rgb(147, 238, 177)),
                breached: choose(p.danger, preset.danger, rgb(226, 58, 43)),
                cell_gradient: None,
                breached_gradient: None,
                text: choose(p.text, preset.text, rgb(142, 234, 176)),
                muted: choose(p.muted, preset.muted, rgb(96, 158, 117)),
                link: choose(p.live, preset.live, rgb(134, 227, 168)),
                link_gradient: None,
                breached_link_gradient: None,
                border: choose(p.border, preset.border, rgb(134, 227, 168)),
            };
        }
        Self {
            background: p.background,
            grid: p.border,
            cell: p.live,
            breached: p.danger,
            cell_gradient: None,
            breached_gradient: None,
            text: p.text,
            muted: p.muted,
            link: p.border,
            link_gradient: None,
            breached_link_gradient: None,
            border: p.live,
        }
    }
    fn valid(self) -> bool {
        [
            self.background,
            self.grid,
            self.cell,
            self.breached,
            self.text,
            self.muted,
            self.link,
            self.border,
        ]
        .into_iter()
        .all(Rgba::is_finite)
            && self
                .cell_gradient
                .is_none_or(|colors| colors.into_iter().all(Rgba::is_finite))
            && self
                .breached_gradient
                .is_none_or(|colors| colors.into_iter().all(Rgba::is_finite))
            && self
                .link_gradient
                .is_none_or(|colors| colors.into_iter().all(Rgba::is_finite))
            && self
                .breached_link_gradient
                .is_none_or(|colors| colors.into_iter().all(Rgba::is_finite))
    }
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvaLogicFlow {
    pub(crate) theme: EvaTheme,
    pub graph: Arc<FlowGraph>,
    pub breached: BTreeSet<String>,
    pub edge_breach: FlowEdgeBreach,
    pub colors: FlowColors,
    pub style: FlowStyle,
    pub pan: [f32; 2],
    pub zoom: f32,
    pub positions: HashMap<String, [f32; 2]>,
    pub pulses: HashMap<String, f32>,
    /// Active cell strikes; hosts remove each ID after 100 ms.
    pub strike_motion_ms: HashMap<String, u32>,
    /// Host-clocked source scan/roll progress, keyed by listing node ID.
    pub listing_motion_ms: HashMap<String, u32>,
    pub selected: Option<String>,
    pub interactive: bool,
    pub controls: bool,
    pub fit_view: bool,
    pub phone_fit: bool,
    pub accessible_name: String,
}

/// Retained graph artwork. Packet positions are excluded so their animation
/// cannot invalidate node text, cells, and links on every sample.
#[derive(Component, Debug, Clone)]
#[component(summary_tick)]
pub(crate) struct FlowBasePaint(pub EvaLogicFlow);

impl FlowBasePaint {
    pub(crate) fn matches(&self, other: &EvaLogicFlow) -> bool {
        let a = &self.0;
        let b = other;
        Arc::ptr_eq(&a.graph, &b.graph)
            && a.theme == b.theme
            && a.breached == b.breached
            && a.edge_breach == b.edge_breach
            && a.colors == b.colors
            && a.style == b.style
            && a.pan == b.pan
            && a.zoom == b.zoom
            && a.positions == b.positions
            && a.strike_motion_ms == b.strike_motion_ms
            && a.listing_motion_ms == b.listing_motion_ms
            && a.selected == b.selected
            && a.interactive == b.interactive
            && a.controls == b.controls
            && a.fit_view == b.fit_view
            && a.phone_fit == b.phone_fit
    }
}

impl PartialEq for FlowBasePaint {
    fn eq(&self, other: &Self) -> bool {
        self.matches(&other.0)
    }
}

impl EvaLogicFlow {
    pub fn theme(&self) -> &EvaTheme {
        &self.theme
    }

    pub fn set_theme(&mut self, theme: EvaTheme) {
        if self.theme == theme {
            return;
        }
        self.colors = crate::rebase_theme_colors!(
            self.colors, FlowColors::from_theme(&self.theme), FlowColors::from_theme(&theme);
            background, grid, cell, breached, cell_gradient, breached_gradient, text, muted,
            link, link_gradient, breached_link_gradient, border
        );
        self.theme = theme;
    }

    pub fn new(theme: EvaTheme, graph: Arc<FlowGraph>) -> Self {
        let colors = FlowColors::from_theme(&theme);
        let mut style = FlowStyle::default();
        if theme.preset == EvaPreset::Original && theme.kind == bbui_style::ThemeKind::Dark {
            style.link_glow = 0.45;
        }
        Self {
            theme,
            graph,
            breached: BTreeSet::new(),
            edge_breach: FlowEdgeBreach::Both,
            colors,
            style,
            pan: [0.0, 0.0],
            zoom: 1.0,
            positions: HashMap::new(),
            pulses: HashMap::new(),
            strike_motion_ms: HashMap::new(),
            listing_motion_ms: HashMap::new(),
            selected: None,
            interactive: true,
            controls: true,
            fit_view: true,
            phone_fit: true,
            accessible_name: "Logic flow".into(),
        }
    }
    pub fn set_graph(&mut self, graph: Arc<FlowGraph>) {
        self.graph = graph;
        self.positions.clear();
        self.selected = None;
        self.breached.retain(|id| self.graph.contains_element(id));
        self.pulses.retain(|id, _| self.graph.link(id).is_some());
        self.strike_motion_ms
            .retain(|id, _| self.graph.contains_element(id));
        self.listing_motion_ms.retain(|id, _| {
            self.graph
                .node(id)
                .is_some_and(|node| matches!(node, FlowNode::Listing(_)))
        });
    }
    pub fn is_breached(&self, id: &str) -> bool {
        if self.breached.contains(id) {
            return true;
        }
        let Some((node_at, row)) = self.graph.element(id) else {
            return false;
        };
        match &self.graph.nodes()[node_at] {
            FlowNode::Stack(stack) => stack.cells.get(row).is_some_and(|cell| cell.fixed_breach),
            FlowNode::Listing(listing) => listing.fixed_breach,
        }
    }
    pub fn validate(&self) -> Result<(), FlowError> {
        if !self.colors.valid() {
            return Err(FlowError::InvalidColors);
        }
        if !self.style.valid() {
            return Err(FlowError::InvalidStyle);
        }
        if !self.pan.into_iter().all(f32::is_finite)
            || !self.zoom.is_finite()
            || !(0.25..=4.0).contains(&self.zoom)
            || self.positions.iter().any(|(id, pos)| {
                self.graph.node(id).is_none() || !pos.iter().all(|value| value.is_finite())
            })
        {
            return Err(FlowError::InvalidGeometry);
        }
        if self
            .breached
            .iter()
            .any(|id| !self.graph.contains_element(id))
            || self
                .strike_motion_ms
                .keys()
                .any(|id| !self.graph.contains_element(id))
        {
            return Err(FlowError::MissingCell);
        }
        if self.listing_motion_ms.keys().any(|id| {
            !self
                .graph
                .node(id)
                .is_some_and(|node| matches!(node, FlowNode::Listing(_)))
        }) {
            return Err(FlowError::MissingNode);
        }
        Ok(())
    }
    pub fn view(self) -> WidgetNode {
        let name = self.accessible_name.clone();
        WidgetNode::widget(self)
            .with_role("group")
            .with_accessible_name(name)
    }
}

impl WidgetDefinition for EvaLogicFlow {
    fn owns_paint() -> bool {
        true
    }
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(900.0), UiLength::Px(560.0))
    }
    fn validate(&self) -> Result<(), String> {
        EvaLogicFlow::validate(self).map_err(|error| format!("{error:?}"))
    }
    fn insert(&self, world: &mut World, entity: Entity) {
        world.entity_mut(entity).insert(self.clone());
        if self.interactive {
            world
                .entity_mut(entity)
                .insert((UiFocusable, UiTabIndex(0)));
        } else {
            world
                .entity_mut(entity)
                .remove::<(UiFocusable, UiTabIndex)>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EvaPreset;
    use bbui_style::ThemeKind;

    #[test]
    fn link_gradient_and_style_inputs_are_bounded() {
        let mut flow = EvaLogicFlow::new(
            EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark),
            Arc::new(sample()),
        );
        flow.colors.link_gradient = Some([flow.theme.palette.live, flow.theme.palette.caution]);
        flow.colors.breached_link_gradient =
            Some([flow.theme.palette.danger, flow.theme.palette.caution]);
        flow.pulses.insert("a-b".into(), 0.5);
        assert_eq!(flow.validate(), Ok(()));
        // An invalid host packet is ignored by its overlay; it must not remove
        // the otherwise valid graph or its accessible cells.
        flow.pulses.insert("missing".into(), f32::NAN);
        assert_eq!(flow.validate(), Ok(()));
        flow.style.banner_scale = 0.0;
        assert_eq!(flow.validate(), Err(FlowError::InvalidStyle));
    }
    fn sample() -> FlowGraph {
        FlowGraph::new(
            vec![
                FlowNode::Stack(FlowStack::new(
                    "a",
                    "IOQsys",
                    [0.0, 0.0],
                    vec![FlowCell::new("a0", "ldwrd"), FlowCell::new("a1", "close")],
                )),
                FlowNode::Stack(FlowStack::new(
                    "b",
                    "RXsys",
                    [260.0, 40.0],
                    vec![FlowCell::new("b0", "popq")],
                )),
            ],
            vec![FlowLink::new(
                "a-b",
                FlowEndpoint::new("a", "a1"),
                FlowEndpoint::new("b", "b0"),
            )],
        )
        .unwrap_or_else(|error| panic!("sample: {error:?}"))
    }
    #[test]
    fn graph_indexes_and_cascade() {
        let graph = sample();
        assert_eq!(graph.element("a1"), Some((0, 1)));
        assert!(
            FlowGraph::new(
                graph.nodes.clone(),
                vec![FlowLink::new(
                    "bad",
                    FlowEndpoint::new("a", "missing"),
                    FlowEndpoint::new("b", "b0")
                )]
            )
            .is_err()
        );
        let flow = FlowIntrusion::new(&graph, &FlowIntrusionOptions::new("a", 4));
        assert!(flow.is_ok());
        let flow = flow.unwrap_or(FlowIntrusion {
            hits: Vec::new(),
            total_ms: 0,
        });
        assert_eq!(flow.step(0), 0);
        assert_eq!(flow.complete().len(), 3);
        assert!(flow.total_ms() > 150);
        let first = flow.first_hit_ms("a0").unwrap_or(0);
        assert!(first > 0);
        assert!(
            flow.recent_hits(first, 100)
                .iter()
                .any(|(_, id)| id == "a0")
        );
        assert!(
            flow.recent_hits(first + 100, 100)
                .iter()
                .all(|(_, id)| id != "a0")
        );
        assert!(!FlowEdgeBreach::Both.active(true, false));
        assert!(FlowEdgeBreach::Either.active(true, false));
    }

    #[test]
    fn generated_listing_matches_published_seed_and_fixed_breach() {
        let mut listing = FlowListing::generated("code", "CODE", [0.0, 0.0], 42, 12);
        assert_eq!(listing.lines[0], "  rts    r2,r4");
        assert_eq!(listing.lines[1], "  rts    #56,r4   vbr_base");
        assert_eq!(listing.lines[7], "  .data.l irq_mask, bd15");
        assert_eq!(listing.roll_lines.len(), FLOW_LISTING_ROLL_LINES);
        assert_eq!(
            listing
                .lines
                .iter()
                .chain(&listing.roll_lines)
                .cloned()
                .collect::<Vec<_>>(),
            FlowListing::generated("code", "CODE", [0.0, 0.0], 42, 24).lines
        );
        assert_eq!(
            listing.motion_sample(0, false),
            FlowListingMotionSample {
                scroll_rows: 0,
                fallen_rows: 0,
                scan_y: Some(0.0),
            }
        );
        assert_eq!(
            listing.motion_sample(60, false),
            FlowListingMotionSample {
                scroll_rows: 6,
                fallen_rows: 6,
                scan_y: Some(60.0),
            }
        );
        assert_eq!(
            listing.motion_sample(120, false),
            FlowListingMotionSample {
                scroll_rows: 12,
                fallen_rows: 24,
                scan_y: None,
            }
        );
        assert_eq!(
            listing.motion_sample(30, true),
            FlowListingMotionSample {
                scroll_rows: 0,
                fallen_rows: 12,
                scan_y: None,
            }
        );
        listing.ports.push(FlowPort {
            id: "port".into(),
            at: 1,
        });
        listing.fixed_breach = true;
        let graph = FlowGraph::new(vec![FlowNode::Listing(listing)], vec![])
            .unwrap_or_else(|error| panic!("listing: {error:?}"));
        let flow = EvaLogicFlow::new(
            EvaTheme::new(crate::EvaPreset::Original, bbui_style::ThemeKind::Dark),
            Arc::new(graph),
        );
        assert!(flow.is_breached("port"));
    }

    #[test]
    fn original_flow_uses_source_phosphor_palette_and_custom_theme() {
        use bbui_style::ThemeKind;
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let source = FlowColors::from_theme(&theme);
        assert_eq!(
            source.cell,
            Rgba(147.0 / 255.0, 238.0 / 255.0, 177.0 / 255.0, 1.0)
        );
        assert_eq!(
            source.breached,
            Rgba(226.0 / 255.0, 58.0 / 255.0, 43.0 / 255.0, 1.0)
        );
        assert_eq!(
            source.background,
            Rgba(1.0 / 255.0, 3.0 / 255.0, 2.0 / 255.0, 1.0)
        );
        let mut custom = theme.palette;
        custom.live = Rgba(0.1, 0.7, 0.8, 1.0);
        let overridden = FlowColors::from_theme(&theme.with_palette(custom));
        assert_eq!(overridden.cell, custom.live);
        assert_eq!(overridden.link, custom.live);
        assert_eq!(overridden.background, source.background);
        assert_eq!(overridden.text, source.text);
    }
}
