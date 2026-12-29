//! Independent implementation of the geometry described in Huang's ornalt.dh.
//! All coordinates use the planner's isotropic design space.
use super::plan::{cell, turn};
use bevy::prelude::*;

pub fn centroid(poly: &[Vec2]) -> Vec2 {
    let mut area = 0.;
    let mut moment = Vec2::ZERO;
    // Translate to the first vertex to avoid cancellation in small cells.
    let origin = poly[0];
    for edge in poly[1..].windows(2) {
        let a = edge[0] - origin;
        let b = edge[1] - origin;
        let cross = a.perp_dot(b);
        area += cross;
        moment += (a + b) * cross;
    }
    if area.abs() < 1e-10 {
        origin
    } else {
        origin + moment / (3. * area)
    }
}

pub fn relax(points: &mut [Vec2], sites: &[Vec2], cells: &[Vec<usize>], width: f32) {
    let mut heavy = vec![Vec::new(); points.len()];
    for (i, ids) in cells.iter().take(sites.len() / 10).enumerate() {
        for &id in ids {
            heavy[id].push((sites[i], super::plan::weight(i, sites.len())));
        }
    }
    for _ in 0..3 {
        let old = points.to_vec();
        for (i, &p) in old.iter().enumerate() {
            let dual = cell(p, &old, width);
            // A clipped dual polygon would give a biased centroid.
            if dual
                .iter()
                .any(|v| v.x < 1e-6 || v.y < 1e-6 || v.x > width - 1e-6 || v.y > 1. - 1e-6)
            {
                continue;
            }
            let push = heavy[i]
                .iter()
                .map(|&(q, w)| (p - q) * (w - 1.).min(1.45))
                .sum::<Vec2>()
                * 0.1;
            let next = p.lerp(centroid(&dual), 0.5) + push;
            if next.x > 0. && next.x < width && next.y > 0. && next.y < 1. {
                points[i] = next;
            }
        }
    }
}

/// Nearest positive exit from a polygon, including concave boundaries.
pub fn ray(poly: &[Vec2], p: Vec2, dir: Vec2) -> f32 {
    let mut limit = f32::INFINITY;
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let edge = b - a;
        let det = dir.perp_dot(edge);
        if det.abs() < 1e-10 {
            continue;
        }
        let t = (a - p).perp_dot(edge) / det;
        let u = (a - p).perp_dot(dir) / det;
        if t > 1e-6 && (-1e-5..=1.00001).contains(&u) {
            limit = limit.min(t);
        }
    }
    if limit.is_finite() { limit } else { 0. }
}

/// Unit-curl Hobby interpolation. Solve the tridiagonal angle system by
/// eliminating each incoming tangent before computing the next row.
pub fn hobby(knots: &[Vec2]) -> Vec<Vec4> {
    let chords: Vec<_> = knots.windows(2).map(|w| w[1] - w[0]).collect();
    let n = chords.len();
    if n == 0 {
        return vec![];
    }
    let mut angle = vec![0.; n + 1];
    for i in 1..n {
        angle[i] = turn(chords[i - 1], chords[i]);
    }
    let mut upper = vec![0.; n + 1];
    let mut alpha = vec![0.; n + 1];
    if n > 1 {
        upper[0] = 1.;
        alpha[0] = -angle[1];
        for i in 1..=n {
            let (left, diag, right, rhs) = if i == n {
                (1., 1., 0., 0.)
            } else {
                let a = chords[i - 1].length().max(1e-6).recip();
                let b = chords[i].length().max(1e-6).recip();
                (a, 2. * (a + b), b, -2. * a * angle[i] - b * angle[i + 1])
            };
            let pivot = diag - left * upper[i - 1];
            upper[i] = right / pivot;
            alpha[i] = (rhs - left * alpha[i - 1]) / pivot;
        }
        for i in (0..n).rev() {
            alpha[i] -= upper[i] * alpha[i + 1];
        }
    }
    let handle = |d: Vec2, a: f32, b: f32| {
        let scale = 2. / (3. + a.cos() + 2. * b.cos()).max(0.5);
        Vec2::from_angle(a).rotate(d) * scale
    };
    chords
        .into_iter()
        .enumerate()
        .map(|(i, d)| {
            let a = alpha[i];
            let b = -alpha[i + 1] - angle[i + 1];
            let l = knots[i] + handle(d, a, b);
            let r = knots[i + 1] - handle(d, -b, a);
            Vec4::new(l.x, l.y, r.x, r.y)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn centroid_and_ray_intersections() {
        let poly = [
            Vec2::ZERO,
            Vec2::new(2., 0.),
            Vec2::new(2., 1.),
            Vec2::new(0., 1.),
        ];
        let c = centroid(&poly);
        assert!(c.distance(Vec2::new(1., 0.5)) < 1e-6);
        assert_eq!(ray(&poly, c, Vec2::X), 1.);
        assert_eq!(ray(&poly, c, -Vec2::Y), 0.5);
        assert!((ray(&poly, c, Vec2::ONE.normalize()) - 0.5_f32.sqrt()).abs() < 1e-6);
    }

    #[test]
    fn hobby_interpolation_has_shared_tangents() {
        let p = [Vec2::ZERO, Vec2::X, Vec2::new(1.5, 1.), Vec2::new(2.5, 0.9)];
        let controls = hobby(&p);
        assert_eq!(controls.len(), 3);
        for i in 1..3 {
            let a = p[i] - controls[i - 1].zw();
            let b = controls[i].xy() - p[i];
            assert!(turn(a, b).abs() < 1e-5);
        }
        let line = hobby(&p[..2]);
        assert!(line[0].xy().distance(Vec2::X / 3.) < 1e-6);
        assert!(line[0].zw().distance(Vec2::X * 2. / 3.) < 1e-6);
    }
}
