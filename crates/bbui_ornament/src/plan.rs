//! Geometry in units of surface height. Rebuilt only when layout controls change.
use super::*;
pub const N: usize = 160;
pub(super) const WIDTH: f32 = 856. / 616.;
const V: usize = 352;

#[derive(Clone, Debug, PartialEq, bevy::render::render_resource::ShaderType)]
pub struct Plan {
    pub sites: [Vec4; N],
    pub stems: [Vec4; N],
    pub centers: [Vec4; N],
    pub corners: [Vec4; V],
    pub counts: Vec4,
}

// Establish a few focal sites, supporting blooms, and smaller filler cells.
// Later candidates compare their clearance against each site's own scale.
pub(super) fn weight(i: usize, n: usize) -> f32 {
    if i < n / 10 {
        if i < (n / 40).max(1) { 3.05 } else { 1.68 }
    } else if i < n / 3 {
        1.20
    } else {
        0.88
    }
}

fn clearance(p: Vec2, sites: &[Vec2], weights: &[f32]) -> f32 {
    sites
        .iter()
        .zip(weights)
        .map(|(q, w)| p.distance_squared(*q) / (w * w))
        .fold(f32::INFINITY, f32::min)
}
fn sample(mut seed: u32, n: usize, width: f32) -> Vec<Vec2> {
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    };
    let mut sites = Vec::new();
    let weights: Vec<_> = (0..n).map(|i| weight(i, n)).collect();
    for i in 0..n {
        let pad = if i < n / 10 {
            (0.055 * weights[i]).min(0.18)
        } else {
            0.008
        };
        let mut best = -1.;
        let mut choice = Vec2::ZERO;
        for _ in 0..16 {
            let p = Vec2::new(
                pad + rand() * (width - 2. * pad),
                pad + rand() * (1. - 2. * pad),
            );
            let score = clearance(p, &sites, &weights);
            if score > best {
                best = score;
                choice = p;
            }
        }
        sites.push(choice);
    }
    sites
}

// Clip by the half-plane on this site's side of each perpendicular bisector.
pub(super) fn cell(p: Vec2, sites: &[Vec2], width: f32) -> Vec<Vec2> {
    let mut poly = vec![
        Vec2::ZERO,
        Vec2::new(width, 0.),
        Vec2::new(width, 1.),
        Vec2::Y,
    ];
    let mut out = Vec::new();
    for &q in sites {
        if p == q {
            continue;
        }
        let normal = q - p;
        let mid = (p + q) * 0.5;
        let mut a = poly[poly.len() - 1];
        let mut da = (a - mid).dot(normal);
        for &b in &poly {
            let db = (b - mid).dot(normal);
            if (da > 0.) != (db > 0.) {
                out.push(a.lerp(b, da / (da - db)));
            }
            if db <= 0. {
                out.push(b);
            }
            a = b;
            da = db;
        }
        std::mem::swap(&mut poly, &mut out);
        out.clear();
    }
    poly
}

pub(super) fn turn(a: Vec2, b: Vec2) -> f32 {
    a.perp_dot(b).atan2(a.dot(b))
}
fn height(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).normalize_or_zero().perp_dot(c - a).abs()
}

// Separate uniforms keep each binding below WebGPU's 16 KiB portable limit.
#[derive(Clone, Debug, PartialEq, bevy::render::render_resource::ShaderType)]
pub struct Fit {
    pub profiles: [Vec4; N],
    pub handles: [Vec4; V],
    pub petals: [UVec4; N * 3],
}
#[derive(Clone, Debug, PartialEq, bevy::render::render_resource::ShaderType)]
pub struct Faces {
    pub attachments: [UVec4; V / 4],
    pub bounds: [Vec4; N],
    pub ranges: [UVec4; N],
    pub indices: [UVec4; V],
}

struct Walk {
    parent: Vec<usize>,
    time: Vec<f32>,
    paths: Vec<Vec<usize>>,
    flowers: Vec<Option<usize>>,
    buds: Vec<Option<usize>>,
}

