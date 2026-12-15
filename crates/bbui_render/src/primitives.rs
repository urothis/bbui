use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlarmTapeMode {
    ChevronUp,
    ChevronDown,
    Inward,
    HatchWide,
    HatchThin,
}

/// Optional per-control text metrics. Unset font and line height inherit the active theme.
#[derive(Debug, Clone, PartialEq)]
pub struct TextRenderStyle {
    pub font: Option<TextFont>,
    pub line_height: Option<LineHeight>,
    pub letter_spacing: LetterSpacing,
    pub justify: Justify,
    pub line_break: LineBreak,
    /// Optional glyph-shaped gradient effect for display text.
    pub effect: Option<TextEffectRender>,
    /// Paint-time horizontal glyph stretch; shaping and layout retain natural width.
    pub horizontal_scale: f32,
    /// Optional explicit UI transform for rotated or translated glyphs.
    /// When present, it takes precedence over `horizontal_scale`.
    pub transform: Option<UiTransform>,
}

impl TextRenderStyle {
    /// Rotate the rendered text around its top-left corner. `width` and
    /// `height` are the text node's measured paint bounds in pixels.
    pub fn rotated_from_top_left(mut self, angle_radians: f32, width: f32, height: f32) -> Self {
        if !angle_radians.is_finite()
            || !width.is_finite()
            || !height.is_finite()
            || width <= 0.0
            || height <= 0.0
        {
            return self;
        }
        let rotation = Rot2::radians(angle_radians);
        let center = Vec2::new(width * 0.5, height * 0.5);
        let shift = rotation * center - center;
        self.transform = Some(UiTransform {
            translation: bevy::ui::Val2::new(Val::Px(shift.x), Val::Px(shift.y)),
            rotation,
            ..UiTransform::IDENTITY
        });
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextEffectRender {
    pub colors: [Rgba; 4],
    pub fill: bool,
    pub outline_width: f32,
    pub glow_radius: f32,
    pub glow_strength: f32,
    pub cycle_seconds: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// An external Bevy UI shader/material using the same ordering and clip
    /// contract as built-in paint fragments.
    CustomMaterial {
        rect: ClipRect,
        material: CustomMaterial,
    },
    RoundedRect {
        rect: ClipRect,
        radius: f32,
        color: Rgba,
    },
    /// A GPU-interpolated horizontal color strip; stop positions are in 0..=1.
    LinearGradient {
        rect: ClipRect,
        stops: Vec<(f32, Rgba)>,
    },
    /// A rounded horizontal color strip; stop positions are in 0..=1.
    RoundedLinearGradient {
        rect: ClipRect,
        radius: f32,
        stops: Vec<(f32, Rgba)>,
    },
    /// A transparent rounded outline, including curved corners.
    RoundedBorder {
        rect: ClipRect,
        radius: f32,
        width: f32,
        color: Rgba,
    },
    /// GPU-filled rectangle with the lower two corners cut diagonally.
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
    /// GPU slab with individually cut corners (top-left, top-right, bottom-right, bottom-left).
    CutCornerRect {
        rect: ClipRect,
        fill: Rgba,
        fill_end: Option<Rgba>,
        border: Rgba,
        border_width: f32,
        cut_ratio: f32,
        corners: u8,
    },
    /// A rounded border with colors distributed around its perimeter.
    GradientBorder {
        rect: ClipRect,
        radius: f32,
        width: f32,
        colors: Vec<Rgba>,
        phase: f32,
    },
    /// A GPU-rendered filled ellipse with the supplied bounds and sRGB color.
    Ellipse {
        rect: ClipRect,
        color: Rgba,
    },
    Line {
        from: [f32; 2],
        to: [f32; 2],
        width: f32,
        color: Rgba,
    },
    Text {
        origin: [f32; 2],
        text: String,
        color: Rgba,
    },
    /// Text with an explicit shaping width and wrapping rule, used by editable controls.
    TextWrapped {
        origin: [f32; 2],
        text: String,
        color: Rgba,
        max_width: f32,
        wrap: bool,
        style: Option<TextRenderStyle>,
    },
    Image {
        rect: ClipRect,
        asset_id: u64,
    },
    /// A host-owned camera displayed through Bevy's native `ViewportNode`.
    /// The camera must target a Bevy `Image`.
    Viewport {
        rect: ClipRect,
        camera: Entity,
    },
    /// A rounded fill with a native Bevy UI box shadow.
    Shadow {
        rect: ClipRect,
        radius: f32,
        color: Rgba,
        shadow: Rgba,
        offset: [f32; 2],
        blur: f32,
        spread: f32,
    },
    /// A tintable registered image for an icon or small UI symbol.
    Icon {
        rect: ClipRect,
        asset_id: u64,
        tint: Rgba,
    },
    /// A cubic Bezier path, drawn by one shader-backed Bevy UI node.
    Bezier {
        points: [[f32; 2]; 4],
        width: f32,
        color: Rgba,
    },
    /// A cubic Bezier path shaded from its first endpoint color to its last.
    BezierGradient {
        points: [[f32; 2]; 4],
        width: f32,
        start_color: Rgba,
        end_color: Rgba,
    },
    /// A sloped, square-ended bar. Its horizontal ends remain vertical as in
    /// the source connector wall's skewed rectangular slabs.
    SlantedBar {
        start: [f32; 2],
        end: [f32; 2],
        height: f32,
        start_color: Rgba,
        end_color: Rgba,
    },
    /// GPU-filled area below a cubic curve with evenly spaced x controls,
    /// clipped at `baseline_y`.
    BezierArea {
        points: [[f32; 2]; 4],
        baseline_y: f32,
        top_color: Rgba,
        bottom_color: Rgba,
    },
    /// GPU-shaded hue ring and saturation/value disk with hue and saturation selectors.
    HsvWheel {
        rect: ClipRect,
        hue_degrees: f32,
        saturation: f32,
        value: f32,
    },
    /// A single GPU-shaded hex grid. Progress and pointer positions are host-owned.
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
        grid: Rgba,
        active: Rgba,
        active_end: Rgba,
        accent: Rgba,
        ripple: [f32; 3],
    },
    /// A host-clocked multi-strand sinusoidal tube rendered by one GPU node.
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
    /// Waveform-derived strands with tangent-aligned curved cross-section marks.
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
    /// One GPU-painted flat-top emergency tile with source-proportioned triangle marks.
    /// `strike_progress` is host-clocked: 0 is the hot strike and 1 is settled.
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
    /// One GPU-shaded CRT scanline and elliptical vignette overlay.
    CrtOverlay {
        rect: ClipRect,
        scanline_alpha: f32,
        vignette_alpha: f32,
        inner_radius: f32,
        center: [f32; 2],
        radii: [f32; 2],
    },
    /// One GPU-shaded elliptical color wash, fading from its center.
    RadialOverlay {
        rect: ClipRect,
        color: Rgba,
        center: [f32; 2],
        radii: [f32; 2],
        fade_at: f32,
    },
    /// Source-proportioned Eva countdown digits painted by one GPU node.
    SevenSegmentDisplay {
        rect: ClipRect,
        masks: [u8; 5],
        on: Rgba,
        off: Rgba,
        glow_strength: f32,
    },
    /// Source-proportioned repeated alarm tape painted in one GPU node.
    AlarmTape {
        rect: ClipRect,
        mode: AlarmTapeMode,
        color: Rgba,
        field: Rgba,
        phase: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawItem {
    pub clip: ClipRect,
    pub z: i32,
    pub primitive: Primitive,
}

/// Incremental widget paint output keyed by the widget's stable ECS entity.
///
/// `order` preserves the widget painter's stable traversal rank for equal-z items. Items within
/// one fragment retain their vector order. `target_camera` selects the independent screen or
/// camera render layer.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetRenderFragment {
    pub entity: Entity,
    pub order: u64,
    pub target_camera: Option<Entity>,
    pub items: Vec<DrawItem>,
}

/// Places fragments into a bounded cross-fragment Bezier batch.
///
/// The owner identifies the logical canvas and `chunk` keeps updates local. Fragments in one
/// group must contain only compatible Bezier items and there must be at most 128 of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetFragmentBatchGroup {
    pub owner: Entity,
    pub chunk: u32,
}

/// A paint description attached to a BBUI entity. `UiLayoutResult` supplies its final position,
/// clipping region, and z order in the renderer phase.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct UiPaint(pub Primitive);

impl UiPaint {
    pub fn draw_item(&self, layout: &UiLayoutResult) -> DrawItem {
        let rect = ClipRect::from(layout.rect);
        let clip = layout
            .clip
            .and_then(|clip| clip.intersection(layout.rect))
            .map(ClipRect::from)
            .unwrap_or(rect);
        let primitive = match &self.0 {
            Primitive::CustomMaterial { material, .. } => Primitive::CustomMaterial {
                rect,
                material: material.clone(),
            },
            Primitive::RoundedRect { radius, color, .. } => Primitive::RoundedRect {
                rect,
                radius: *radius,
                color: *color,
            },
            Primitive::LinearGradient { stops, .. } => Primitive::LinearGradient {
                rect,
                stops: stops.clone(),
            },
            Primitive::RoundedLinearGradient { radius, stops, .. } => {
                Primitive::RoundedLinearGradient {
                    rect,
                    radius: *radius,
                    stops: stops.clone(),
                }
            }
            Primitive::RoundedBorder {
                radius,
                width,
                color,
                ..
            } => Primitive::RoundedBorder {
                rect,
                radius: *radius,
                width: *width,
                color: *color,
            },
            Primitive::ChamferedRect {
                fill,
                border,
                border_width,
                cut_x,
                cut_y,
                gradient,
                gradient_phase,
                ..
            } => Primitive::ChamferedRect {
                rect,
                fill: *fill,
                border: *border,
                border_width: *border_width,
                cut_x: *cut_x,
                cut_y: *cut_y,
                gradient: *gradient,
                gradient_phase: *gradient_phase,
            },
            Primitive::CutCornerRect {
                fill,
                fill_end,
                border,
                border_width,
                cut_ratio,
                corners,
                ..
            } => Primitive::CutCornerRect {
                rect,
                fill: *fill,
                fill_end: *fill_end,
                border: *border,
                border_width: *border_width,
                cut_ratio: *cut_ratio,
                corners: *corners,
            },
            Primitive::GradientBorder {
                radius,
                width,
                colors,
                phase,
                ..
            } => Primitive::GradientBorder {
                rect,
                radius: *radius,
                width: *width,
                colors: colors.clone(),
                phase: *phase,
            },
            Primitive::Ellipse { color, .. } => Primitive::Ellipse {
                rect,
                color: *color,
            },
            Primitive::Line {
                from,
                to,
                width,
                color,
            } => Primitive::Line {
                from: *from,
                to: *to,
                width: *width,
                color: *color,
            },
            Primitive::Text { text, color, .. } => Primitive::Text {
                origin: [layout.rect.x, layout.rect.y],
                text: text.clone(),
                color: *color,
            },
            Primitive::TextWrapped {
                text,
                color,
                max_width,
                wrap,
                style,
                ..
            } => Primitive::TextWrapped {
                origin: [layout.rect.x, layout.rect.y],
                text: text.clone(),
                color: *color,
                max_width: *max_width,
                wrap: *wrap,
                style: style.clone(),
            },
            Primitive::Image { asset_id, .. } => Primitive::Image {
                rect,
                asset_id: *asset_id,
            },
            Primitive::Viewport { camera, .. } => Primitive::Viewport {
                rect,
                camera: *camera,
            },
            Primitive::Shadow {
                radius,
                color,
                shadow,
                offset,
                blur,
                spread,
                ..
            } => Primitive::Shadow {
                rect,
                radius: *radius,
                color: *color,
                shadow: *shadow,
                offset: *offset,
                blur: *blur,
                spread: *spread,
            },
            Primitive::Icon { asset_id, tint, .. } => Primitive::Icon {
                rect,
                asset_id: *asset_id,
                tint: *tint,
            },
            Primitive::Bezier {
                points,
                width,
                color,
            } => Primitive::Bezier {
                points: *points,
                width: *width,
                color: *color,
            },
            Primitive::BezierGradient {
                points,
                width,
                start_color,
                end_color,
            } => Primitive::BezierGradient {
                points: *points,
                width: *width,
                start_color: *start_color,
                end_color: *end_color,
            },
            Primitive::SlantedBar {
                start,
                end,
                height,
                start_color,
                end_color,
            } => Primitive::SlantedBar {
                start: *start,
                end: *end,
                height: *height,
                start_color: *start_color,
                end_color: *end_color,
            },
            Primitive::BezierArea {
                points,
                baseline_y,
                top_color,
                bottom_color,
            } => Primitive::BezierArea {
                points: *points,
                baseline_y: *baseline_y,
                top_color: *top_color,
                bottom_color: *bottom_color,
            },
            Primitive::HsvWheel {
                hue_degrees,
                saturation,
                value,
                ..
            } => Primitive::HsvWheel {
                rect,
                hue_degrees: *hue_degrees,
                saturation: *saturation,
                value: *value,
            },
            Primitive::HexField {
                cell_radius,
                line_width,
                progress,
                mode,
                pointer,
                animation_seconds,
                grille,
                background,
                grid,
                active,
                active_end,
                accent,
                ripple,
                ..
            } => Primitive::HexField {
                rect,
                cell_radius: *cell_radius,
                line_width: *line_width,
                progress: *progress,
                mode: *mode,
                pointer: *pointer,
                animation_seconds: *animation_seconds,
                grille: *grille,
                background: *background,
                grid: *grid,
                active: *active,
                active_end: *active_end,
                accent: *accent,
                ripple: *ripple,
            },
            Primitive::WaveformTube {
                cycles,
                scroll_cycles,
                phase_radians,
                amplitude,
                strands,
                ring_every,
                colors,
                width,
                ..
            } => Primitive::WaveformTube {
                rect,
                cycles: *cycles,
                scroll_cycles: *scroll_cycles,
                phase_radians: *phase_radians,
                amplitude: *amplitude,
                strands: *strands,
                ring_every: *ring_every,
                colors: *colors,
                width: *width,
            },
            Primitive::SolenoidGraph {
                phase,
                cycles,
                amplitude,
                strands,
                strand_span,
                phase_bias,
                fold_center,
                fold_width,
                fold_shift,
                fold_scale,
                rib_spacing,
                rib_strength,
                width,
                mirrored,
                vertical,
                front,
                rear,
                accent,
                ..
            } => Primitive::SolenoidGraph {
                rect,
                phase: *phase,
                cycles: *cycles,
                amplitude: *amplitude,
                strands: *strands,
                strand_span: *strand_span,
                phase_bias: *phase_bias,
                fold_center: *fold_center,
                fold_width: *fold_width,
                fold_shift: *fold_shift,
                fold_scale: *fold_scale,
                rib_spacing: *rib_spacing,
                rib_strength: *rib_strength,
                width: *width,
                mirrored: *mirrored,
                vertical: *vertical,
                front: *front,
                rear: *rear,
                accent: *accent,
            },
            Primitive::HexTile {
                fill,
                fill_gradient,
                gradient_phase,
                outline,
                mark_fill,
                mark_outline,
                strike,
                border_width,
                grain,
                bloom_strength,
                strike_progress,
                ..
            } => Primitive::HexTile {
                rect,
                fill: *fill,
                fill_gradient: *fill_gradient,
                gradient_phase: *gradient_phase,
                outline: *outline,
                mark_fill: *mark_fill,
                mark_outline: *mark_outline,
                strike: *strike,
                border_width: *border_width,
                grain: *grain,
                bloom_strength: *bloom_strength,
                strike_progress: *strike_progress,
            },
            Primitive::CrtOverlay {
                scanline_alpha,
                vignette_alpha,
                inner_radius,
                center,
                radii,
                ..
            } => Primitive::CrtOverlay {
                rect,
                scanline_alpha: *scanline_alpha,
                vignette_alpha: *vignette_alpha,
                inner_radius: *inner_radius,
                center: *center,
                radii: *radii,
            },
            Primitive::RadialOverlay {
                color,
                center,
                radii,
                fade_at,
                ..
            } => Primitive::RadialOverlay {
                rect,
                color: *color,
                center: *center,
                radii: *radii,
                fade_at: *fade_at,
            },
            Primitive::SevenSegmentDisplay {
                masks,
                on,
                off,
                glow_strength,
                ..
            } => Primitive::SevenSegmentDisplay {
                rect,
                masks: *masks,
                on: *on,
                off: *off,
                glow_strength: *glow_strength,
            },
            Primitive::AlarmTape {
                mode,
                color,
                field,
                phase,
                ..
            } => Primitive::AlarmTape {
                rect,
                mode: *mode,
                color: *color,
                field: *field,
                phase: *phase,
            },
        };
        DrawItem {
            clip,
            z: layout.z,
            primitive,
        }
    }
}

impl From<Rect> for ClipRect {
    fn from(rect: Rect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}
