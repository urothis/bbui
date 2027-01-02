use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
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

/// An immutable style identity shared by retained text draw items.
/// Distinct identities repaint even when their values happen to match.
#[derive(Debug, Clone)]
pub struct SharedTextRenderStyle(
    Arc<TextRenderStyle>,
    pub(crate) Option<Arc<bbui_text::UiTextRuns>>,
);

impl SharedTextRenderStyle {
    pub fn new(style: TextRenderStyle) -> Self {
        Self(Arc::new(style), None)
    }
    pub fn with_runs(style: TextRenderStyle, runs: bbui_text::UiTextRuns) -> Self {
        Self(Arc::new(style), Some(Arc::new(runs)))
    }
}

impl AsRef<TextRenderStyle> for SharedTextRenderStyle {
    fn as_ref(&self) -> &TextRenderStyle {
        self.0.as_ref()
    }
}

impl std::ops::Deref for SharedTextRenderStyle {
    type Target = TextRenderStyle;

    fn deref(&self) -> &Self::Target {
        self.as_ref()
    }
}

impl PartialEq for SharedTextRenderStyle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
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
#[cfg_attr(
    target_pointer_width = "64",
    expect(
        clippy::large_enum_variant,
        reason = "boxing text style would allocate for every wrapped text draw item"
    )
)]
pub enum Primitive {
    /// Package-owned typed material data awaiting the package's paint conversion.
    DeferredMaterial {
        rect: ClipRect,
        payload: DeferredMaterial,
    },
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
    /// Styled text whose immutable metrics are shared by a retained painter.
    /// Cloning a draw item does not clone its font fallback list.
    TextShared {
        origin: [f32; 2],
        text: String,
        color: Rgba,
        max_width: f32,
        wrap: bool,
        style: SharedTextRenderStyle,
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
    /// A straight bar whose positive-normal side is cut at each end. The
    /// shape stays in the batched curve path, including angled sever gaps.
    PolygonBar {
        start: [f32; 2],
        end: [f32; 2],
        width: f32,
        slant_start: f32,
        slant_end: f32,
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
        // A fully scrolled-out paint still needs its ancestor clip. Falling back
        // to the paint bounds here would let it draw over fixed headers.
        let clip = layout
            .clip
            .map(|clip| clip.intersection(layout.rect).unwrap_or(clip))
            .map(ClipRect::from)
            .unwrap_or(rect);
        let primitive = match &self.0 {
            Primitive::DeferredMaterial { payload, .. } => Primitive::DeferredMaterial {
                rect,
                payload: payload.clone(),
            },
            Primitive::CustomMaterial {
                rect: material_rect,
                material,
            } => {
                // Package materials may need a symmetric quad outset for
                // bloom. The layout still supplies the nominal bounds; a
                // negative local origin extends the quad beyond those bounds.
                let outset_x = (-material_rect.x).max(0.0);
                let outset_y = (-material_rect.y).max(0.0);
                Primitive::CustomMaterial {
                    rect: ClipRect {
                        x: rect.x - outset_x,
                        y: rect.y - outset_y,
                        width: rect.width + outset_x * 2.0,
                        height: rect.height + outset_y * 2.0,
                    },
                    material: material.clone(),
                }
            }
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
            Primitive::TextShared {
                text,
                color,
                max_width,
                wrap,
                style,
                ..
            } => Primitive::TextShared {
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
            Primitive::PolygonBar {
                start,
                end,
                width,
                slant_start,
                slant_end,
                start_color,
                end_color,
            } => Primitive::PolygonBar {
                start: *start,
                end: *end,
                width: *width,
                slant_start: *slant_start,
                slant_end: *slant_end,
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