// Shape runs of roughly eight edges into alternating arcs before fitting
// flowers and leaves. Move shared corners once, including any fork bases.
fn sweep_paths(
    points: &mut [Vec2],
    cells: &[Vec<usize>],
    graph: &mut Walk,
    width: f32,
) -> Vec<f32> {
    let mut rhythm = vec![0.; points.len()];
    let mut wedges = vec![Vec::new(); points.len()];
    for face in cells {
        for (i, &v) in face.iter().enumerate() {
            let n = face.len();
            wedges[v].push((face[(i + n - 1) % n], face[(i + 1) % n]));
        }
    }
    for path in &graph.paths {
        let n = path.len() - 1;
        if n >= 5 {
            let original: Vec<_> = path.iter().map(|&v| points[v]).collect();
            let mut distance = vec![0.; n + 1];
            for i in 1..=n {
                distance[i] = distance[i - 1] + original[i].distance(original[i - 1]);
            }
            let mean = distance[n] / n as f32;
            let cycles = (n as f32 / 8.).round().max(1.);
            // Follow the existing bend on the first shoulder.
            let sign = if (original[4] - original[0]).perp_dot(original[2] - original[0]) < 0. {
                -1.
            } else {
                1.
            };
            for i in 1..=n {
                let phase = std::f32::consts::TAU * cycles / distance[n].max(1e-6);
                let v = path[i];
                rhythm[v] = sign * ((distance[i] + distance[i - 1]) * 0.5 * phase).sin();
                if i == n {
                    continue;
                }
                let a = original[i.saturating_sub(2)];
                let b = original[(i + 2).min(n)];
                let axis = (b - a).normalize_or_zero();
                let normal = Vec2::new(-axis.y, axis.x);
                let smooth = (original[i - 1] + original[i + 1]) * 0.5 - original[i];
                let wave = sign * (distance[i] * phase).sin();
                let mut delta =
                    (smooth * 0.72 + normal * mean * 0.55 * wave).clamp_length_max(mean * 0.56);
                // Keep every incident face on the same side of each edge.
                for _ in 0..6 {
                    let q = original[i] + delta;
                    if q.x > 0.
                        && q.x < width
                        && q.y > 0.
                        && q.y < 1.
                        && wedges[v].iter().all(|&(l, r)| {
                            let u = points[l] - original[i];
                            let w = points[r] - original[i];
                            let old = u.perp_dot(w);
                            let new = (u - delta).perp_dot(w - delta);
                            new * old >= 0.16 * old * old
                                && q.distance(points[l]).min(q.distance(points[r])) > mean * 0.2
                        })
                    {
                        points[v] = q;
                        break;
                    }
                    delta *= 0.5;
                }
            }
        }
        for edge in path.windows(2) {
            graph.time[edge[1]] = graph.time[edge[0]] + points[edge[0]].distance(points[edge[1]]);
        }
    }
    rhythm
}

