//! Host-owned system topology, retained layouts, and stepped failure state.
mod presets;
use super::{EvaPreset, EvaTheme};
use bbui_core::{UiFocusable, UiTabIndex};
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_style::{Rgba, ThemeKind};
use bbui_widgets::{WidgetDefinition, WidgetNode};
use bevy_ecs::prelude::{Component, Entity, Resource, World};
mod runtime;
pub use presets::*;
pub(crate) use runtime::*;
pub use runtime::{SystemMapEvent, SystemMapProxyActions, process_system_map_proxy_actions};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub const SYSTEM_MAP_STEP_MS: u32 = 70;
pub const SYSTEM_MAP_MAX_NODES: usize = 256;
pub const SYSTEM_MAP_MAX_LINKS: usize = 512;
pub const SYSTEM_MAP_MAX_GROUPS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemMapError {
    TooManyNodes,
    TooManyLinks,
    TooManyGroups,
    DuplicateNode,
    DuplicateGroup,
    MissingNode,
    InvalidWeight,
    InvalidGeometry,
    InvalidLayout,
    InvalidState,
    InvalidColors,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapStatus {
    Ok,
    Warn,
    Fail,
    Offline,
    Idle,
}

/// AccessKit representation of one painted map node. The map keeps its own
/// pointer geometry; these children only provide semantic bounds and actions.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(summary_tick)]
pub struct SystemMapNodeControl {
    pub owner: Entity,
    pub index: usize,
    pub count: usize,
    pub label: String,
    pub status: MapStatus,
    pub selected: bool,
    pub enabled: bool,
}

/// Enables semantic child nodes when the host installs an accessibility bridge.
#[derive(Resource, Default)]
pub struct SystemMapNodeAccessibility;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapVerdict {
    Approve,
    Reject,
    Pending,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapLayout {
    Auto,
    Triad,
    Clusters,
    Ring,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapAlert {
    Standby,
    Contact,
    Critical,
    Berserk,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapNode {
    pub id: String,
    pub label: String,
    pub code: Option<String>,
    pub kind: Option<String>,
    pub status: MapStatus,
    pub verdict: Option<MapVerdict>,
    pub group: Option<String>,
    pub hub: bool,
    pub value: Option<String>,
    pub meta: Vec<String>,
}
impl MapNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            code: None,
            kind: None,
            status: MapStatus::Ok,
            verdict: None,
            group: None,
            hub: false,
            value: None,
            meta: Vec::new(),
        }
    }
    pub fn display_name(&self) -> String {
        self.code.as_ref().map_or_else(
            || self.label.clone(),
            |code| format!("{}·{code}", self.label),
        )
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapLink {
    pub from: String,
    pub to: String,
    pub status: MapStatus,
    pub label: Option<String>,
    pub weight: u8,
}
impl MapLink {
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            status: MapStatus::Ok,
            label: None,
            weight: 1,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapGroup {
    pub id: String,
    pub label: String,
    pub code: Option<String>,
}
impl MapGroup {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            code: None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MapPlate {
    pub code: Option<String>,
    pub lines: Vec<String>,
    pub title: Option<String>,
    pub result: Option<(String, MapStatus)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapTopology {
    nodes: Vec<MapNode>,
    links: Vec<MapLink>,
    groups: Vec<MapGroup>,
    center: Option<usize>,
    plate: MapPlate,
    node_index: HashMap<String, usize>,
    link_endpoints: Vec<(usize, usize)>,
}
impl MapTopology {
    pub fn new(
        nodes: Vec<MapNode>,
        links: Vec<MapLink>,
        groups: Vec<MapGroup>,
        center: Option<&str>,
        plate: MapPlate,
    ) -> Result<Self, SystemMapError> {
        if nodes.len() > SYSTEM_MAP_MAX_NODES {
            return Err(SystemMapError::TooManyNodes);
        }
        if links.len() > SYSTEM_MAP_MAX_LINKS {
            return Err(SystemMapError::TooManyLinks);
        }
        if groups.len() > SYSTEM_MAP_MAX_GROUPS {
            return Err(SystemMapError::TooManyGroups);
        }
        let mut node_index = HashMap::with_capacity(nodes.len());
        for (at, node) in nodes.iter().enumerate() {
            if node_index.insert(node.id.clone(), at).is_some() {
                return Err(SystemMapError::DuplicateNode);
            }
        }
        let mut group_ids = HashSet::with_capacity(groups.len());
        for group in &groups {
            if !group_ids.insert(group.id.as_str()) {
                return Err(SystemMapError::DuplicateGroup);
            }
        }
        let center = match center {
            Some(id) => Some(*node_index.get(id).ok_or(SystemMapError::MissingNode)?),
            None => None,
        };
        let mut link_endpoints = Vec::with_capacity(links.len());
        for link in &links {
            let from = *node_index
                .get(&link.from)
                .ok_or(SystemMapError::MissingNode)?;
            let to = *node_index
                .get(&link.to)
                .ok_or(SystemMapError::MissingNode)?;
            if !(1..=3).contains(&link.weight) {
                return Err(SystemMapError::InvalidWeight);
            }
            link_endpoints.push((from, to));
        }
        Ok(Self {
            nodes,
            links,
            groups,
            center,
            plate,
            node_index,
            link_endpoints,
        })
    }
    pub fn nodes(&self) -> &[MapNode] {
        &self.nodes
    }
    pub fn links(&self) -> &[MapLink] {
        &self.links
    }
    pub fn link_endpoints(&self) -> &[(usize, usize)] {
        &self.link_endpoints
    }
    pub fn groups(&self) -> &[MapGroup] {
        &self.groups
    }
    pub fn center(&self) -> Option<usize> {
        self.center
    }
    pub fn plate(&self) -> &MapPlate {
        &self.plate
    }
    pub fn index(&self, id: &str) -> Option<usize> {
        self.node_index.get(id).copied()
    }
    pub fn resolved_layout(&self, requested: MapLayout) -> MapLayout {
        if requested != MapLayout::Auto {
            return requested;
        }
        let outer: Vec<_> = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(at, _)| Some(*at) != self.center)
            .map(|(_, node)| node)
            .collect();
        if outer.len() == 3 && outer.iter().all(|node| node.group.is_none()) {
            MapLayout::Triad
        } else if outer.iter().any(|node| node.group.is_some()) {
            MapLayout::Clusters
        } else {
            MapLayout::Ring
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapState {
    pub statuses: Vec<MapStatus>,
    pub verdicts: Vec<Option<MapVerdict>>,
    pub link_statuses: Vec<MapStatus>,
    pub selected: Option<usize>,
    pub packet_step: Option<u8>,
    pub packet_phase: Option<f32>,
    pub flicker: HashMap<usize, (MapStatus, u8)>,
    /// Partial, host-controlled intrusion inside a node without failing its
    /// entire panel. Keys are topology node indices; values are 0..=1.
    pub intrusions: HashMap<usize, f32>,
    /// Optional semantic panel fill for a node, independent of link health.
    pub node_fills: HashMap<usize, Rgba>,
}
impl MapState {
    pub fn new(topology: &MapTopology) -> Self {
        Self {
            statuses: topology.nodes.iter().map(|n| n.status).collect(),
            verdicts: topology.nodes.iter().map(|n| n.verdict).collect(),
            link_statuses: topology.links.iter().map(|l| l.status).collect(),
            selected: None,
            packet_step: None,
            packet_phase: None,
            flicker: HashMap::new(),
            intrusions: HashMap::new(),
            node_fills: HashMap::new(),
        }
    }
    pub fn validate(&self, topology: &MapTopology) -> Result<(), SystemMapError> {
        if self.statuses.len() != topology.nodes.len()
            || self.verdicts.len() != topology.nodes.len()
            || self.link_statuses.len() != topology.links.len()
            || self.selected.is_some_and(|at| at >= topology.nodes.len())
            || self.packet_step.is_some_and(|step| step >= 9)
            || self
                .packet_phase
                .is_some_and(|phase| !phase.is_finite() || !(0.0..=1.0).contains(&phase))
            || self
                .flicker
                .iter()
                .any(|(at, (_, step))| *at >= topology.nodes.len() || *step >= 6)
            || self.intrusions.iter().any(|(at, progress)| {
                *at >= topology.nodes.len()
                    || !progress.is_finite()
                    || !(0.0..=1.0).contains(progress)
            })
            || self
                .node_fills
                .iter()
                .any(|(at, fill)| *at >= topology.nodes.len() || !fill.is_finite())
        {
            Err(SystemMapError::InvalidState)
        } else {
            Ok(())
        }
    }
    pub fn set_status(&mut self, at: usize, next: MapStatus) -> bool {
        let Some(status) = self.statuses.get_mut(at) else {
            return false;
        };
        if *status == next {
            return false;
        }
        let before = *status;
        *status = next;
        self.flicker.insert(at, (before, 0));
        true
    }
    pub fn set_intrusion(
        &mut self,
        topology: &MapTopology,
        id: &str,
        progress: f32,
    ) -> Result<bool, SystemMapError> {
        let at = topology.index(id).ok_or(SystemMapError::MissingNode)?;
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(SystemMapError::InvalidState);
        }
        if self.intrusions.get(&at) == Some(&progress) {
            return Ok(false);
        }
        if progress == 0.0 {
            self.intrusions.remove(&at);
        } else {
            self.intrusions.insert(at, progress);
        }
        Ok(true)
    }
    pub fn set_node_fill(
        &mut self,
        topology: &MapTopology,
        id: &str,
        fill: Option<Rgba>,
    ) -> Result<bool, SystemMapError> {
        let at = topology.index(id).ok_or(SystemMapError::MissingNode)?;
        if fill.is_some_and(|color| !color.is_finite()) {
            return Err(SystemMapError::InvalidColors);
        }
        if self.node_fills.get(&at).copied() == fill {
            return Ok(false);
        }
        if let Some(fill) = fill {
            self.node_fills.insert(at, fill);
        } else {
            self.node_fills.remove(&at);
        }
        Ok(true)
    }
    pub fn advance_flicker(&mut self) {
        self.flicker.retain(|_, (_, step)| {
            *step += 1;
            *step < 6
        });
    }
    pub fn select(
        &mut self,
        topology: &MapTopology,
        id: Option<&str>,
    ) -> Result<Option<String>, SystemMapError> {
        let next = match id {
            Some(id) => Some(topology.index(id).ok_or(SystemMapError::MissingNode)?),
            None => None,
        };
        self.selected = if self.selected == next { None } else { next };
        Ok(self
            .selected
            .and_then(|at| topology.nodes.get(at))
            .map(|node| node.id.clone()))
    }
    pub fn fail(&mut self, topology: &MapTopology, ids: &[&str]) -> Result<(), SystemMapError> {
        let mut failed = HashSet::with_capacity(ids.len());
        for id in ids {
            failed.insert(topology.index(id).ok_or(SystemMapError::MissingNode)?);
        }
        let mut dark_groups = HashSet::new();
        for &at in &failed {
            let node = &topology.nodes[at];
            if let Some(group) = &node.group {
                let hub = topology
                    .nodes
                    .iter()
                    .enumerate()
                    .find(|(_, member)| {
                        member.group.as_deref() == Some(group.as_str()) && member.hub
                    })
                    .or_else(|| {
                        topology
                            .nodes
                            .iter()
                            .enumerate()
                            .find(|(_, member)| member.group.as_deref() == Some(group.as_str()))
                    })
                    .map(|(index, _)| index);
                if hub == Some(at) {
                    dark_groups.insert(group.as_str());
                }
            }
        }
        for (at, node) in topology.nodes.iter().enumerate() {
            if failed.contains(&at) {
                self.statuses[at] = MapStatus::Fail;
                if self.verdicts[at].is_some() {
                    self.verdicts[at] = Some(MapVerdict::Reject);
                }
            } else if node
                .group
                .as_deref()
                .is_some_and(|group| dark_groups.contains(group))
            {
                self.statuses[at] = MapStatus::Offline;
            }
        }
        Ok(())
    }
    pub fn link_status(&self, topology: &MapTopology, at: usize) -> MapStatus {
        let Some(&(from, to)) = topology.link_endpoints.get(at) else {
            return MapStatus::Offline;
        };
        let a = self.statuses[from];
        let b = self.statuses[to];
        let own = self.link_statuses[at];
        if own == MapStatus::Fail || a == MapStatus::Fail || b == MapStatus::Fail {
            MapStatus::Fail
        } else if own == MapStatus::Offline || a == MapStatus::Offline || b == MapStatus::Offline {
            MapStatus::Offline
        } else if own == MapStatus::Warn || a == MapStatus::Warn || b == MapStatus::Warn {
            MapStatus::Warn
        } else if own == MapStatus::Idle || a == MapStatus::Idle || b == MapStatus::Idle {
            MapStatus::Idle
        } else {
            MapStatus::Ok
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapCascade {
    arrivals: Vec<Option<u32>>,
    duration_ms: u32,
    stage_ms: u32,
}
impl MapCascade {
    pub fn new(
        topology: &MapTopology,
        origin: Option<&str>,
        duration_ms: u32,
        stage_ms: u32,
    ) -> Result<Self, SystemMapError> {
        let start = match origin {
            Some(id) => topology.index(id).ok_or(SystemMapError::MissingNode)?,
            None => topology
                .nodes
                .iter()
                .position(|node| node.kind.as_deref() == Some("relay"))
                .or((!topology.nodes.is_empty()).then_some(0))
                .ok_or(SystemMapError::MissingNode)?,
        };
        if duration_ms == 0 || stage_ms >= duration_ms {
            return Err(SystemMapError::InvalidState);
        }
        let mut arrival = vec![f32::INFINITY; topology.nodes.len()];
        arrival[start] = 0.0;
        for _ in 0..topology.nodes.len() {
            let mut changed = false;
            for (link_at, link) in topology.links.iter().enumerate() {
                let (a, b) = topology.link_endpoints[link_at];
                let w = if link.weight >= 3 { 4.0 } else { 1.2 };
                let jitter = (link_at % 5) as f32 * 0.55;
                for (from, to) in [(a, b), (b, a)] {
                    let next = arrival[from] + w + jitter;
                    if next < arrival[to] {
                        arrival[to] = next;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let last = arrival
            .iter()
            .copied()
            .filter(|n| n.is_finite())
            .fold(1.0_f32, f32::max);
        let scale = (duration_ms - stage_ms) as f32 / last;
        Ok(Self {
            arrivals: arrival
                .into_iter()
                .map(|at| at.is_finite().then_some((at * scale) as u32))
                .collect(),
            duration_ms,
            stage_ms,
        })
    }
    pub fn duration_ms(&self) -> u32 {
        self.duration_ms
    }
    pub fn snapshot(&self, topology: &MapTopology, elapsed_ms: u32) -> MapState {
        let mut state = MapState::new(topology);
        let elapsed_ms = if elapsed_ms >= self.duration_ms {
            self.duration_ms
        } else {
            elapsed_ms / SYSTEM_MAP_STEP_MS * SYSTEM_MAP_STEP_MS
        };
        for (at, arrival) in self.arrivals.iter().enumerate() {
            let Some(arrival) = arrival else {
                continue;
            };
            if elapsed_ms >= arrival.saturating_add(self.stage_ms) {
                state.statuses[at] = MapStatus::Fail;
                if state.verdicts[at].is_some() {
                    state.verdicts[at] = Some(MapVerdict::Reject);
                }
            } else if elapsed_ms >= *arrival {
                state.statuses[at] = MapStatus::Warn;
            }
        }
        state
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapPlaced {
    pub node: usize,
    pub center: [f32; 2],
    pub size: [f32; 2],
    pub core: bool,
    pub verdict_side: i8,
    /// Top-left, top-right, bottom-right, bottom-left corner mask.
    pub cuts: u8,
}
#[derive(Debug, Clone, PartialEq)]
pub struct MapGroupFrame {
    pub id: String,
    pub label: String,
    pub bounds: [f32; 4],
}
#[derive(Debug, Clone, PartialEq)]
pub struct MapGeometry {
    pub layout: MapLayout,
    pub size: [f32; 2],
    pub placed: Vec<MapPlaced>,
    pub frames: Vec<MapGroupFrame>,
    placed_index: Vec<Option<usize>>,
}
impl MapGeometry {
    fn facing(from: [f32; 2], toward: [f32; 2]) -> u8 {
        let dx = toward[0] - from[0];
        let dy = toward[1] - from[1];
        let ax = dx.abs();
        let ay = dy.abs();
        if ax < 0.000001 && ay < 0.000001 {
            return 4;
        }
        if ay > ax * 2.2 {
            return if dy > 0.0 { 12 } else { 3 };
        }
        if ax > ay * 2.2 {
            return if dx > 0.0 { 6 } else { 9 };
        }
        if dx > 0.0 {
            if dy > 0.0 { 4 } else { 2 }
        } else if dy > 0.0 {
            8
        } else {
            1
        }
    }
    fn placement_index(placed: &[MapPlaced], nodes: usize) -> Vec<Option<usize>> {
        let mut index = vec![None; nodes];
        for (at, node) in placed.iter().enumerate() {
            index[node.node] = Some(at);
        }
        index
    }
    pub fn placed_node(&self, node: usize) -> Option<&MapPlaced> {
        self.placed_index
            .get(node)
            .and_then(|at| at.map(|at| &self.placed[at]))
    }
    pub fn build(topology: &MapTopology, requested: MapLayout, compact: bool) -> Self {
        let layout = topology.resolved_layout(requested);
        if layout == MapLayout::Triad {
            return Self::triad(topology, compact);
        }
        Self::radial(topology, layout, compact)
    }
    fn triad(topology: &MapTopology, compact: bool) -> Self {
        let h = if compact { 244.0 } else { 400.0 };
        let w = 720.0;
        let outer: Vec<_> = topology
            .nodes
            .iter()
            .enumerate()
            .filter(|(at, _)| Some(*at) != topology.center)
            .map(|(at, _)| at)
            .collect();
        let slots = [
            (
                [w * 0.795, h * if compact { 0.775 } else { 0.76 }],
                [w * 0.28, h * if compact { 0.38 } else { 0.34 }],
                1,
            ),
            (
                [w * 0.5, h * 0.245],
                [w * 0.33, h * if compact { 0.41 } else { 0.37 }],
                1,
            ),
            (
                [w * 0.205, h * if compact { 0.775 } else { 0.76 }],
                [w * 0.28, h * if compact { 0.38 } else { 0.34 }],
                -1,
            ),
        ];
        let mut placed = outer
            .into_iter()
            .take(3)
            .enumerate()
            .map(|(i, node)| MapPlaced {
                node,
                center: slots[i].0,
                size: slots[i].1,
                core: false,
                verdict_side: slots[i].2,
                cuts: [1, 12, 2][i],
            })
            .collect::<Vec<_>>();
        if let Some(node) = topology.center {
            placed.push(MapPlaced {
                node,
                center: [w * 0.5, h * if compact { 0.585 } else { 0.565 }],
                size: [w * 0.17, if compact { 30.0 } else { 38.0 }],
                core: true,
                verdict_side: 0,
                cuts: 0,
            });
        }
        Self {
            layout: MapLayout::Triad,
            size: [w, h],
            placed_index: Self::placement_index(&placed, topology.nodes.len()),
            placed,
            frames: Vec::new(),
        }
    }
    fn radial(topology: &MapTopology, layout: MapLayout, compact: bool) -> Self {
        let outer: Vec<usize> = (0..topology.nodes.len())
            .filter(|at| Some(*at) != topology.center)
            .collect();
        let size = if outer.len() <= 12 {
            [96.0, 40.0]
        } else if outer.len() <= 24 {
            [84.0, 34.0]
        } else {
            [74.0, 30.0]
        };
        let hub_size = [size[0] * 1.22, size[1] * 1.22];
        let mut placed = Vec::with_capacity(topology.nodes.len());
        let mut frames = Vec::new();
        if layout == MapLayout::Ring {
            let radius = (outer.len() as f32 * 12.0).max(160.0);
            for (i, node) in outer.iter().enumerate() {
                let angle = -std::f32::consts::FRAC_PI_2
                    + i as f32 * std::f32::consts::TAU / outer.len().max(1) as f32;
                placed.push(MapPlaced {
                    node: *node,
                    center: [angle.cos() * radius * 1.35, angle.sin() * radius * 0.78],
                    size,
                    core: false,
                    verdict_side: 0,
                    cuts: Self::facing(
                        [angle.cos() * radius * 1.35, angle.sin() * radius * 0.78],
                        [0.0, 0.0],
                    ),
                });
            }
        } else {
            let mut groups: Vec<String> = topology
                .groups
                .iter()
                .map(|group| group.id.clone())
                .collect();
            for &at in &outer {
                if let Some(group) = &topology.nodes[at].group
                    && !groups.contains(group)
                {
                    groups.push(group.clone());
                }
            }
            if outer.iter().any(|at| topology.nodes[*at].group.is_none()) {
                groups.push("\0".into());
            }
            let count = groups.len().max(1);
            let max_members = groups
                .iter()
                .map(|id| {
                    outer
                        .iter()
                        .filter(|at| {
                            topology.nodes[**at].group.as_deref() == Some(id.as_str())
                                || (id == "\0" && topology.nodes[**at].group.is_none())
                        })
                        .count()
                })
                .max()
                .unwrap_or(0);
            let radius = if topology.center.is_none() && count == 1 {
                0.0
            } else {
                200.0 + count as f32 * 8.0 + max_members as f32 * 6.0
            };
            for (gi, id) in groups.iter().enumerate() {
                let members: Vec<_> = outer
                    .iter()
                    .copied()
                    .filter(|at| {
                        topology.nodes[*at].group.as_deref() == Some(id.as_str())
                            || (id == "\0" && topology.nodes[*at].group.is_none())
                    })
                    .collect();
                if members.is_empty() {
                    continue;
                }
                let angle = -std::f32::consts::FRAC_PI_2
                    + (gi as f32 + (if count.is_multiple_of(2) { 0.5 } else { 0.0 }))
                        * std::f32::consts::TAU
                        / count as f32;
                let hub = members
                    .iter()
                    .copied()
                    .find(|at| topology.nodes[*at].hub)
                    .unwrap_or(members[0]);
                let hub_at = [angle.cos() * radius * 1.45, angle.sin() * radius];
                placed.push(MapPlaced {
                    node: hub,
                    center: hub_at,
                    size: hub_size,
                    core: false,
                    verdict_side: 0,
                    cuts: Self::facing(hub_at, [0.0, 0.0]),
                });
                let rest: Vec<_> = members.into_iter().filter(|at| *at != hub).collect();
                let spread = std::f32::consts::PI * 1.4;
                let child_radius = (70.0 + rest.len() as f32 * 8.0).max(90.0);
                for (ri, node) in rest.iter().enumerate() {
                    let a = angle - spread * 0.5
                        + spread * (ri as f32 + 0.5) / rest.len().max(1) as f32;
                    placed.push(MapPlaced {
                        node: *node,
                        center: [
                            hub_at[0] + a.cos() * child_radius * 1.25,
                            hub_at[1] + a.sin() * child_radius * 0.9,
                        ],
                        size,
                        core: false,
                        verdict_side: 0,
                        cuts: Self::facing(
                            [
                                hub_at[0] + a.cos() * child_radius * 1.25,
                                hub_at[1] + a.sin() * child_radius * 0.9,
                            ],
                            hub_at,
                        ),
                    });
                }
                if id != "\0" {
                    let mut x0 = hub_at[0] - hub_size[0] * 0.5;
                    let mut y0 = hub_at[1] - hub_size[1] * 0.5;
                    let mut x1 = hub_at[0] + hub_size[0] * 0.5;
                    let mut y1 = hub_at[1] + hub_size[1] * 0.5;
                    for p in placed.iter().filter(|p| {
                        p.node != hub
                            && topology.nodes[p.node].group.as_deref() == Some(id.as_str())
                    }) {
                        x0 = x0.min(p.center[0] - p.size[0] * 0.5);
                        y0 = y0.min(p.center[1] - p.size[1] * 0.5);
                        x1 = x1.max(p.center[0] + p.size[0] * 0.5);
                        y1 = y1.max(p.center[1] + p.size[1] * 0.5);
                    }
                    let label = topology
                        .groups
                        .iter()
                        .find(|group| group.id == *id)
                        .map_or_else(
                            || id.to_uppercase(),
                            |group| {
                                group.code.as_ref().map_or_else(
                                    || group.label.clone(),
                                    |code| format!("{} · {code}", group.label),
                                )
                            },
                        );
                    frames.push(MapGroupFrame {
                        id: id.clone(),
                        label,
                        bounds: [x0 - 16.0, y0 - 28.0, x1 - x0 + 32.0, y1 - y0 + 44.0],
                    });
                }
            }
        }
        if let Some(node) = topology.center {
            placed.push(MapPlaced {
                node,
                center: [0.0, 0.0],
                size: [
                    topology.nodes[node].label.len().max(9) as f32 * 13.0 + 40.0,
                    44.0,
                ],
                core: true,
                verdict_side: 0,
                cuts: 0,
            });
        }
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for p in &placed {
            for axis in 0..2 {
                min[axis] = min[axis].min(p.center[axis] - p.size[axis] * 0.5);
                max[axis] = max[axis].max(p.center[axis] + p.size[axis] * 0.5);
            }
        }
        for frame in &frames {
            min[0] = min[0].min(frame.bounds[0]);
            min[1] = min[1].min(frame.bounds[1]);
            max[0] = max[0].max(frame.bounds[0] + frame.bounds[2]);
            max[1] = max[1].max(frame.bounds[1] + frame.bounds[3]);
        }
        if !min[0].is_finite() {
            min = [-320.0, -180.0];
            max = [320.0, 180.0];
        }
        let header = if compact { 68.0 } else { 92.0 };
        let size = [
            (max[0] - min[0] + 40.0).max(640.0),
            max[1] - min[1] + header + 40.0,
        ];
        let origin = [
            -min[0] + (size[0] - (max[0] - min[0] + 40.0)) * 0.5 + 20.0,
            -min[1] + header + 20.0,
        ];
        for p in &mut placed {
            p.center[0] += origin[0];
            p.center[1] += origin[1];
        }
        for frame in &mut frames {
            frame.bounds[0] += origin[0];
            frame.bounds[1] += origin[1];
        }
        Self {
            layout,
            size,
            placed_index: Self::placement_index(&placed, topology.nodes.len()),
            placed,
            frames,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapColors {
    pub background: Rgba,
    /// Node and link status surface, separate from approval text.
    pub ok: Rgba,
    pub route_ok: Rgba,
    pub packet: Rgba,
    pub approval: Rgba,
    pub warn: Rgba,
    pub fail: Rgba,
    pub offline: Rgba,
    pub idle: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub frame: Rgba,
    pub selected: Rgba,
    pub ok_gradient: Option<[Rgba; 2]>,
    pub fail_gradient: Option<[Rgba; 2]>,
}
impl MapColors {
    pub fn from_theme(theme: &EvaTheme) -> Self {
        let p = theme.palette;
        Self {
            background: p.background,
            ok: if theme.kind == ThemeKind::Dark {
                match theme.preset {
                    EvaPreset::Original => p.nominal,
                    EvaPreset::Modern | EvaPreset::Mono => p.grid,
                }
            } else {
                p.raised
            },
            route_ok: if theme.preset == EvaPreset::Original {
                p.live
            } else {
                p.muted.mix(p.grid, 0.36)
            },
            packet: if theme.preset == EvaPreset::Original {
                p.background
            } else {
                p.live
            },
            approval: if theme.preset == EvaPreset::Original {
                p.nominal
            } else {
                p.live
            },
            warn: p.caution,
            fail: p.danger,
            offline: p.muted,
            idle: p.border,
            text: p.text,
            muted: p.muted,
            frame: if theme.preset == EvaPreset::Original {
                p.live
            } else {
                p.border
            },
            selected: p.text,
            ok_gradient: None,
            fail_gradient: None,
        }
    }
    pub fn status(self, status: MapStatus) -> Rgba {
        match status {
            MapStatus::Ok => self.ok,
            MapStatus::Warn => self.warn,
            MapStatus::Fail => self.fail,
            MapStatus::Offline => self.offline,
            MapStatus::Idle => self.idle,
        }
    }
    fn valid(self) -> bool {
        [
            self.background,
            self.ok,
            self.route_ok,
            self.packet,
            self.approval,
            self.warn,
            self.fail,
            self.offline,
            self.idle,
            self.text,
            self.muted,
            self.frame,
            self.selected,
        ]
        .into_iter()
        .all(Rgba::is_finite)
            && self
                .ok_gradient
                .is_none_or(|pair| pair.into_iter().all(Rgba::is_finite))
            && self
                .fail_gradient
                .is_none_or(|pair| pair.into_iter().all(Rgba::is_finite))
    }
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvaSystemMap {
    pub(crate) theme: EvaTheme,
    pub topology: Arc<MapTopology>,
    pub state: MapState,
    pub colors: MapColors,
    pub compact: bool,
    pub min_scale: f32,
    pub interactive: bool,
    pub accessible_name: String,
    geometry: Arc<MapGeometry>,
    layout: MapLayout,
}

/// Retained map artwork. Moving packets are painted by the owner fragment.
#[derive(Component, Debug, Clone)]
#[component(summary_tick)]
pub(crate) struct MapBasePaint(pub EvaSystemMap);

impl MapBasePaint {
    pub(crate) fn matches(&self, other: &EvaSystemMap) -> bool {
        let a = &self.0;
        Arc::ptr_eq(&a.topology, &other.topology)
            && Arc::ptr_eq(&a.geometry, &other.geometry)
            && a.theme == other.theme
            && a.colors == other.colors
            && a.compact == other.compact
            && a.min_scale == other.min_scale
            && a.layout == other.layout
            && a.state.statuses == other.state.statuses
            && a.state.verdicts == other.state.verdicts
            && a.state.link_statuses == other.state.link_statuses
            && a.state.selected == other.state.selected
            && a.state.flicker == other.state.flicker
            && a.state.intrusions == other.state.intrusions
            && a.state.node_fills == other.state.node_fills
    }
}

impl PartialEq for MapBasePaint {
    fn eq(&self, other: &Self) -> bool {
        self.matches(&other.0)
    }
}
impl EvaSystemMap {
    pub fn theme(&self) -> &EvaTheme {
        &self.theme
    }

    pub fn set_theme(&mut self, theme: EvaTheme) {
        if self.theme == theme {
            return;
        }
        self.colors = crate::rebase_theme_colors!(
            self.colors, MapColors::from_theme(&self.theme), MapColors::from_theme(&theme);
            background, ok, route_ok, packet, approval, warn, fail, offline, idle, text, muted,
            frame, selected,
            ok_gradient, fail_gradient
        );
        self.theme = theme;
    }

    pub fn new(
        theme: EvaTheme,
        topology: Arc<MapTopology>,
        layout: MapLayout,
        compact: bool,
    ) -> Self {
        let state = MapState::new(&topology);
        let geometry = Arc::new(MapGeometry::build(&topology, layout, compact));
        let colors = MapColors::from_theme(&theme);
        Self {
            theme,
            topology,
            state,
            colors,
            compact,
            min_scale: 0.62,
            interactive: true,
            accessible_name: "System map".into(),
            geometry,
            layout,
        }
    }
    pub fn geometry(&self) -> &MapGeometry {
        &self.geometry
    }
    pub fn layout(&self) -> MapLayout {
        self.layout
    }
    pub fn set_layout(&mut self, layout: MapLayout, compact: bool) {
        if self.layout != layout || self.compact != compact {
            self.layout = layout;
            self.compact = compact;
            self.geometry = Arc::new(MapGeometry::build(&self.topology, layout, compact));
        }
    }
    pub fn set_topology(&mut self, topology: Arc<MapTopology>) {
        self.topology = topology;
        self.state = MapState::new(&self.topology);
        self.geometry = Arc::new(MapGeometry::build(
            &self.topology,
            self.layout,
            self.compact,
        ));
    }
    pub fn preferred_width(&self) -> f32 {
        self.geometry.size[0] * self.min_scale
    }
    pub fn validate(&self) -> Result<(), SystemMapError> {
        if self.layout == MapLayout::Triad
            && self
                .topology
                .nodes
                .len()
                .saturating_sub(usize::from(self.topology.center.is_some()))
                != 3
        {
            return Err(SystemMapError::InvalidLayout);
        }
        if !self.min_scale.is_finite() || !(0.2..=2.0).contains(&self.min_scale) {
            return Err(SystemMapError::InvalidGeometry);
        }
        if !self.colors.valid() {
            return Err(SystemMapError::InvalidColors);
        }
        self.state.validate(&self.topology)
    }
    pub fn scroll_view(self) -> WidgetNode {
        let width = self.preferred_width();
        WidgetNode::scroll([self.view().with_width(bbui_layout::UiLength::Px(width))])
    }
    pub fn view(self) -> WidgetNode {
        let name = self.accessible_name.clone();
        WidgetNode::widget(self)
            .with_role("group")
            .with_accessible_name(name)
    }
}

impl WidgetDefinition for EvaSystemMap {
    fn owns_paint() -> bool {
        true
    }
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(900.0), UiLength::Px(560.0))
    }
    fn validate(&self) -> Result<(), String> {
        EvaSystemMap::validate(self).map_err(|error| format!("{error:?}"))
    }
    fn insert(&self, world: &mut World, entity: Entity) {
        for face in [
            &self.theme.typography.action,
            &self.theme.typography.mincho,
            &self.theme.typography.mono,
            &self.theme.typography.serif,
        ] {
            bbui_text::register_ui_font_face_if_used(world, face);
        }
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
    use bevy_text::FontCx;

    #[test]
    fn magi_intrusion_is_bounded_and_independent_of_panel_status() {
        let (topology, mut state) = system_map_magi().expect("valid MAGI fixture");
        let balthasar = topology.index("balthasar").expect("Balthasar node");
        let status = state.statuses[balthasar];
        assert!(state.set_intrusion(&topology, "balthasar", 0.5).unwrap());
        assert!(!state.set_intrusion(&topology, "balthasar", 0.5).unwrap());
        assert_eq!(state.statuses[balthasar], status);
        assert_eq!(
            state.set_intrusion(&topology, "balthasar", f32::NAN),
            Err(SystemMapError::InvalidState)
        );
        assert_eq!(
            state.set_intrusion(&topology, "missing", 0.5),
            Err(SystemMapError::MissingNode)
        );
        state.validate(&topology).expect("valid partial intrusion");
        assert!(state.set_intrusion(&topology, "balthasar", 0.0).unwrap());
        assert!(!state.intrusions.contains_key(&balthasar));
    }

    #[test]
    fn paint_only_map_registers_source_faces() {
        let mut world = World::new();
        crate::theme::install_fonts(&mut world);
        let (topology, _) = system_map_triad(MapAlert::Contact, &[]).unwrap();
        let map = EvaSystemMap::new(
            EvaTheme::new(EvaPreset::Original, bbui_style::ThemeKind::Dark),
            topology,
            MapLayout::Triad,
            false,
        );
        let entity = world.spawn_empty().id();
        <EvaSystemMap as WidgetDefinition>::insert(&map, &mut world, entity);
        let mut fonts = world.resource_mut::<FontCx>();
        let fonts = &mut fonts.collection;
        for family in [
            map.theme.typography.action.family.as_str(),
            map.theme.typography.mincho.family.as_str(),
            map.theme.typography.mono.family.as_str(),
        ] {
            assert!(fonts.family_id(family).is_some(), "missing {family}");
        }
    }

    #[test]
    fn triad_verdict_and_hub_failure_are_consistent() {
        let Ok((triad, state)) = system_map_triad(MapAlert::Contact, &[]) else {
            panic!("valid triad");
        };
        assert_eq!(triad.resolved_layout(MapLayout::Auto), MapLayout::Triad);
        let geometry = MapGeometry::build(&triad, MapLayout::Auto, false);
        assert_eq!(
            geometry
                .placed
                .iter()
                .map(|node| node.cuts)
                .collect::<Vec<_>>(),
            vec![1, 12, 2, 0]
        );
        assert!(
            triad
                .plate()
                .result
                .as_ref()
                .is_some_and(|(label, status)| label == "可決 3/3" && *status == MapStatus::Ok)
        );
        assert_eq!(
            state.statuses[triad.index("medulla").unwrap_or(usize::MAX)],
            MapStatus::Ok
        );
        let Ok((berserk, state)) = system_map_triad(MapAlert::Berserk, &[]) else {
            panic!("valid berserk");
        };
        assert!(
            berserk
                .plate()
                .result
                .as_ref()
                .is_some_and(|(label, status)| label == "否決 1/3" && *status == MapStatus::Fail)
        );
        assert_eq!(
            state.statuses[berserk.index("medulla").unwrap_or(usize::MAX)],
            MapStatus::Fail
        );
        let Ok((cluster, state)) = system_map_kubernetes(&["node-c"]) else {
            panic!("valid cluster");
        };
        assert_eq!(
            cluster.resolved_layout(MapLayout::Auto),
            MapLayout::Clusters
        );
        assert_eq!(
            state.statuses[cluster.index("node-c/pg-0").unwrap_or(usize::MAX)],
            MapStatus::Offline
        );
        assert_eq!(
            state.link_status(
                &cluster,
                cluster
                    .links()
                    .iter()
                    .position(|link| link.from == "cp" && link.to == "node-c")
                    .unwrap_or(usize::MAX)
            ),
            MapStatus::Fail
        );
    }
    #[test]
    fn generated_fleet_and_cascade_are_bounded() {
        let Ok((fleet, _)) = system_map_fleet(&[], Some((8, 200))) else {
            panic!("valid generated fleet");
        };
        assert_eq!(fleet.nodes().len(), 209);
        assert_eq!(fleet.groups().len(), 8);
        assert!(matches!(
            MapCascade::new(&fleet, Some("missing-relay"), 2500, 300),
            Err(SystemMapError::MissingNode)
        ));
        let Ok(timeline) = MapCascade::new(&fleet, Some("relay-north"), 2500, 300) else {
            panic!("valid cascade");
        };
        let initial = timeline.snapshot(&fleet, 0);
        let completed = timeline.snapshot(&fleet, 2500);
        assert!(initial.statuses.contains(&MapStatus::Ok));
        assert!(
            completed
                .statuses
                .iter()
                .all(|status| *status == MapStatus::Fail)
        );
        let mut state = MapState::new(&fleet);
        assert!(state.set_status(0, MapStatus::Warn));
        for _ in 0..6 {
            state.advance_flicker();
        }
        assert!(state.flicker.is_empty());
    }
}
