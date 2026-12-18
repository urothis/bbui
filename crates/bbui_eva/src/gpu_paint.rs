//! Typed shader recipes owned by the Eva package.

use bbui_render::{ClipRect, DeferredMaterial, Primitive};
use bbui_style::Rgba;
use bevy_ecs::component::Component;

/// Marks declarative GPU recipes owned by the Eva package.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[component(storage = "SparseSet")]
pub struct EvaDirectPaint;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlarmTapeMode {
    ChevronUp,
    ChevronDown,
    Inward,
    HatchWide,
    HatchThin,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EvaGpuPaint {
    SyncFrame {
        rect: ClipRect,
        divider: Rgba,
        bottom: Rgba,
        bottom_width: f32,
    },
    ChamferedRect {
        rect: ClipRect,
        fill: Rgba,
        border: Rgba,
        border_width: f32,
        cut_x: f32,
        cut_y: f32,
        gradient: Option<[Rgba; 4]>,
        gradient_phase: f32,
    },
    CutCornerRect {
        rect: ClipRect,
        fill: Rgba,
        fill_end: Option<Rgba>,
        border: Rgba,
        border_width: f32,
        cut_ratio: f32,
        corners: u8,
    },
    HexField {
        rect: ClipRect,
        cell_radius: f32,
        line_width: f32,
        progress: f32,
        mode: f32,
        pointer: [f32; 2],
        /// Host-sampled seconds for Operation pulse, Breach sway, and Spread boil.
        animation_seconds: f32,
        grille: [f32; 2],
        background: Rgba,
        background_mid: Rgba,
        background_end: Rgba,
        grid: Rgba,
        active: Rgba,
        active_mid: Rgba,
        active_end: Rgba,
        accent: Rgba,
        horizontal_gradient: bool,
        bloom_alpha: f32,
        ripple: [f32; 3],
    },
    WaveformTube {
        rect: ClipRect,
        cycles: f32,
        scroll_cycles: f32,
        phase_radians: f32,
        amplitude: f32,
        strands: u8,
        ring_every: u8,
        colors: [Rgba; 3],
        width: f32,
    },
    SolenoidGraph {
        rect: ClipRect,
        phase: f32,
        cycles: f32,
        amplitude: f32,
        strands: u8,
        strand_span: f32,
        phase_bias: f32,
        fold_center: f32,
        fold_width: f32,
        fold_shift: f32,
        fold_scale: f32,
        rib_spacing: u8,
        rib_strength: f32,
        width: f32,
        mirrored: bool,
        vertical: bool,
        front: Rgba,
        rear: Rgba,
        accent: Rgba,
    },
    HexTile {
        rect: ClipRect,
        fill: Rgba,
        fill_gradient: Option<[Rgba; 2]>,
        gradient_phase: Option<f32>,
        outline: Rgba,
        mark_fill: Rgba,
        mark_outline: Rgba,
        strike: Rgba,
        border_width: f32,
        grain: f32,
        bloom_strength: f32,
        strike_progress: f32,
    },
    CrtOverlay {
        rect: ClipRect,
        scanline_alpha: f32,
        vignette_alpha: f32,
        inner_radius: f32,
        center: [f32; 2],
        radii: [f32; 2],
    },
    RadialOverlay {
        rect: ClipRect,
        color: Rgba,
        center: [f32; 2],
        radii: [f32; 2],
        fade_at: f32,
    },
    SevenSegmentDisplay {
        rect: ClipRect,
        masks: [u8; 5],
        on: Rgba,
        off: Rgba,
        glow_strength: f32,
    },
    AlarmTape {
        rect: ClipRect,
        mode: AlarmTapeMode,
        color: Rgba,
        field: Rgba,
        phase: f32,
    },
}

impl EvaGpuPaint {
    pub fn rect(&self) -> ClipRect {
        match self {
            Self::SyncFrame { rect, .. } => *rect,
            Self::ChamferedRect { rect, .. } => *rect,
            Self::CutCornerRect { rect, .. } => *rect,
            Self::HexField { rect, .. } => *rect,
            Self::WaveformTube { rect, .. } => *rect,
            Self::SolenoidGraph { rect, .. } => *rect,
            Self::HexTile { rect, .. } => *rect,
            Self::CrtOverlay { rect, .. } => *rect,
            Self::RadialOverlay { rect, .. } => *rect,
            Self::SevenSegmentDisplay { rect, .. } => *rect,
            Self::AlarmTape { rect, .. } => *rect,
        }
    }

    pub fn with_rect(mut self, next: ClipRect) -> Self {
        match &mut self {
            Self::SyncFrame { rect, .. } => *rect = next,
            Self::ChamferedRect { rect, .. } => *rect = next,
            Self::CutCornerRect { rect, .. } => *rect = next,
            Self::HexField { rect, .. } => *rect = next,
            Self::WaveformTube { rect, .. } => *rect = next,
            Self::SolenoidGraph { rect, .. } => *rect = next,
            Self::HexTile { rect, .. } => *rect = next,
            Self::CrtOverlay { rect, .. } => *rect = next,
            Self::RadialOverlay { rect, .. } => *rect = next,
            Self::SevenSegmentDisplay { rect, .. } => *rect = next,
            Self::AlarmTape { rect, .. } => *rect = next,
        }
        self
    }
}

pub fn primitive(paint: EvaGpuPaint) -> Primitive {
    let rect = paint.rect();
    Primitive::DeferredMaterial {
        rect,
        payload: DeferredMaterial::new(paint),
    }
}

pub fn recipe(primitive: &Primitive) -> Option<&EvaGpuPaint> {
    let Primitive::DeferredMaterial { payload, .. } = primitive else {
        return None;
    };
    payload.downcast_ref::<EvaGpuPaint>()
}

pub fn edit_recipe(primitive: &mut Primitive, edit: impl FnOnce(&mut EvaGpuPaint)) -> bool {
    let Some(mut paint) = recipe(primitive).cloned() else {
        return false;
    };
    edit(&mut paint);
    *primitive = self::primitive(paint);
    true
}