/// As in walk_all, exhaust forks on existing paths before starting a new tree.
/// Each step consumes an unvisited corner. Site endpoints are stored separately.
fn walk(
    pts: &[Vec2],
    adj: &[Vec<usize>],
    cells: &[Vec<usize>],
    centers: &[Vec2],
    branching: f32,
    width: f32,
) -> Walk {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
    let heavy = cells.len() / 10;
    let mut graph = Walk {
        parent: (0..pts.len()).collect(),
        time: vec![0.; pts.len()],
        paths: Vec::new(),
        flowers: vec![None; cells.len()],
        buds: vec![None; cells.len()],
    };
    let mut incident = vec![Vec::new(); pts.len()];
    let mut areas = vec![0.; cells.len()];
    for (i, ids) in cells.iter().enumerate() {
        for (&a, &b) in ids.iter().zip(ids.iter().cycle().skip(1)) {
            incident[a].push(i);
            areas[i] += pts[a].perp_dot(pts[b]);
        }
    }
    let mut visited: Vec<_> = pts
        .iter()
        .map(|p| p.x < 1e-6 || p.y < 1e-6 || p.x > width - 1e-6 || p.y > 1. - 1e-6)
        .collect();
    let mut forks = Vec::new();
    // At the default control value use the original (-45°,90°) turn window.
    let scale = 1.0 + (0.55 - branching.clamp(0., 1.)) * 0.85;
    loop {
        let fork = forks.iter().find_map(|&a: &usize| {
            adj[a]
                .iter()
                .copied()
                .find(|&b| !visited[b])
                .map(|b| (a, b))
        });
        let mut path = Vec::new();
        let mut incoming = None;
        let mut start_site = None;
        let mut cur;
        if let Some((a, b)) = fork {
            path.push(a);
            cur = b;
            incoming = Some(pts[b] - pts[a]);
            graph.parent[b] = a;
            graph.time[b] = graph.time[a] + pts[a].distance(pts[b]);
        } else if let Some((i, a)) =
            (0..heavy)
                .filter(|&i| graph.flowers[i].is_none())
                .find_map(|i| {
                    cells[i]
                        .iter()
                        .copied()
                        .find(|&a| !visited[a])
                        .map(|a| (i, a))
                })
        {
            cur = a;
            graph.flowers[i] = Some(a);
            start_site = Some(i);
            incoming = Some(pts[a] - centers[i]);
        } else if let Some(a) = visited.iter().position(|&v| !v) {
            cur = a;
        } else {
            break;
        }
        visited[cur] = true;
        path.push(cur);
        let mut terminal = false;
        while let Some(next) = adj[cur].iter().copied().find(|&j| {
            !visited[j]
                && incoming.is_none_or(|d| {
                    let a = turn(d, pts[j] - pts[cur]);
                    a > -FRAC_PI_4 * scale && a < FRAC_PI_2 * scale
                })
        }) {
            let step = pts[next] - pts[cur];
            graph.parent[next] = cur;
            graph.time[next] = graph.time[cur] + step.length();
            visited[next] = true;
            path.push(next);
            cur = next;
            if incoming.is_some()
                && let Some(&i) = incident[cur].iter().find(|&&i| {
                    i < heavy && graph.flowers[i].is_none() && step.dot(centers[i] - pts[cur]) > 0.
                })
            {
                graph.flowers[i] = Some(cur);
                terminal = true;
                break;
            }
            incoming = Some(step);
        }
        let first = usize::from(start_site.is_none());
        let last = path.len() - usize::from(!terminal);
        if last > first {
            forks.extend_from_slice(&path[first..last]);
        }
        if path.len() > 1 {
            graph.paths.push(path);
        }
    }
    // Reserve the largest forward-facing unclaimed cell for each terminal bud.
    for path in &graph.paths {
        let a = path[path.len() - 2];
        let b = path[path.len() - 1];
        if graph.flowers.contains(&Some(b)) || forks.contains(&b) {
            continue;
        }
        if let Some(&i) = incident[b]
            .iter()
            .find(|&&i| i < heavy && graph.flowers[i].is_none())
        {
            graph.flowers[i] = Some(b);
        } else if let Some(&i) = incident[b]
            .iter()
            .filter(|&&i| {
                i >= heavy
                    && graph.buds[i].is_none()
                    && (pts[b] - pts[a]).dot(centers[i] - pts[b]) > 0.
            })
            .max_by(|&&i, &&j| areas[i].abs().total_cmp(&areas[j].abs()))
        {
            graph.buds[i] = Some(b);
        }
    }
    // A path can start on a free corner too. Allocate remaining cells
    // only after the primary, forward-facing assignments are complete.
    let mut neighbors = vec![Vec::new(); pts.len()];
    for (b, &a) in graph.parent.iter().enumerate() {
        if a != b {
            neighbors[a].push(b);
            neighbors[b].push(a);
        }
    }
    for (b, edges) in neighbors.iter().enumerate() {
        if edges.len() != 1 || graph.flowers.contains(&Some(b)) || graph.buds.contains(&Some(b)) {
            continue;
        }
        let tangent = (pts[b] - pts[edges[0]]).normalize_or_zero();
        let score = |i: usize| tangent.dot((centers[i] - pts[b]).normalize_or_zero());
        if let Some(&i) = incident[b]
            .iter()
            .filter(|&&i| graph.flowers[i].is_none() && graph.buds[i].is_none() && score(i) > -0.2)
            .max_by(|&&i, &&j| score(i).total_cmp(&score(j)))
        {
            graph.buds[i] = Some(b);
        }
    }
    // The turn limits can leave a whole face outside the traversal.
    // Search outward from all its corners, then grow back from the first
    // existing vine reached, without changing any existing parent.
    let mut connected: Vec<_> = neighbors.iter().map(|n| !n.is_empty()).collect();
    for ids in cells {
        if ids.iter().any(|&v| connected[v]) {
            continue;
        }
        let mut toward = vec![usize::MAX; pts.len()];
        let mut queue = std::collections::VecDeque::from(ids.clone());
        for &v in ids {
            toward[v] = v;
        }
        while let Some(a) = queue.pop_front() {
            if connected[a] {
                let mut path = vec![a];
                let mut v = a;
                while toward[v] != v {
                    let next = toward[v];
                    graph.parent[next] = v;
                    graph.time[next] = graph.time[v] + pts[v].distance(pts[next]);
                    connected[next] = true;
                    path.push(next);
                    v = next;
                }
                graph.paths.push(path);
                break;
            }
            for &b in &adj[a] {
                if toward[b] == usize::MAX {
                    toward[b] = a;
                    queue.push_back(b);
                }
            }
        }
    }
    graph
}

// Same bit layout as unpack2x16snorm. Twelve petal vectors per cell still
// fit beside the spline handles in a portable 16 KiB uniform binding.
fn pack_tip(tip: Vec2) -> u32 {
    let encode = |x: f32| (x.clamp(-1., 1.) * 32767.).round() as i16 as u16 as u32;
    encode(tip.x) | (encode(tip.y) << 16)
}

