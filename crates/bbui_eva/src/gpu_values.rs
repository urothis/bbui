//! Eva shader parameter packing and validation.

use super::gpu::{EvaGpuValues, valid_clip};
use super::gpu_paint::{AlarmTapeMode, EvaGpuPaint};
use bbui_render::ClipRect;
use bbui_style::Rgba;
use bevy::math::Vec4;

pub(super) fn gpu_values(primitive: &EvaGpuPaint) -> Option<EvaGpuValues> {
    if let EvaGpuPaint::SyncFrame {
        rect,
        divider,
        bottom,
        bottom_width,
    } = primitive
    {
        if !valid_clip(*rect)
            || !divider.is_finite()
            || !bottom.is_finite()
            || !bottom_width.is_finite()
            || !(0.5..=4.0).contains(bottom_width)
        {
            return None;
        }
        let color = |value: Rgba| Vec4::new(value.0, value.1, value.2, value.3);
        return Some(EvaGpuValues {
            rect: *rect,
            parameters: Vec4::new(*bottom_width, 720.0, 0.0, 13.0),
            pointer: Vec4::ZERO,
            background: Vec4::ZERO,
            grid: color(*divider),
            active: color(*bottom),
            active_end: Vec4::ZERO,
            accent: Vec4::ZERO,
            ripple: Vec4::ZERO,
            active_mid: Vec4::ZERO,
            palette_options: Vec4::ZERO,
            background_mid: Vec4::ZERO,
            background_end: Vec4::ZERO,
        });
    }
    if let EvaGpuPaint::SolenoidGraph {
        rect,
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
    } = primitive
    {
        if !valid_clip(*rect)
            || ![
                phase,
                cycles,
                amplitude,
                strand_span,
                phase_bias,
                fold_center,
                fold_width,
                fold_shift,
                fold_scale,
                rib_strength,
                width,
            ]
            .into_iter()
            .all(|value| value.is_finite())
            || !(0.0..1.0).contains(phase)
            || !(0.01..=8.0).contains(cycles)
            || !(0.01..=0.5).contains(amplitude)
            || !(2..=128).contains(strands)
            || !(0.1..=6.2831855).contains(strand_span)
            || !(-6.2831855..=6.2831855).contains(phase_bias)
            || !(0.0..=1.0).contains(fold_center)
            || !(0.05..=1.0).contains(fold_width)
            || !(-0.5..=0.5).contains(fold_shift)
            || !(0.0..=0.8).contains(fold_scale)
            || !(1..=96).contains(rib_spacing)
            || !(0.0..=24.0).contains(rib_strength)
            || !(0.5..=4.0).contains(width)
            || ![front, rear, accent]
                .into_iter()
                .all(|color| color.is_finite())
        {
            return None;
        }
        let color = |value: Rgba| Vec4::new(value.0, value.1, value.2, value.3);
        return Some(EvaGpuValues {
            rect: *rect,
            parameters: Vec4::new(*cycles, *phase, *amplitude, 12.0),
            pointer: Vec4::new(
                *strand_span,
                f32::from(*strands),
                f32::from(*rib_spacing),
                *width,
            ),
            background: color(*front),
            grid: color(*rear),
            active: color(*accent),
            active_end: Vec4::new(
                if *mirrored { 1.0 } else { 0.0 },
                if *vertical { 1.0 } else { 0.0 },
                *rib_strength,
                *phase_bias,
            ),
            accent: Vec4::new(*fold_center, *fold_width, *fold_shift, *fold_scale),
            ripple: Vec4::ZERO,
            active_mid: Vec4::ZERO,
            palette_options: Vec4::ZERO,
            background_mid: Vec4::ZERO,
            background_end: Vec4::ZERO,
        });
    }
    if let EvaGpuPaint::WaveformTube {
        rect,
        cycles,
        scroll_cycles,
        phase_radians,
        amplitude,
        strands,
        ring_every,
        colors,
        width,
    } = primitive
    {
        if !valid_clip(*rect)
            || ![cycles, scroll_cycles, phase_radians, amplitude, width]
                .into_iter()
                .all(|value| value.is_finite())
            || !(0.25..=8.0).contains(cycles)
            || !(0.0..=0.5).contains(amplitude)
            || *strands == 0
            || *strands > 16
            || *ring_every > 96
            || *width <= 0.0
            || colors.iter().any(|color| !color.is_finite())
        {
            return None;
        }
        let color = |color: Rgba| Vec4::new(color.0, color.1, color.2, color.3);
        return Some(EvaGpuValues {
            rect: *rect,
            parameters: Vec4::new(*cycles, *scroll_cycles, *amplitude, 11.0),
            pointer: Vec4::new(
                *phase_radians,
                f32::from(*strands),
                f32::from(*ring_every),
                *width,
            ),
            background: color(colors[0]),
            grid: color(colors[1]),
            active: color(colors[2]),
            active_end: Vec4::ZERO,
            accent: Vec4::ZERO,
            ripple: Vec4::ZERO,
            active_mid: Vec4::ZERO,
            palette_options: Vec4::ZERO,
            background_mid: Vec4::ZERO,
            background_end: Vec4::ZERO,
        });
    }
    if let EvaGpuPaint::RadialOverlay {
        rect,
        color,
        center,
        radii,
        fade_at,
    } = primitive
    {
        if !valid_clip(*rect)
            || !color.is_finite()
            || !fade_at.is_finite()
            || !center
                .iter()
                .chain(radii.iter())
                .all(|value| value.is_finite())
            || radii.iter().any(|value| *value <= 0.0)
        {
            return None;
        }
        return Some(EvaGpuValues {
            rect: *rect,
            parameters: Vec4::new(fade_at.clamp(0.01, 1.0), 0.0, 0.0, 10.0),
            pointer: Vec4::new(center[0], center[1], radii[0], radii[1]),
            background: Vec4::new(color.0, color.1, color.2, color.3),
            grid: Vec4::ZERO,
            active: Vec4::ZERO,
            active_end: Vec4::ZERO,
            accent: Vec4::ZERO,
            ripple: Vec4::ZERO,
            active_mid: Vec4::ZERO,
            palette_options: Vec4::ZERO,
            background_mid: Vec4::ZERO,
            background_end: Vec4::ZERO,
        });
    }
    if let EvaGpuPaint::CrtOverlay {
        rect,
        scanline_alpha,
        vignette_alpha,
        inner_radius,
        center,
        radii,
    } = primitive
    {
        if !valid_clip(*rect)
            || !scanline_alpha.is_finite()
            || !vignette_alpha.is_finite()
            || !inner_radius.is_finite()
            || !center
                .iter()
                .chain(radii.iter())
                .all(|value| value.is_finite())
            || radii.iter().any(|value| *value <= 0.0)
        {
            return None;
        }
        return Some(EvaGpuValues {
            rect: *rect,
            parameters: Vec4::new(
                scanline_alpha.clamp(0.0, 1.0),
                vignette_alpha.clamp(0.0, 1.0),
                inner_radius.clamp(0.0, 1.0),
                9.0,
            ),
            pointer: Vec4::new(center[0], center[1], radii[0], radii[1]),
            background: Vec4::ZERO,
            grid: Vec4::ZERO,
            active: Vec4::ZERO,
            active_end: Vec4::ZERO,
            accent: Vec4::ZERO,
            ripple: Vec4::ZERO,
            active_mid: Vec4::ZERO,
            palette_options: Vec4::ZERO,
            background_mid: Vec4::ZERO,
            background_end: Vec4::ZERO,
        });
    }
    if let EvaGpuPaint::AlarmTape {
        rect,
        mode,
        color,
        field,
        phase,
    } = primitive
    {
        if !valid_clip(*rect) || !phase.is_finite() || !color.is_finite() || !field.is_finite() {
            return None;
        }
        let vec = |c: &Rgba| Vec4::new(c.0, c.1, c.2, c.3);
        return Some(EvaGpuValues {
            rect: *rect,
            parameters: Vec4::new(
                phase.rem_euclid(1.0),
                0.0,
                0.0,
                match mode {
                    AlarmTapeMode::ChevronUp => 6.0,
                    AlarmTapeMode::ChevronDown => 7.0,
                    AlarmTapeMode::Inward => 8.0,
                    AlarmTapeMode::HatchWide => 8.5,
                    AlarmTapeMode::HatchThin => 8.75,
                },
            ),
            pointer: Vec4::ZERO,
            background: vec(color),
            grid: vec(field),
            active: Vec4::ZERO,
            active_end: Vec4::ZERO,
            accent: Vec4::ZERO,
            ripple: Vec4::ZERO,
            active_mid: Vec4::ZERO,
            palette_options: Vec4::ZERO,
            background_mid: Vec4::ZERO,
            background_end: Vec4::ZERO,
        });
    }
    if let EvaGpuPaint::SevenSegmentDisplay {
        rect,
        masks,
        on,
        off,
        glow_strength,
    } = primitive
    {
        if !valid_clip(*rect) || !on.is_finite() || !off.is_finite() || !glow_strength.is_finite() {
            return None;
        }
        let color = |c: &Rgba| Vec4::new(c.0, c.1, c.2, c.3);
        return Some(EvaGpuValues {
            rect: *rect,
            parameters: Vec4::new(0.0, 5.0, glow_strength.clamp(0.0, 1.0), 5.0),
            pointer: Vec4::new(
                masks[0] as f32,
                masks[1] as f32,
                masks[2] as f32,
                masks[3] as f32,
            ),
            background: color(on),
            grid: color(off),
            active: Vec4::ZERO,
            active_end: Vec4::ZERO,
            accent: Vec4::ZERO,
            ripple: Vec4::new(masks[4] as f32, 0.0, 0.0, 0.0),
            active_mid: Vec4::ZERO,
            palette_options: Vec4::ZERO,
            background_mid: Vec4::ZERO,
            background_end: Vec4::ZERO,
        });
    }
    if let EvaGpuPaint::ChamferedRect {
        rect,
        fill,
        border,
        border_width,
        cut_x,
        cut_y,
        gradient,
        gradient_phase,
    } = primitive
    {
        if !valid_clip(*rect)
            || !fill.is_finite()
            || !border.is_finite()
            || !border_width.is_finite()
            || !cut_x.is_finite()
            || !cut_y.is_finite()
            || !gradient_phase.is_finite()
            || gradient.is_some_and(|colors| !colors.iter().all(|color| color.is_finite()))
        {
            return None;
        }
        let color = |c: &Rgba| Vec4::new(c.0, c.1, c.2, c.3);
        return Some(EvaGpuValues {
            rect: *rect,
            parameters: Vec4::new(
                border_width.clamp(0.0, 12.0),
                cut_x.clamp(0.0, 0.45),
                cut_y.clamp(0.0, 0.45),
                5.5,
            ),
            pointer: Vec4::new(
                if gradient.is_some() { 1.0 } else { 0.0 },
                gradient_phase.rem_euclid(1.0),
                0.0,
                0.0,
            ),
            background: color(fill),
            grid: color(border),
            active: gradient.map_or(Vec4::ZERO, |colors| color(&colors[0])),
            active_end: gradient.map_or(Vec4::ZERO, |colors| color(&colors[1])),
            accent: gradient.map_or(Vec4::ZERO, |colors| color(&colors[2])),
            ripple: gradient.map_or(Vec4::ZERO, |colors| color(&colors[3])),
            active_mid: Vec4::ZERO,
            palette_options: Vec4::ZERO,
            background_mid: Vec4::ZERO,
            background_end: Vec4::ZERO,
        });
    }
    if let EvaGpuPaint::CutCornerRect {
        rect,
        fill,
        fill_end,
        border,
        border_width,
        cut_ratio,
        corners,
    } = primitive
    {
        if !valid_clip(*rect)
            || !fill.is_finite()
            || fill_end.is_some_and(|color| !color.is_finite())
            || !border.is_finite()
            || !border_width.is_finite()
            || !cut_ratio.is_finite()
            || *corners > 15
        {
            return None;
        }
        let color = |c: &Rgba| Vec4::new(c.0, c.1, c.2, c.3);
        return Some(EvaGpuValues {
            rect: *rect,
            parameters: Vec4::new(
                border_width.clamp(0.0, 12.0),
                cut_ratio.clamp(0.0, 0.49),
                0.0,
                5.75,
            ),
            pointer: Vec4::new(0.0, 0.0, *corners as f32, 0.0),
            background: color(fill),
            grid: color(border),
            active: fill_end.map_or(color(fill), |end| color(&end)),
            active_end: Vec4::ZERO,
            accent: Vec4::ZERO,
            ripple: Vec4::ZERO,
            active_mid: Vec4::ZERO,
            palette_options: Vec4::ZERO,
            background_mid: Vec4::ZERO,
            background_end: Vec4::ZERO,
        });
    }
    if let EvaGpuPaint::HexTile {
        rect,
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
    } = primitive
    {
        let colors = [fill, outline, mark_fill, mark_outline, strike];
        if !valid_clip(*rect)
            || !border_width.is_finite()
            || !(0.0..=12.0).contains(border_width)
            || !grain.is_finite()
            || !bloom_strength.is_finite()
            || !strike_progress.is_finite()
            || !colors.iter().all(|color| color.is_finite())
            || fill_gradient.is_some_and(|pair| !pair.iter().all(|color| color.is_finite()))
            || gradient_phase.is_some_and(|phase| !phase.is_finite())
        {
            return None;
        }
        let color = |c: &Rgba| Vec4::new(c.0, c.1, c.2, c.3);
        let bloom = bloom_strength.clamp(0.0, 1.0);
        let padding = if bloom > 0.0 {
            (rect.width.min(rect.height) * 0.12).clamp(6.0, 32.0)
        } else {
            0.0
        };
        return Some(EvaGpuValues {
            rect: ClipRect {
                x: rect.x - padding,
                y: rect.y - padding,
                width: rect.width + padding * 2.0,
                height: rect.height + padding * 2.0,
            },
            parameters: Vec4::new(
                strike_progress.clamp(0.0, 1.0),
                *border_width,
                grain.clamp(0.0, 1.0),
                3.0,
            ),
            pointer: Vec4::new(
                if fill_gradient.is_some() {
                    if gradient_phase.is_some() { 2.0 } else { 1.0 }
                } else {
                    0.0
                },
                gradient_phase.unwrap_or(0.0).rem_euclid(1.0),
                padding,
                bloom,
            ),
            background: color(strike),
            grid: color(outline),
            active: fill_gradient.map_or(color(fill), |pair| color(&pair[0])),
            active_end: color(mark_fill),
            accent: color(mark_outline),
            ripple: fill_gradient.map_or(Vec4::ZERO, |pair| color(&pair[1])),
            active_mid: Vec4::ZERO,
            palette_options: Vec4::ZERO,
            background_mid: Vec4::ZERO,
            background_end: Vec4::ZERO,
        });
    }
    let EvaGpuPaint::HexField {
        rect,
        cell_radius,
        line_width,
        progress,
        mode,
        pointer,
        animation_seconds,
        grille,
        background,
        background_mid,
        background_end,
        grid,
        active,
        active_mid,
        active_end,
        accent,
        horizontal_gradient,
        bloom_alpha,
        ripple,
    } = primitive
    else {
        return None;
    };
    let colors = [
        background,
        background_mid,
        background_end,
        grid,
        active,
        active_mid,
        active_end,
        accent,
    ];
    if !valid_clip(*rect)
        || !cell_radius.is_finite()
        || !(4.0..=64.0).contains(cell_radius)
        || !line_width.is_finite()
        || !(0.25..=8.0).contains(line_width)
        || !progress.is_finite()
        || !animation_seconds.is_finite()
        || !grille
            .iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
        || !mode.is_finite()
        || !bloom_alpha.is_finite()
        || !(0.0..=1.0).contains(bloom_alpha)
        || !pointer.iter().all(|value| value.is_finite())
        || !ripple.iter().all(|value| value.is_finite())
        || !colors.iter().all(|color| color.is_finite())
    {
        return None;
    }
    let color = |c: &Rgba| Vec4::new(c.0, c.1, c.2, c.3);
    Some(EvaGpuValues {
        rect: *rect,
        parameters: Vec4::new(
            *cell_radius,
            *line_width,
            if *mode >= 1.5 {
                progress.clamp(-2.0, 3.0)
            } else {
                progress.clamp(0.0, 1.0)
            },
            *mode,
        ),
        pointer: Vec4::new(
            pointer[0],
            pointer[1],
            if *mode >= 1.5 {
                animation_seconds.rem_euclid(7.0 / 9.0)
            } else {
                // All source sway/pulse frequencies are tenths of a radian
                // per second, so their shared cycle is 20π seconds.
                animation_seconds.rem_euclid(20.0 * std::f32::consts::PI)
            },
            grille[0],
        ),
        background: color(background),
        background_mid: color(background_mid),
        background_end: color(background_end),
        grid: color(grid),
        active: color(active),
        active_mid: color(active_mid),
        active_end: color(active_end),
        accent: color(accent),
        palette_options: Vec4::new(f32::from(*horizontal_gradient), *bloom_alpha, 0.0, 0.0),
        ripple: Vec4::new(ripple[0], ripple[1], ripple[2], grille[1]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_field_packs_three_heat_colors_and_gradient_mode() {
        let rect = ClipRect {
            x: 0.0,
            y: 0.0,
            width: 320.0,
            height: 180.0,
        };
        let colors = [
            Rgba(0.9, 0.1, 0.0, 0.9),
            Rgba(0.6, 0.05, 0.0, 0.7),
            Rgba(0.3, 0.02, 0.0, 0.5),
        ];
        let primitive = EvaGpuPaint::HexField {
            rect,
            cell_radius: 10.0,
            line_width: 1.0,
            progress: 0.5,
            mode: 1.0,
            pointer: [-1.0, -1.0],
            animation_seconds: 0.0,
            grille: [0.0, 0.0],
            background: Rgba(0.0, 0.0, 0.0, 1.0),
            background_mid: Rgba(0.1, 0.0, 0.0, 1.0),
            background_end: Rgba(0.2, 0.0, 0.0, 1.0),
            grid: Rgba(0.2, 0.2, 0.2, 1.0),
            active: colors[0],
            active_mid: colors[1],
            active_end: colors[2],
            accent: Rgba(1.0, 0.2, 0.0, 1.0),
            horizontal_gradient: false,
            bloom_alpha: 0.24,
            ripple: [-1.0, -1.0, -1.0],
        };
        let values = gpu_values(&primitive).expect("valid source palette");
        assert_eq!(values.active.x, colors[0].0);
        assert_eq!(values.active_mid.x, colors[1].0);
        assert_eq!(values.active_end.x, colors[2].0);
        assert_eq!(values.palette_options.x, 0.0);
        assert_eq!(values.palette_options.y, 0.24);
        assert_eq!(values.background_mid.x, 0.1);
        assert_eq!(values.background_end.x, 0.2);
        let mut gradient = primitive.clone();
        if let EvaGpuPaint::HexField {
            horizontal_gradient,
            ..
        } = &mut gradient
        {
            *horizontal_gradient = true;
        }
        assert_eq!(
            gpu_values(&gradient).map(|values| values.palette_options.x),
            Some(1.0)
        );
    }

    #[test]
    fn waveform_tube_uses_one_validated_gpu_material() {
        let primitive = EvaGpuPaint::WaveformTube {
            rect: ClipRect {
                x: 4.0,
                y: 8.0,
                width: 360.0,
                height: 180.0,
            },
            cycles: 1.25,
            scroll_cycles: 0.25,
            phase_radians: 0.35,
            amplitude: 0.36,
            strands: 11,
            ring_every: 5,
            colors: [Rgba(0.8, 0.3, 0.1, 1.0); 3],
            width: 1.5,
        };
        let values = gpu_values(&primitive).expect("valid one-draw tube");
        assert_eq!(values.parameters.w, 11.0);
        assert_eq!(values.pointer.y, 11.0);
        assert_eq!(values.pointer.z, 5.0);
        let mut invalid = primitive.clone();
        if let EvaGpuPaint::WaveformTube { strands, .. } = &mut invalid {
            *strands = 0;
        }
        assert!(gpu_values(&invalid).is_none());
    }

    #[test]
    fn solenoid_graph_packs_wave_strands_and_tube_ribs() {
        let primitive = EvaGpuPaint::SolenoidGraph {
            rect: ClipRect {
                x: 0.0,
                y: 0.0,
                width: 470.0,
                height: 790.0,
            },
            phase: 0.25,
            cycles: 1.25,
            amplitude: 0.36,
            strands: 11,
            strand_span: std::f32::consts::TAU,
            phase_bias: 0.0,
            fold_center: 0.5,
            fold_width: 0.2,
            fold_shift: 0.3,
            fold_scale: 0.3,
            rib_spacing: 5,
            rib_strength: 8.0,
            width: 1.5,
            mirrored: true,
            vertical: true,
            front: Rgba(0.2, 1.0, 0.5, 1.0),
            rear: Rgba(0.0, 0.4, 0.2, 1.0),
            accent: Rgba(0.5, 1.0, 0.7, 1.0),
        };
        let values = gpu_values(&primitive).expect("valid noodle strands");
        assert_eq!(values.parameters.w, 12.0);
        assert_eq!(values.pointer.x, std::f32::consts::TAU);
        assert_eq!(values.pointer.y, 11.0);
        assert_eq!(values.pointer.z, 5.0);
        assert_eq!(values.active_end.x, 1.0);
        assert_eq!(values.active_end.y, 1.0);
        assert_eq!(values.active_end.z, 8.0);
        assert_eq!(values.accent.z, 0.3);
        assert_eq!(values.accent.w, 0.3);
        let mut invalid = primitive.clone();
        if let EvaGpuPaint::SolenoidGraph { strands, .. } = &mut invalid {
            *strands = 129;
        }
        assert!(gpu_values(&invalid).is_none());
    }

    #[test]
    fn inverse_wave_lookup_finds_the_nearest_dense_strand() {
        use std::f32::consts::{PI, TAU};

        for strands in [2, 3, 11, 64, 128] {
            for span in [0.1, 1.25, 2.5, 3.5, 4.0, TAU] {
                for angle_step in -12..=12 {
                    let angle = angle_step as f32 * 0.31;
                    for sample in -12..=12 {
                        let y = sample as f32 * 0.1;
                        let first = y.clamp(-1.0, 1.0).asin();
                        let mut candidates = [0usize; 6];
                        for (branch, root) in [first, PI - first].into_iter().enumerate() {
                            let root = root + TAU * ((angle + span * 0.5 - root) / TAU).round();
                            let nearest = (((root - angle) / span).clamp(0.0, 1.0)
                                * (strands - 1) as f32)
                                .round() as i32;
                            for (slot, neighbor) in [-1, 0, 1].into_iter().enumerate() {
                                candidates[branch * 3 + slot] =
                                    (nearest + neighbor).clamp(0, strands - 1) as usize;
                            }
                        }
                        let distance = |index: usize| {
                            let wave = angle + index as f32 * span / (strands - 1) as f32;
                            (y - wave.sin()).abs() / (1.0 + 0.64 * wave.cos().powi(2)).sqrt()
                        };
                        let found = candidates
                            .into_iter()
                            .map(distance)
                            .fold(f32::INFINITY, f32::min);
                        let exhaustive = (0..strands as usize)
                            .map(distance)
                            .fold(f32::INFINITY, f32::min);
                        assert!((found - exhaustive).abs() < 1e-5);
                    }
                }
            }
        }
    }

    #[test]
    fn hazard_hatches_use_two_single_draw_gpu_modes() {
        let rect = ClipRect {
            x: 0.0,
            y: 0.0,
            width: 480.0,
            height: 14.0,
        };
        for (mode, expected) in [
            (AlarmTapeMode::HatchWide, 8.5),
            (AlarmTapeMode::HatchThin, 8.75),
        ] {
            let primitive = EvaGpuPaint::AlarmTape {
                rect,
                mode,
                color: Rgba(0.8, 0.1, 0.05, 1.0),
                field: Rgba::TRANSPARENT,
                phase: 0.0,
            };
            assert_eq!(
                gpu_values(&primitive).map(|value| value.parameters.w),
                Some(expected)
            );
        }
    }

    #[test]
    fn crt_and_radial_overlays_use_single_gpu_material_with_validated_geometry() {
        let rect = ClipRect {
            x: 0.0,
            y: 0.0,
            width: 1280.0,
            height: 900.0,
        };
        let crt = EvaGpuPaint::CrtOverlay {
            rect,
            scanline_alpha: 0.08,
            vignette_alpha: 0.45,
            inner_radius: 0.62,
            center: [0.55, 0.5],
            radii: [0.5, 0.475],
        };
        let radial = EvaGpuPaint::RadialOverlay {
            rect,
            color: Rgba(0.47, 0.063, 0.039, 0.6),
            center: [0.6, 0.5],
            radii: [0.4, 0.45],
            fade_at: 0.85,
        };
        assert_eq!(gpu_values(&crt).map(|value| value.parameters.w), Some(9.0));
        assert_eq!(
            gpu_values(&radial).map(|value| value.parameters.w),
            Some(10.0)
        );
        let invalid = EvaGpuPaint::RadialOverlay {
            rect,
            color: Rgba(0.47, 0.063, 0.039, 0.6),
            center: [0.6, 0.5],
            radii: [0.0, 0.45],
            fade_at: 0.85,
        };
        assert!(gpu_values(&invalid).is_none());
    }
}