impl Fit {
    fn flower(
        &mut self,
        i: usize,
        poly: &[Vec2],
        base: Vec2,
        center: Vec2,
        seed: u32,
        style: u32,
    ) -> usize {
        let mut state = seed.wrapping_add((i as u32 + 1).wrapping_mul(0x9e3779b9));
        let mut next = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state
        };
        let radial = style != 0;
        let origin = base.lerp(center, if radial { 0.90 } else { 0.30 });
        let axis = (center - base).normalize_or_zero();
        let mut tips = Vec::with_capacity(32);
        let mut longest = Vec2::ZERO;
        let samples = if radial { 12 } else { 32 };
        for j in 0..samples {
            let dir = if radial {
                let jitter = (next() as f32 / u32::MAX as f32 - 0.5) * 0.1;
                Vec2::from_angle(j as f32 * std::f32::consts::TAU / 12. + jitter).rotate(axis)
            } else {
                Vec2::from_angle((j as f32 / 31. - 0.5) * std::f32::consts::PI).rotate(axis)
            };
            let d = geometry::ray(poly, origin, dir);
            if d > longest.length() {
                longest = dir * d;
            }
            if d > base.distance(center) * if radial { 0.5 } else { 1. } {
                tips.push(dir * d);
            }
        }
        if !radial && tips.len() > 2 {
            tips.pop();
            tips.remove(0);
        }
        if tips.is_empty() && longest != Vec2::ZERO {
            tips.push(longest);
        }
        let average = tips.iter().map(|v| v.length()).sum::<f32>() / tips.len().max(1) as f32;
        for j in (1..tips.len()).rev() {
            tips.swap(j, ((next() as u64 * (j + 1) as u64) >> 32) as usize);
        }
        let count = tips.len().min(if radial { 12 } else { 8 });
        for (k, v) in tips.into_iter().take(count).enumerate() {
            let order = k as f32 / count as f32;
            let d = v.length();
            let extent = match style {
                1 => 0.5 * d + 0.3 * average,
                2 => (0.5 * d + 0.4 * average) * (1. - 0.5 * order),
                _ => d * ((if k > count / 2 { 0.7 } else { 0.9 }) - 0.1 * order),
            };
            self.petals[i * 3 + k / 4][k % 4] =
                pack_tip(v.normalize_or_zero() * extent.min(0.95 * d));
        }
        count
    }
}
/// Fit two cubic margins to the space on either side of a curved midrib.
/// Each pair gives the displacement of its two interior control points.
/// Keep a wider strip of background beside a focal flower.
fn leaf_profile(
    poly: &[Vec2],
    contour: &[Vec2],
    root: Vec2,
    center: Vec2,
    tip: Vec2,
    gap: f32,
    fullness: f32,
) -> Vec4 {
    let normal = (tip - root).normalize_or_zero().perp();
    let len = root.distance(tip);
    let c1 = root.lerp(center, 0.62);
    let c2 = center.lerp(tip, 0.14);
    let fit = |dir: Vec2| {
        let mut widths = Vec2::new(0.49, 0.39) * len * fullness;
        for step in [7, 4, 10, 2, 12, 3, 5, 6, 8, 9, 11] {
            let u = step as f32 / 14.;
            let v = 1. - u;
            let basis = Vec2::new(v, u) * (3. * u * v);
            let spine = root * v.powi(3) + c1 * basis.x + c2 * basis.y + tip * u.powi(3);
            let boundary = geometry::ray(poly, spine, dir);
            let curved = geometry::ray(contour, spine, dir);
            // A curving vine can cross the attachment. Retain a short
            // connection at the base rather than collapsing the entire blade.
            let limit = if curved > 0. && u >= 0.25 {
                boundary.min(curved)
            } else {
                boundary
            };
            let room = (limit - gap * (4. * u * v)).max(0.40 * limit);
            // Project onto the width constraint at this sample.
            let excess = (widths.dot(basis) - room).max(0.);
            widths = (widths - basis * (excess / basis.length_squared())).max(Vec2::ZERO);
            if widths.dot(basis) > room {
                widths *= room / widths.dot(basis);
            }
        }
        widths
    };
    let l = fit(normal);
    let r = fit(-normal);
    Vec4::new(l.x, l.y, r.x, r.y)
}

impl Plan {
    pub fn build(o: Ornament) -> (Self, Fit, Faces) {
        Self::build_for_aspect(o, WIDTH)
    }

    pub fn build_for_aspect(o: Ornament, width: f32) -> (Self, Fit, Faces) {
        let n = (width * o.density.clamp(2., 10.5).powi(2))
            .round()
            .clamp(8., N as f32) as usize;
        let sites = sample(o.seed, n, width);
        let mut pts: Vec<Vec2> = vec![];
        let mut adj = vec![Vec::new(); V];
        let mut cells = Vec::new();
        for &p in &sites {
            let mut ids = Vec::new();
            for v in cell(p, &sites, width) {
                let id = pts
                    .iter()
                    .position(|q| q.distance_squared(v) < 1e-10)
                    .unwrap_or_else(|| {
                        pts.push(v);
                        pts.len() - 1
                    });
                ids.push(id);
            }
            for (&a, &b) in ids.iter().zip(ids.iter().cycle().skip(1)) {
                if a != b {
                    adj[a].push(b);
                    adj[b].push(a);
                }
            }
            cells.push(ids);
        }
        geometry::relax(&mut pts, &sites, &cells, width);
        let mut fit = Fit {
            profiles: [Vec4::ZERO; N],
            handles: [Vec4::ZERO; V],
            petals: [UVec4::ZERO; N * 3],
        };
        let mut faces = Faces {
            attachments: [UVec4::ZERO; V / 4],
            bounds: [Vec4::ZERO; N],
            ranges: [UVec4::ZERO; N],
            indices: [UVec4::ZERO; V],
        };
        let mut offset = 0;
        let centers: Vec<_> = cells
            .iter()
            .map(|ids| geometry::centroid(&ids.iter().map(|&j| pts[j]).collect::<Vec<_>>()))
            .collect();
        let mut walk = walk(&pts, &adj, &cells, &centers, o.branching, width);
        let rhythm = sweep_paths(&mut pts, &cells, &mut walk, width);
        let centers: Vec<_> = cells
            .iter()
            .map(|ids| geometry::centroid(&ids.iter().map(|&j| pts[j]).collect::<Vec<_>>()))
            .collect();
        let parent = &walk.parent;
        let time = &walk.time;
        // One flag word per incoming edge: midpoint attachment, free
        // start, free end. A junction shared by several paths is never a tip.
        let mut degree = vec![0; pts.len()];
        for (i, &a) in parent.iter().enumerate() {
            if a != i {
                degree[i] += 1;
                degree[a] += 1;
            }
        }
        let bare =
            |v| degree[v] == 1 && !walk.flowers.contains(&Some(v)) && !walk.buds.contains(&Some(v));
        for (i, &a) in parent.iter().enumerate() {
            if a != i {
                faces.attachments[i / 4][i % 4] = u32::from(bare(a)) * 2 + u32::from(bare(i)) * 4;
            }
        }
        for path in &walk.paths {
            // Include flower endpoints in the tangent solve even though the
            // shader draws the short stalk inside the flower's polygon.
            let endpoint = |v| {
                walk.flowers
                    .iter()
                    .position(|&a| a == Some(v))
                    .or_else(|| walk.buds.iter().position(|&a| a == Some(v)))
                    .map(|i| centers[i])
            };
            let first = path[0];
            let head = if parent[first] == first {
                endpoint(first)
            } else {
                None
            };
            let tail = endpoint(path[path.len() - 1]);
            let knots: Vec<_> = head
                .into_iter()
                .chain(path.iter().map(|&j| pts[j]))
                .chain(tail)
                .collect();
            let curves = geometry::hobby(&knots);
            for (&j, handles) in path[1..]
                .iter()
                .zip(curves.into_iter().skip(usize::from(head.is_some())))
            {
                // Store path length above the attachment bits for stem weight.
                faces.attachments[j / 4][j % 4] |= (path.len() as u32 - 1) << 3;
                fit.handles[j] = handles;
            }
        }
        let mut plan = Plan {
            centers: [Vec4::ZERO; N],
            sites: [Vec4::ZERO; N],
            stems: [Vec4::ZERO; N],
            corners: [Vec4::ZERO; V],
            counts: Vec4::new(n as f32, pts.len() as f32, width, 0.),
        };
        for (i, &p) in pts.iter().enumerate() {
            plan.corners[i] = Vec4::new(p.x, p.y, parent[i] as f32, time[i]);
        }
        plan.counts.w = time.iter().copied().fold(0., f32::max);
        // The original polygon and the spline contour bound the free space
        // together. Use the full curve as a conservative envelope at all
        // curvature settings so the live control never triggers a new plan.
        let mut contour = Vec::new();
        let mut near_bloom = vec![false; pts.len()];
        for ids in cells.iter().take(n / 10) {
            for &j in ids {
                near_bloom[j] = true;
            }
        }
        let mut anchored = vec![false; pts.len()];
        for (i, ids) in cells.iter().enumerate() {
            let mut depth = -1.;
            let mut source = ids[0];
            let mut anchor = pts[ids[0]];
            let mut start = time[ids[0]];
            let mut tip = sites[i];
            for &a in ids {
                let b = parent[a];
                if a == b || !ids.contains(&b) {
                    continue;
                }
                for &c in ids {
                    let h = height(pts[a], pts[b], pts[c]);
                    // Prefer a long diagonal passing near the area centroid.
                    let mid = (pts[a] + pts[b]) * 0.5;
                    let h = h - 0.7 * height(mid, pts[c], centers[i]) + 0.026 * rhythm[a].abs();
                    if h > depth {
                        depth = h;
                        source = a;
                        anchor = (pts[a] + pts[b]) * 0.5;
                        start = (time[a] + time[b]) * 0.5;
                        tip = pts[c];
                    }
                }
            }
            let center = centers[i];
            let assigned = walk.flowers[i].or(walk.buds[i]).filter(|&j| degree[j] > 0);
            if assigned.is_some() || depth < 0. {
                source = assigned.unwrap_or_else(|| {
                    ids.iter()
                        .copied()
                        .find(|&j| degree[j] > 0)
                        .unwrap_or(ids[0])
                });
                anchored[source] = true;
                anchor = pts[source];
                start = time[source];
                tip = ids
                    .iter()
                    .map(|&j| pts[j])
                    .max_by(|a, b| {
                        a.distance_squared(anchor)
                            .total_cmp(&b.distance_squared(anchor))
                    })
                    .unwrap_or(center);
            }
            if assigned.is_none() && depth >= 0. {
                faces.attachments[source / 4][source % 4] |= 1;
            }
            let poly: Vec<_> = ids.iter().map(|&j| pts[j]).collect();
            let mut lo = Vec2::splat(f32::INFINITY);
            let mut hi = Vec2::splat(f32::NEG_INFINITY);
            faces.ranges[i] = UVec4::new(offset as u32, ids.len() as u32, 0, 0);
            for &j in ids {
                lo = lo.min(pts[j]);
                hi = hi.max(pts[j]);
                faces.indices[offset / 4][offset % 4] = j as u32;
                offset += 1;
            }
            faces.bounds[i] = Vec4::new(lo.x, lo.y, hi.x, hi.y);
            // Mix the three botanical presets reproducibly across cells.
            let style = match (i as u32).wrapping_mul(7).wrapping_add(o.seed) % 10 {
                0..=2 => 1,
                3..=4 => 2,
                _ => 0,
            };
            faces.ranges[i].z = fit.flower(i, &poly, anchor, center, o.seed, style) as u32;
            faces.ranges[i].w = if walk.flowers[i].is_some() {
                1
            } else if walk.buds[i].is_some() {
                2
            } else {
                0
            };
            faces.ranges[i].w |= style << 2;
            let radius = ids
                .iter()
                .zip(ids.iter().cycle().skip(1))
                .filter(|(a, b)| a != b)
                .map(|(&a, &b)| height(pts[a], pts[b], center))
                .fold(f32::INFINITY, f32::min);
            contour.clear();
            for (&a, &b) in ids.iter().zip(ids.iter().cycle().skip(1)) {
                contour.push(pts[a]);
                let (from, to) = if parent[b] == a {
                    (a, b)
                } else if parent[a] == b {
                    (b, a)
                } else {
                    continue;
                };
                let h = fit.handles[to];
                for k in 1..10 {
                    let t = if from == a { k } else { 10 - k } as f32 / 10.;
                    let v = 1. - t;
                    contour.push(
                        pts[from] * v.powi(3)
                            + 3. * t * v * (h.xy() * v + h.zw() * t)
                            + pts[to] * t.powi(3),
                    );
                }
            }
            let neighbor = ids.iter().any(|&j| near_bloom[j]);
            let gap = if neighbor { 0.0075 } else { 0.0045 };
            let fullness = if i % 5 == 0 {
                0.55
            } else if i % 3 == 0 {
                0.89
            } else {
                1.12
            };
            let retreat = if neighbor { 0.32 } else { 0.21 };
            let tangent = (pts[source] - pts[parent[source]]).normalize_or_zero();
            let beat = rhythm[source] * tangent.perp_dot((tip - anchor).normalize_or_zero());
            let end = tip.lerp(center, retreat + 0.10 * beat);
            fit.profiles[i] = leaf_profile(&poly, &contour, anchor, center, end, gap, fullness);
            plan.centers[i] = Vec4::new(center.x, center.y, gap, beat);
            plan.sites[i] = Vec4::new(sites[i].x, sites[i].y, radius, start);
            plan.stems[i] = Vec4::new(anchor.x, anchor.y, end.x, end.y);
            plan.counts.w = plan
                .counts
                .w
                .max(start + anchor.distance(end).max(anchor.distance(center)));
        }
        // A fallback leaf can claim a previously free corner. Do not curl
        // the endpoint away from any motif rooted there.
        for (i, &a) in parent.iter().enumerate() {
            let flags = &mut faces.attachments[i / 4][i % 4];
            if anchored[a] {
                *flags &= !2;
            }
            if anchored[i] {
                *flags &= !4;
            }
        }
        (plan, fit, faces)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_metrics() {
        // ornalt.dh poisson_sample compares distance / weight. We compare squares.
        let sites = [Vec2::ZERO, Vec2::new(8., 4.)];
        let p = Vec2::new(3., 4.);
        assert_eq!(clearance(p, &sites, &[2., 1.]), 6.25);
        assert_eq!(clearance(p, &sites, &[1., 1.]), 25.);
        // dist_pt_to_ln projects to the infinite line, even beyond the endpoint.
        assert_eq!(height(Vec2::ZERO, Vec2::X, p), 4.);
        assert_eq!(height(Vec2::ZERO, Vec2::ZERO, p), 0.);
        assert!((turn(Vec2::X, -Vec2::Y) + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn voronoi_partition_and_travel_times() {
        for seed in [0, 1, 42, 999, u32::MAX] {
            let o = Ornament {
                seed,
                density: 10.5,
                ..default()
            };
            let (plan, _, _) = Plan::build(o);
            let sites = sample(seed, plan.counts.x as usize, WIDTH);
            let mut area = 0.;
            for &site in &sites {
                let poly = cell(site, &sites, WIDTH);
                for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
                    assert!(a.distance_squared(site) <= clearance(a, &sites, &[1.; N]) + 1e-5);
                    area += a.perp_dot(b) * 0.5;
                }
            }
            assert!((area - WIDTH).abs() < 1e-4);
            for b in &plan.corners[..plan.counts.y as usize] {
                let a = plan.corners[b.z as usize];
                assert!((a.w + a.xy().distance(b.xy()) - b.w).abs() < 1e-5);
                if b.w == 0. {
                    assert_eq!(a.xy(), b.xy());
                }
            }
        }
    }

    #[test]
    fn resized_faces_cover_the_panel() {
        for width in [0.5, 1., 1.58, 2.4, 3.51, 6.] {
            for seed in [0, 42, 123] {
                let (plan, fit, faces) = Plan::build_for_aspect(
                    Ornament {
                        seed,
                        density: 6.,
                        ..default()
                    },
                    width,
                );
                let mut area = 0.;
                for range in &faces.ranges[..plan.counts.x as usize] {
                    let point = |k: usize| plan.corners[faces.indices[k / 4][k % 4] as usize].xy();
                    let first = range.x as usize;
                    let count = range.y as usize;
                    for i in 0..count {
                        area += point(first + i).perp_dot(point(first + (i + 1) % count)) * 0.5;
                    }
                }
                assert!((area - width).abs() < 1e-4, "{width} {seed}: {area}");
                assert!(fit.handles.iter().all(|v| v.is_finite()));
            }
        }
    }

    #[test]
    fn relaxed_faces_share_edges_and_cover_surface() {
        let (plan, fit, faces) = Plan::build(Ornament::default());
        let mut area = 0.;
        let mut moved = 0;
        for i in 0..plan.counts.x as usize {
            let range = faces.ranges[i];
            let poly: Vec<Vec2> = (range.x..range.x + range.y)
                .map(|idx| {
                    let k = idx as usize;
                    plan.corners[faces.indices[k / 4][k % 4] as usize].xy()
                })
                .collect();
            let center = geometry::centroid(&poly);
            assert!(center.distance(plan.centers[i].xy()) < 1e-6);
            if center.distance(plan.sites[i].xy()) > 1e-4 {
                moved += 1;
            }
            for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
                area += a.perp_dot(b) * 0.5;
            }
            let radial = range.w >> 2 != 0;
            let origin = plan.stems[i]
                .xy()
                .lerp(center, if radial { 0.90 } else { 0.30 });
            for j in 0..range.z as usize {
                let pair = fit.petals[i * 3 + j / 4];
                let bits = pair[j % 4];
                let ray = Vec2::new(bits as i16 as f32, (bits >> 16) as i16 as f32) / 32767.;
                if ray.length() > 0. {
                    let distance = geometry::ray(&poly, origin, ray.normalize());
                    if radial {
                        assert!(ray.length() <= distance + 0.0005);
                        continue;
                    }
                    let scale = if j > range.z as usize / 2 { 0.7 } else { 0.9 };
                    assert!(
                        (distance * (scale - 0.1 * j as f32 / range.z as f32) - ray.length()).abs()
                            < 0.001
                    );
                }
            }
        }
        assert!(moved > 60);
        assert!((area - WIDTH).abs() < 1e-4);
        assert!(fit.handles.iter().all(|v| v.is_finite()));
    }
    #[test]
    fn sweep_crosses_the_axis_and_keeps_fork_timing() {
        let mut points: Vec<_> = (0..9)
            .map(|i| Vec2::new(0.1 + 0.1 * i as f32, 0.5))
            .collect();
        points.push(Vec2::new(0.3, 0.85));
        let mut graph = Walk {
            parent: vec![0, 0, 1, 2, 3, 4, 5, 6, 7, 2],
            time: vec![0.; 10],
            paths: vec![(0..9).collect(), vec![2, 9]],
            flowers: vec![],
            buds: vec![],
        };
        let before = points.clone();
        let rhythm = sweep_paths(&mut points, &[], &mut graph, WIDTH);
        assert_eq!(points[0], before[0]);
        assert_eq!(points[8], before[8]);
        assert!(points[2].y > 0.54 && points[6].y < 0.46);
        assert!(rhythm[2] * rhythm[6] < 0.);
        assert_eq!(graph.time[9], graph.time[2] + points[2].distance(points[9]));
    }

    #[test]
    fn direction_sample() {
        let mut vertical = 0.;
        let mut total = 0.;
        let mut net_y = 0.;
        let mut net_x = 0.;
        for seed in 35..=49 {
            let (plan, _, _) = Plan::build(Ornament {
                seed,
                density: 10.5,
                ..default()
            });
            for v in &plan.corners[..plan.counts.y as usize] {
                let delta = v.xy() - plan.corners[v.z as usize].xy();
                let len = delta.length();
                if len > 0. {
                    vertical += delta.y * delta.y / len;
                    net_y += delta.y;
                    net_x += delta.x;
                    total += len;
                }
            }
        }
        assert!((0.45..0.55).contains(&(vertical / total)));
        assert!(net_y.abs() / total < 0.2 && net_x.abs() / total < 0.2);
        println!(
            "vertical energy {}, signed vertical {}, signed horizontal {}",
            vertical / total,
            net_y / total,
            net_x / total
        );
    }

    #[test]
    fn shuffled_petals_are_stable_and_layered() {
        let (_, mut fit, _) = Plan::build(Ornament::default());
        let poly = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
        let mut draw = |seed| {
            let n = fit.flower(0, &poly, Vec2::new(0.2, 0.5), Vec2::splat(0.5), seed, 0);
            assert_eq!(n, 8);
            fit.petals[..3].to_vec()
        };
        assert_eq!(draw(42), draw(42));
        assert_ne!(draw(42), draw(43));
    }

    #[test]
    fn motif_roots_have_a_fixed_corner_or_midpoint_bridge() {
        for seed in [0, 1, 42, 99, 999, u32::MAX] {
            for density in [2.0, 4.0, 8.0, 10.5] {
                let (plan, _, faces) = Plan::build(Ornament {
                    seed,
                    density,
                    ..default()
                });
                let corners = &plan.corners[..plan.counts.y as usize];
                for stem in &plan.stems[..plan.counts.x as usize] {
                    assert!(
                        corners.iter().enumerate().any(|(i, v)| {
                            let parent = v.z as usize;
                            let flags = faces.attachments[i / 4][i % 4];
                            let a = corners[parent].xy();
                            let b = v.xy();
                            parent != i
                                && ((a == stem.xy() && flags & 2 == 0)
                                    || (b == stem.xy() && flags & 4 == 0)
                                    || ((a + b) * 0.5 == stem.xy() && flags & 1 != 0))
                        }),
                        "unattached root at {:?}, seed {seed}",
                        stem.xy()
                    );
                }
            }
        }
    }

    #[test]
    fn terminal_edges_have_a_motif_or_taper() {
        for seed in [1, 42, 99] {
            let (plan, _, faces) = Plan::build(Ornament {
                seed,
                density: 10.5,
                ..default()
            });
            let corners = &plan.corners[..plan.counts.y as usize];
            let mut degree = [0; V];
            for (i, v) in corners.iter().enumerate() {
                let parent = v.z as usize;
                if parent != i {
                    degree[i] += 1;
                    degree[parent] += 1;
                }
            }
            let mut tips = 0;
            for (i, v) in corners.iter().enumerate() {
                let parent = v.z as usize;
                if parent == i {
                    continue;
                }
                let flags = faces.attachments[i / 4][i % 4];
                for (k, bit) in [(parent, 2), (i, 4)] {
                    if degree[k] == 1 {
                        tips += 1;
                        let assigned = (0..plan.counts.x as usize)
                            .any(|j| plan.stems[j].xy() == corners[k].xy());
                        assert_eq!(flags & bit != 0, !assigned);
                    } else {
                        assert_eq!(flags & bit, 0);
                    }
                }
            }
            assert!(tips > 0);
        }
    }

    #[test]
    fn radial_styles_fit_twelve_petals_in_a_regular_cell() {
        let (_, mut fit, _) = Plan::build(Ornament::default());
        let poly = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
        for style in [1, 2] {
            assert_eq!(
                fit.flower(0, &poly, Vec2::new(0., 0.5), Vec2::splat(0.5), 42, style),
                12
            );
            assert!(
                fit.petals[..3]
                    .iter()
                    .all(|quad| quad.to_array().iter().all(|&tip| tip != 0))
            );
        }
    }

    #[test]
    fn leaf_margins_respond_independently_to_a_neighboring_vine() {
        let cell = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
        let contour = [
            Vec2::ZERO,
            Vec2::X,
            Vec2::ONE,
            Vec2::new(0.65, 0.65),
            Vec2::new(0.35, 0.65),
            Vec2::Y,
        ];
        let fit = |boundary: &[Vec2], gap| {
            leaf_profile(
                &cell,
                boundary,
                Vec2::new(0., 0.5),
                Vec2::splat(0.5),
                Vec2::new(0.95, 0.5),
                gap,
                1.,
            )
        };
        let free = fit(&cell, 0.03);
        let fitted = fit(&contour, 0.03);
        assert_eq!(free.xy(), free.zw());
        assert_eq!(free.zw(), fitted.zw());
        assert!(fitted.xy().length() < free.xy().length());
        assert!(fitted.xy().element_sum() * 0.375 <= 0.12 + 1e-6);
        assert!(fit(&contour, 0.06).xy().length() < fitted.xy().length());
    }

    #[test]
    fn focal_sites_have_larger_cells_and_clear_the_frame() {
        for seed in [1, 42, 999] {
            let (plan, fit, faces) = Plan::build(Ornament {
                seed,
                density: 10.5,
                ..default()
            });
            let n = plan.counts.x as usize;
            let mut sizes = Vec::new();
            for i in 0..n {
                let bounds = faces.bounds[i];
                sizes.push((bounds.zw() - bounds.xy()).element_product());
                assert!(fit.profiles[i].is_finite() && fit.profiles[i].min_element() >= 0.);
            }
            let count = n / 40;
            let focal = sizes[..count].iter().sum::<f32>() / count as f32;
            sizes.sort_by(f32::total_cmp);
            assert!(focal > 2. * sizes[n / 2]);
            for site in &plan.sites[..count] {
                assert!(
                    site.xy().min_element() > 0.15
                        && (Vec2::new(WIDTH, 1.) - site.xy()).min_element() > 0.15
                );
            }
        }
    }
}
