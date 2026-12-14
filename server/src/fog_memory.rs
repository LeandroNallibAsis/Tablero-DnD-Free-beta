use std::f64::consts::{FRAC_PI_2, PI};

use crate::auth::SessionIdentity;
use crate::protocol::{DrawPoint, FogMemoryShape, Wall};
use crate::validation::{
    MAX_FOG_MEMORY_POLYGON_VERTICES, MAX_FOG_MEMORY_SHAPES, segments_intersect,
    validate_fog_memory_shape,
};
use crate::visibility::{
    SceneVisibilitySnapshot, is_token_owned_by, is_token_visible_to_players, is_valid_point,
    normalize_angle_rad, wall_blocks_vision,
};

const QUANT_STEP: f64 = 0.5;
const DEDUP_DIST_EPS: f64 = 1e-3;
const COLLINEAR_ORIENT_EPS: f64 = 1e-6;
const COLLINEAR_DIST_EPS: f64 = 1e-6;
const SHAPE_MATCH_EPS: f64 = 1.0;
const WALL_INWARD_EPS: f64 = 0.05;
const MIN_POLYGON_AREA: f64 = 1e-3;
const MAX_CONSERVATIVE_PRUNE_INPUT: usize = 1_500;

fn quantize_coord(v: f64) -> f64 {
    let q = (v / QUANT_STEP).round() * QUANT_STEP;
    if q == -0.0 { 0.0 } else { q }
}

fn orient2d_pts(a: &DrawPoint, b: &DrawPoint, c: &DrawPoint) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn point_to_segment_distance(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let vx = bx - ax;
    let vy = by - ay;
    let len_sq = vx * vx + vy * vy;
    if len_sq <= 1e-12 {
        return (px - ax).hypot(py - ay);
    }
    let t = (((px - ax) * vx + (py - ay) * vy) / len_sq).clamp(0.0, 1.0);
    let proj_x = ax + vx * t;
    let proj_y = ay + vy * t;
    (px - proj_x).hypot(py - proj_y)
}

/// Recorta el segmento `[(x1, y1), (x2, y2)]` al círculo centrado en `(ox, oy)` con radio `radius`.
/// Devuelve `None` si el segmento completo permanece fuera del círculo.
pub fn clip_segment_to_circle(
    ox: f64,
    oy: f64,
    radius: f64,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
) -> Option<(DrawPoint, DrawPoint)> {
    if !is_valid_point(ox, oy)
        || !radius.is_finite()
        || radius < 0.0
        || !is_valid_point(x1, y1)
        || !is_valid_point(x2, y2)
    {
        return None;
    }
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = dx.hypot(dy);
    if len <= 1e-12 {
        if (x1 - ox).hypot(y1 - oy) <= radius + 1e-9 {
            return Some((DrawPoint { x: x1, y: y1 }, DrawPoint { x: x2, y: y2 }));
        }
        return None;
    }

    let ux = dx / len;
    let uy = dy / len;
    let fx = x1 - ox;
    let fy = y1 - oy;
    let proj = -(fx * ux + fy * uy);
    let cx = fx + proj * ux;
    let cy = fy + proj * uy;
    let perp_sq = cx * cx + cy * cy;
    let r_sq = radius * radius;
    if perp_sq > r_sq + 1e-9 {
        return None;
    }

    let half_chord = (r_sq - perp_sq).max(0.0).sqrt();
    let s_min = (proj - half_chord).max(0.0);
    let s_max = (proj + half_chord).min(len);
    if s_min > s_max + 1e-9 {
        return None;
    }

    let s_start = s_min.min(len);
    let s_end = s_max.max(s_start).min(len);
    Some((
        DrawPoint {
            x: x1 + ux * s_start,
            y: y1 + uy * s_start,
        },
        DrawPoint {
            x: x1 + ux * s_end,
            y: y1 + uy * s_end,
        },
    ))
}

/// Intersección rayo `(ox, oy) + t * (dx, dy)` (`t >= 0`) contra segmento `[(x1, y1), (x2, y2)]`.
pub fn ray_segment_intersection(
    ox: f64,
    oy: f64,
    dx: f64,
    dy: f64,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
) -> Option<f64> {
    ray_segment_intersection_with_u_eps(ox, oy, dx, dy, x1, y1, x2, y2, 0.0)
}

fn ray_segment_intersection_with_u_eps(
    ox: f64,
    oy: f64,
    dx: f64,
    dy: f64,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    u_eps: f64,
) -> Option<f64> {
    if !is_valid_point(ox, oy)
        || !is_valid_point(dx, dy)
        || !is_valid_point(x1, y1)
        || !is_valid_point(x2, y2)
    {
        return None;
    }
    let sx = x2 - x1;
    let sy = y2 - y1;
    let denom = dx * sy - dy * sx;
    if denom.abs() <= 1e-9 {
        return None;
    }
    let qpx = x1 - ox;
    let qpy = y1 - oy;
    let t = (qpx * sy - qpy * sx) / denom;
    let u = (qpx * dy - qpy * dx) / denom;
    if t.is_finite() && u.is_finite() && t >= 0.0 && (-u_eps..=1.0 + u_eps).contains(&u) {
        Some(t)
    } else {
        None
    }
}

/// Área con signo del polígono (positiva en sentido antihorario en coordenadas estándar).
pub fn polygon_signed_area(points: &[DrawPoint]) -> f64 {
    if points.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    let n = points.len();
    for i in 0..n {
        let a = &points[i];
        let b = &points[(i + 1) % n];
        if !is_valid_point(a.x, a.y) || !is_valid_point(b.x, b.y) {
            return f64::NAN;
        }
        sum += a.x * b.y - b.x * a.y;
    }
    0.5 * sum
}

/// Comprueba si un polígono tiene autointersecciones entre aristas no adyacentes o solapamiento degenerado.
pub fn polygon_has_self_intersection(points: &[DrawPoint]) -> bool {
    let n = points.len();
    if n < 3 {
        return true;
    }
    for i in 0..n {
        let a = &points[i];
        let b = &points[(i + 1) % n];
        if !is_valid_point(a.x, a.y) || !is_valid_point(b.x, b.y) {
            return true;
        }
        if (b.x - a.x).hypot(b.y - a.y) <= 1e-9 {
            return true;
        }
    }
    for i in 0..n {
        let a = &points[i];
        let b = &points[(i + 1) % n];
        let a_min_x = a.x.min(b.x);
        let a_max_x = a.x.max(b.x);
        let a_min_y = a.y.min(b.y);
        let a_max_y = a.y.max(b.y);
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let c = &points[j];
            let d = &points[(j + 1) % n];
            if a_max_x + 1e-6 < c.x.min(d.x)
                || c.x.max(d.x) + 1e-6 < a_min_x
                || a_max_y + 1e-6 < c.y.min(d.y)
                || c.y.max(d.y) + 1e-6 < a_min_y
            {
                continue;
            }
            if segments_intersect(a.x, a.y, b.x, b.y, c.x, c.y, d.x, d.y) {
                return true;
            }
        }
    }
    false
}

fn point_in_or_on_triangle(p: &DrawPoint, a: &DrawPoint, b: &DrawPoint, c: &DrawPoint) -> bool {
    let min_x = a.x.min(b.x).min(c.x) - 1e-6;
    let max_x = a.x.max(b.x).max(c.x) + 1e-6;
    let min_y = a.y.min(b.y).min(c.y) - 1e-6;
    let max_y = a.y.max(b.y).max(c.y) + 1e-6;
    if p.x < min_x || p.x > max_x || p.y < min_y || p.y > max_y {
        return false;
    }
    if point_to_segment_distance(p.x, p.y, a.x, a.y, b.x, b.y) <= 1e-6
        || point_to_segment_distance(p.x, p.y, b.x, b.y, c.x, c.y) <= 1e-6
        || point_to_segment_distance(p.x, p.y, c.x, c.y, a.x, a.y) <= 1e-6
    {
        return true;
    }
    let o1 = orient2d_pts(a, b, p);
    let o2 = orient2d_pts(b, c, p);
    let o3 = orient2d_pts(c, a, p);
    let has_neg = o1 < -1e-9 || o2 < -1e-9 || o3 < -1e-9;
    let has_pos = o1 > 1e-9 || o2 > 1e-9 || o3 > 1e-9;
    !(has_neg && has_pos)
}

/// Verifica si el vértice `idx` forma una oreja convexa segura cuya eliminación reduce el polígono
/// a un subconjunto estricto sin eliminar concavidades ni introducir autointersecciones.
fn is_valid_convex_ear(points: &[DrawPoint], idx: usize, orientation: f64) -> Option<f64> {
    let n = points.len();
    if n <= 3 {
        return None;
    }
    let prev_idx = (idx + n - 1) % n;
    let next_idx = (idx + 1) % n;
    let prev = &points[prev_idx];
    let curr = &points[idx];
    let next = &points[next_idx];

    let cross = orient2d_pts(prev, curr, next) * orientation;
    // Nunca eliminar vértices cóncavos.
    if cross < -1e-9 {
        return None;
    }
    if (next.x - prev.x).hypot(next.y - prev.y) <= 1e-6 {
        return None;
    }

    if cross > 1e-9 {
        for (k, pt) in points.iter().enumerate() {
            if k == prev_idx || k == idx || k == next_idx {
                continue;
            }
            if point_in_or_on_triangle(pt, prev, curr, next) {
                return None;
            }
        }
    }

    let c_min_x = prev.x.min(next.x);
    let c_max_x = prev.x.max(next.x);
    let c_min_y = prev.y.min(next.y);
    let c_max_y = prev.y.max(next.y);
    for e_idx in 0..n {
        let e_next = (e_idx + 1) % n;
        if e_idx == prev_idx
            || e_next == prev_idx
            || e_idx == idx
            || e_next == idx
            || e_idx == next_idx
            || e_next == next_idx
        {
            continue;
        }
        let e1 = &points[e_idx];
        let e2 = &points[e_next];
        if c_max_x + 1e-6 < e1.x.min(e2.x)
            || e1.x.max(e2.x) + 1e-6 < c_min_x
            || c_max_y + 1e-6 < e1.y.min(e2.y)
            || e1.y.max(e2.y) + 1e-6 < c_min_y
        {
            continue;
        }
        if segments_intersect(prev.x, prev.y, next.x, next.y, e1.x, e1.y, e2.x, e2.y) {
            return None;
        }
    }

    Some(0.5 * cross.max(0.0))
}

fn polygon_crosses_any_wall(points: &[DrawPoint], walls: &[&Wall], ox: f64, oy: f64) -> bool {
    let n = points.len();
    if n < 3 {
        return true;
    }
    for w in walls {
        if point_to_segment_distance(ox, oy, w.x1, w.y1, w.x2, w.y2) <= 0.02 {
            continue;
        }
        let w_min_x = w.x1.min(w.x2);
        let w_max_x = w.x1.max(w.x2);
        let w_min_y = w.y1.min(w.y2);
        let w_max_y = w.y1.max(w.y2);
        for i in 0..n {
            let a = &points[i];
            let b = &points[(i + 1) % n];
            if a.x.max(b.x) + 1e-6 < w_min_x
                || w_max_x + 1e-6 < a.x.min(b.x)
                || a.y.max(b.y) + 1e-6 < w_min_y
                || w_max_y + 1e-6 < a.y.min(b.y)
            {
                continue;
            }
            if segments_intersect(a.x, a.y, b.x, b.y, w.x1, w.y1, w.x2, w.y2) {
                return true;
            }
        }
    }
    false
}

/// Simplifica un polígono de forma conservadora (subconjunto estricto del polígono original)
/// hasta respetar `MAX_FOG_MEMORY_POLYGON_VERTICES`, o falla cerrado (`Vec::new()`) si no puede
/// garantizar ausencia de autointersecciones y conservación de oclusiones.
pub fn simplify_polygon_points(raw_points: Vec<DrawPoint>) -> Vec<DrawPoint> {
    let mut deduped: Vec<DrawPoint> = Vec::with_capacity(raw_points.len());
    for raw in raw_points {
        if !is_valid_point(raw.x, raw.y) {
            return Vec::new();
        }
        if let Some(prev) = deduped.last()
            && (raw.x - prev.x).hypot(raw.y - prev.y) < DEDUP_DIST_EPS
        {
            continue;
        }
        deduped.push(raw);
    }

    while deduped.len() > 2 {
        let first = &deduped[0];
        let last = &deduped[deduped.len() - 1];
        if (last.x - first.x).hypot(last.y - first.y) < DEDUP_DIST_EPS {
            deduped.pop();
        } else {
            break;
        }
    }

    if deduped.len() < 3 {
        return Vec::new();
    }

    // Fase 1: eliminar únicamente vértices estrictamente colineales sobre [prev, next] (área invariante).
    let mut pts: Vec<DrawPoint> = Vec::with_capacity(deduped.len());
    let n = deduped.len();
    for i in 0..n {
        let prev = pts.last().unwrap_or(&deduped[(i + n - 1) % n]);
        let curr = &deduped[i];
        let next = &deduped[(i + 1) % n];
        let same_dir =
            (curr.x - prev.x) * (next.x - curr.x) + (curr.y - prev.y) * (next.y - curr.y) > 0.0;
        let strictly_collinear = same_dir
            && orient2d_pts(prev, curr, next).abs() <= COLLINEAR_ORIENT_EPS
            && point_to_segment_distance(curr.x, curr.y, prev.x, prev.y, next.x, next.y)
                <= COLLINEAR_DIST_EPS;
        if !strictly_collinear {
            pts.push(curr.clone());
        }
    }

    // También comprobar posible colinealidad en el vértice de cierre (último/primero).
    if pts.len() > 3 {
        let last = pts.len() - 1;
        let prev = &pts[last - 1];
        let curr = &pts[last];
        let next = &pts[0];
        let same_dir =
            (curr.x - prev.x) * (next.x - curr.x) + (curr.y - prev.y) * (next.y - curr.y) > 0.0;
        if same_dir
            && orient2d_pts(prev, curr, next).abs() <= COLLINEAR_ORIENT_EPS
            && point_to_segment_distance(curr.x, curr.y, prev.x, prev.y, next.x, next.y)
                <= COLLINEAR_DIST_EPS
        {
            pts.pop();
        }
    }
    if pts.len() > 3 {
        let prev = &pts[pts.len() - 1];
        let curr = &pts[0];
        let next = &pts[1];
        let same_dir =
            (curr.x - prev.x) * (next.x - curr.x) + (curr.y - prev.y) * (next.y - curr.y) > 0.0;
        if same_dir
            && orient2d_pts(prev, curr, next).abs() <= COLLINEAR_ORIENT_EPS
            && point_to_segment_distance(curr.x, curr.y, prev.x, prev.y, next.x, next.y)
                <= COLLINEAR_DIST_EPS
        {
            pts.remove(0);
        }
    }

    if pts.len() < 3 || pts.len() > MAX_CONSERVATIVE_PRUNE_INPUT {
        return Vec::new();
    }

    let signed_area = polygon_signed_area(&pts);
    if !signed_area.is_finite() || signed_area.abs() <= MIN_POLYGON_AREA {
        return Vec::new();
    }
    if polygon_has_self_intersection(&pts) {
        return Vec::new();
    }

    let orientation = if signed_area >= 0.0 { 1.0 } else { -1.0 };

    // Fase 2: recorte conservador por orejas convexas de mínima área hasta <= 256 vértices.
    if pts.len() > MAX_FOG_MEMORY_POLYGON_VERTICES {
        let mut ear_cache: Vec<Option<f64>> = (0..pts.len())
            .map(|i| is_valid_convex_ear(&pts, i, orientation))
            .collect();

        while pts.len() > MAX_FOG_MEMORY_POLYGON_VERTICES {
            let mut best: Option<(usize, f64)> = None;
            for (i, area_opt) in ear_cache.iter().enumerate() {
                if let Some(area) = *area_opt
                    && best.is_none_or(|(_, best_area)| area < best_area)
                {
                    best = Some((i, area));
                }
            }

            let Some((best_idx, _)) = best else {
                // Rescan completo antes de fallar cerrado, por si un borrado previo liberó una oreja.
                ear_cache = (0..pts.len())
                    .map(|i| is_valid_convex_ear(&pts, i, orientation))
                    .collect();
                let mut fallback_best: Option<(usize, f64)> = None;
                for (i, area_opt) in ear_cache.iter().enumerate() {
                    if let Some(area) = *area_opt
                        && fallback_best.is_none_or(|(_, best_area)| area < best_area)
                    {
                        fallback_best = Some((i, area));
                    }
                }
                let Some((fb_idx, _)) = fallback_best else {
                    return Vec::new();
                };
                if is_valid_convex_ear(&pts, fb_idx, orientation).is_none() {
                    return Vec::new();
                }
                pts.remove(fb_idx);
                ear_cache = (0..pts.len())
                    .map(|i| is_valid_convex_ear(&pts, i, orientation))
                    .collect();
                continue;
            };

            let len_before = pts.len();
            let prev_before = (best_idx + len_before - 1) % len_before;
            let next_before = (best_idx + 1) % len_before;
            let tri_min_x = pts[prev_before]
                .x
                .min(pts[best_idx].x)
                .min(pts[next_before].x);
            let tri_max_x = pts[prev_before]
                .x
                .max(pts[best_idx].x)
                .max(pts[next_before].x);
            let tri_min_y = pts[prev_before]
                .y
                .min(pts[best_idx].y)
                .min(pts[next_before].y);
            let tri_max_y = pts[prev_before]
                .y
                .max(pts[best_idx].y)
                .max(pts[next_before].y);

            // Revalidar justo antes de eliminar para invariante estricto.
            let Some(_) = is_valid_convex_ear(&pts, best_idx, orientation) else {
                ear_cache[best_idx] = None;
                continue;
            };

            pts.remove(best_idx);
            ear_cache.remove(best_idx);

            let new_len = pts.len();
            if new_len < 3 {
                return Vec::new();
            }
            let prev_after = (best_idx + new_len - 1) % new_len;
            let next_after = best_idx % new_len;
            ear_cache[prev_after] = is_valid_convex_ear(&pts, prev_after, orientation);
            ear_cache[next_after] = is_valid_convex_ear(&pts, next_after, orientation);

            for i in 0..new_len {
                if i == prev_after || i == next_after {
                    continue;
                }
                let ip = (i + new_len - 1) % new_len;
                let inx = (i + 1) % new_len;
                let e_min_x = pts[ip].x.min(pts[i].x).min(pts[inx].x);
                let e_max_x = pts[ip].x.max(pts[i].x).max(pts[inx].x);
                let e_min_y = pts[ip].y.min(pts[i].y).min(pts[inx].y);
                let e_max_y = pts[ip].y.max(pts[i].y).max(pts[inx].y);
                let overlaps = !(e_max_x + 1e-6 < tri_min_x
                    || tri_max_x + 1e-6 < e_min_x
                    || e_max_y + 1e-6 < tri_min_y
                    || tri_max_y + 1e-6 < e_min_y);
                if overlaps || ear_cache[i].is_none() {
                    ear_cache[i] = is_valid_convex_ear(&pts, i, orientation);
                }
            }
        }
    }

    // Fase 3: verificación final fail-closed.
    if pts.len() < 3 || pts.len() > MAX_FOG_MEMORY_POLYGON_VERTICES {
        return Vec::new();
    }
    let final_area = polygon_signed_area(&pts);
    if !final_area.is_finite() || final_area.abs() <= MIN_POLYGON_AREA {
        return Vec::new();
    }
    if polygon_has_self_intersection(&pts) {
        return Vec::new();
    }
    let shape = FogMemoryShape::Polygon {
        points: pts.clone(),
    };
    if validate_fog_memory_shape(&shape).is_err() {
        return Vec::new();
    }
    pts
}

/// Calcula el polígono autoritativo de visibilidad 2D desde `(ox, oy)` recortado por muros bloqueantes.
/// Sigue la convención del tablero (`rotation_deg = 0°` apunta hacia `-Y`). Fail-closed ante entradas inválidas.
pub fn compute_visibility_polygon(
    ox: f64,
    oy: f64,
    max_dist: f64,
    walls: &[Wall],
    rotation_deg: f64,
    vision_angle_deg: f64,
) -> Vec<DrawPoint> {
    if !is_valid_point(ox, oy)
        || !max_dist.is_finite()
        || max_dist <= 0.0
        || !rotation_deg.is_finite()
        || !vision_angle_deg.is_finite()
        || vision_angle_deg <= 0.0
    {
        return Vec::new();
    }

    let is_cone = vision_angle_deg < 359.0;
    let center_rad = normalize_angle_rad(-FRAC_PI_2 + rotation_deg.to_radians());
    let half_arc = (vision_angle_deg.clamp(15.0, 359.0) * 0.5).to_radians();
    let clip_radius = max_dist + 1e-3;

    let mut active_walls: Vec<&Wall> = Vec::new();
    let mut angles: Vec<f64> = Vec::new();

    if is_cone {
        let steps = 28usize;
        angles.reserve(steps + 1 + walls.len().min(128) * 6);
        for i in 0..=steps {
            let rel = -half_arc + (i as f64 / steps as f64) * (half_arc * 2.0);
            angles.push(rel);
        }
        let left_abs = center_rad - half_arc;
        let right_abs = center_rad + half_arc;
        let left_dx = left_abs.cos();
        let left_dy = left_abs.sin();
        let right_dx = right_abs.cos();
        let right_dy = right_abs.sin();

        for wall in walls {
            if !wall_blocks_vision(wall) {
                continue;
            }
            if !is_valid_point(wall.x1, wall.y1) || !is_valid_point(wall.x2, wall.y2) {
                return Vec::new();
            }
            let Some((pa, pb)) =
                clip_segment_to_circle(ox, oy, clip_radius, wall.x1, wall.y1, wall.x2, wall.y2)
            else {
                continue;
            };

            let rel_a = normalize_angle_rad((pa.y - oy).atan2(pa.x - ox) - center_rad);
            let rel_b = normalize_angle_rad((pb.y - oy).atan2(pb.x - ox) - center_rad);
            let a_in = rel_a.abs() <= half_arc + 1e-6;
            let b_in = rel_b.abs() <= half_arc + 1e-6;
            let on_origin = point_to_segment_distance(ox, oy, pa.x, pa.y, pb.x, pb.y) <= 1e-6;
            let hit_left =
                ray_segment_intersection(ox, oy, left_dx, left_dy, pa.x, pa.y, pb.x, pb.y)
                    .is_some_and(|t| t <= clip_radius);
            let hit_right =
                ray_segment_intersection(ox, oy, right_dx, right_dy, pa.x, pa.y, pb.x, pb.y)
                    .is_some_and(|t| t <= clip_radius);

            if !(a_in || b_in || on_origin || hit_left || hit_right) {
                continue;
            }

            active_walls.push(wall);
            for (in_cone, rel) in [(a_in, rel_a), (b_in, rel_b)] {
                if in_cone {
                    angles.push((rel - 0.0005).clamp(-half_arc, half_arc));
                    angles.push(rel.clamp(-half_arc, half_arc));
                    angles.push((rel + 0.0005).clamp(-half_arc, half_arc));
                }
            }
        }
    } else {
        let steps = 48usize;
        angles.reserve(steps + walls.len().min(128) * 6);
        for i in 0..steps {
            angles.push((i as f64 / steps as f64) * 2.0 * PI - PI);
        }

        for wall in walls {
            if !wall_blocks_vision(wall) {
                continue;
            }
            if !is_valid_point(wall.x1, wall.y1) || !is_valid_point(wall.x2, wall.y2) {
                return Vec::new();
            }
            let Some((pa, pb)) =
                clip_segment_to_circle(ox, oy, clip_radius, wall.x1, wall.y1, wall.x2, wall.y2)
            else {
                continue;
            };

            active_walls.push(wall);
            for pt in [pa, pb] {
                if (pt.x - ox).hypot(pt.y - oy) <= 1e-6 {
                    continue;
                }
                let a = (pt.y - oy).atan2(pt.x - ox);
                angles.push(normalize_angle_rad(a - 0.0005));
                angles.push(normalize_angle_rad(a));
                angles.push(normalize_angle_rad(a + 0.0005));
            }
        }
    }

    angles.sort_by(|a, b| a.total_cmp(b));
    let mut unique_angles: Vec<f64> = Vec::with_capacity(angles.len());
    for a in angles {
        if unique_angles
            .last()
            .is_none_or(|prev| (a - *prev).abs() >= 1e-7)
        {
            unique_angles.push(a);
        }
    }

    let mut raw_points: Vec<DrawPoint> = Vec::with_capacity(unique_angles.len() + 1);
    if is_cone {
        raw_points.push(DrawPoint { x: ox, y: oy });
    }

    for angle in unique_angles {
        let abs_angle = if is_cone { center_rad + angle } else { angle };
        let dx = abs_angle.cos();
        let dy = abs_angle.sin();
        let mut closest_t = max_dist;
        let mut hit_wall = false;
        for w in &active_walls {
            if let Some(t) =
                ray_segment_intersection_with_u_eps(ox, oy, dx, dy, w.x1, w.y1, w.x2, w.y2, 1e-9)
                && t < closest_t
            {
                closest_t = t;
                hit_wall = true;
            }
        }
        let effective_t = if hit_wall {
            (closest_t - WALL_INWARD_EPS).max(0.0)
        } else {
            closest_t
        };
        raw_points.push(DrawPoint {
            x: ox + dx * effective_t,
            y: oy + dy * effective_t,
        });
    }

    let simplified = simplify_polygon_points(raw_points);
    if simplified.is_empty() {
        return Vec::new();
    }

    if simplified
        .iter()
        .any(|pt| (pt.x - ox).hypot(pt.y - oy) > max_dist + 1e-2)
    {
        return Vec::new();
    }
    if polygon_crosses_any_wall(&simplified, &active_walls, ox, oy) {
        return Vec::new();
    }

    simplified
}

/// Calcula las formas geométricas activas de memoria explorada para `identity` desde sus propios tokens observadores.
/// Nunca incluye zonas `fog_reveals` del DM, tokens de otros jugadores ni la capa `gm`.
pub fn compute_player_active_memory_shapes(
    snapshot: &SceneVisibilitySnapshot,
    identity: &SessionIdentity,
) -> Vec<FogMemoryShape> {
    if identity.role.is_dm() || !snapshot.fog_enabled || !snapshot.fog_explorer {
        return Vec::new();
    }

    let mut observers: Vec<&_> = snapshot
        .tokens
        .values()
        .filter(|t| {
            is_token_visible_to_players(t, &snapshot.layers_state) && is_token_owned_by(t, identity)
        })
        .collect();
    observers.sort_by(|a, b| a.id.cmp(&b.id));

    let mut shapes = Vec::with_capacity(observers.len());
    for obs in observers {
        if !obs.vision_range.is_finite() || obs.vision_range <= 0.0 {
            continue;
        }
        let points = compute_visibility_polygon(
            obs.x,
            obs.y,
            obs.vision_range,
            &snapshot.walls,
            obs.rotation,
            obs.vision_angle,
        );
        if points.len() >= 3 {
            let shape = FogMemoryShape::Polygon { points };
            if validate_fog_memory_shape(&shape).is_ok() {
                shapes.push(shape);
            }
        }
    }
    shapes
}

fn normalize_shape(shape: &FogMemoryShape) -> Option<FogMemoryShape> {
    if validate_fog_memory_shape(shape).is_err() {
        return None;
    }
    match shape {
        FogMemoryShape::Circle { x, y, r } => Some(FogMemoryShape::Circle {
            x: quantize_coord(*x),
            y: quantize_coord(*y),
            r: quantize_coord(*r).max(1.0),
        }),
        FogMemoryShape::Polygon { points } => {
            let simplified = simplify_polygon_points(points.clone());
            if simplified.len() < 3 {
                None
            } else {
                Some(FogMemoryShape::Polygon { points: simplified })
            }
        }
    }
}

fn is_shape_covered_by_existing(candidate: &FogMemoryShape, existing: &[FogMemoryShape]) -> bool {
    match candidate {
        FogMemoryShape::Circle { x, y, r } => existing.iter().any(|ex| match ex {
            FogMemoryShape::Circle {
                x: ex_x,
                y: ex_y,
                r: ex_r,
            } => (x - ex_x).hypot(y - ex_y) + r <= ex_r + SHAPE_MATCH_EPS,
            FogMemoryShape::Polygon { .. } => false,
        }),
        FogMemoryShape::Polygon { points } => existing.iter().any(|ex| match ex {
            FogMemoryShape::Circle {
                x: ex_x,
                y: ex_y,
                r: ex_r,
            } => points
                .iter()
                .all(|pt| (pt.x - ex_x).hypot(pt.y - ex_y) <= ex_r + SHAPE_MATCH_EPS),
            FogMemoryShape::Polygon { points: ex_pts } => {
                ex_pts.len() == points.len()
                    && ex_pts.iter().zip(points.iter()).all(|(a, b)| {
                        (a.x - b.x).abs() <= SHAPE_MATCH_EPS && (a.y - b.y).abs() <= SHAPE_MATCH_EPS
                    })
            }
        }),
    }
}

/// Fusiona `candidates` en `existing` evitando duplicados equivalentes y respetando `MAX_FOG_MEMORY_SHAPES`.
/// Devuelve únicamente las formas nuevas añadidas para sincronización incremental.
pub fn merge_fog_memory_shapes(
    existing: &mut Vec<FogMemoryShape>,
    candidates: &[FogMemoryShape],
) -> Vec<FogMemoryShape> {
    if existing.len() >= MAX_FOG_MEMORY_SHAPES {
        return Vec::new();
    }
    let mut added = Vec::new();
    for raw in candidates {
        if existing.len() >= MAX_FOG_MEMORY_SHAPES {
            break;
        }
        let Some(candidate) = normalize_shape(raw) else {
            continue;
        };
        if validate_fog_memory_shape(&candidate).is_err() {
            continue;
        }
        if is_shape_covered_by_existing(&candidate, existing) {
            continue;
        }
        existing.push(candidate.clone());
        added.push(candidate);
    }
    added
}

/// Comprueba si un punto `(px, py)` está dentro o sobre el borde de un polígono 2D.
pub fn is_point_in_polygon(px: f64, py: f64, points: &[DrawPoint]) -> bool {
    if !is_valid_point(px, py) || points.len() < 3 {
        return false;
    }
    let n = points.len();
    for i in 0..n {
        let a = &points[i];
        let b = &points[(i + 1) % n];
        if !is_valid_point(a.x, a.y) || !is_valid_point(b.x, b.y) {
            return false;
        }
        if point_to_segment_distance(px, py, a.x, a.y, b.x, b.y) <= 1e-6 {
            return true;
        }
    }

    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let xi = points[i].x;
        let yi = points[i].y;
        let xj = points[j].x;
        let yj = points[j].y;

        let intersects = ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi) + xi);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Comprueba si un punto `(px, py)` pertenece a alguna forma de memoria explorada.
pub fn is_point_in_fog_memory(px: f64, py: f64, shapes: &[FogMemoryShape]) -> bool {
    if !is_valid_point(px, py) {
        return false;
    }
    shapes.iter().any(|shape| match shape {
        FogMemoryShape::Circle { x, y, r } => {
            is_valid_point(*x, *y)
                && r.is_finite()
                && *r > 0.0
                && (px - x).hypot(py - y) <= r + 1e-6
        }
        FogMemoryShape::Polygon { points } => is_point_in_polygon(px, py, points),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::SessionRole;
    use crate::protocol::{CharacterSheet, FogReveal, GridConfig, Token};
    use std::collections::HashMap;
    use std::time::Instant;

    fn sample_identity(player_id: &str, role: SessionRole) -> SessionIdentity {
        SessionIdentity {
            session_id: "sess-1".to_string(),
            room_id: "room-1".to_string(),
            player_id: player_id.to_string(),
            player_name: player_id.to_string(),
            role,
            authenticated: true,
            created_at: 0,
            expires_at: i64::MAX,
        }
    }

    fn sample_token(id: &str, owner: Option<&str>, x: f64, y: f64) -> Token {
        Token {
            id: id.to_string(),
            label: id.to_string(),
            x,
            y,
            color: "#3b82f6".to_string(),
            size: 1,
            layer: "tokens".to_string(),
            hp: 10,
            max_hp: 10,
            ac: 10,
            initiative: None,
            avatar: None,
            aura_radius: 0,
            aura_color: "#38bdf8".to_string(),
            vision_range: 200.0,
            conditions: Vec::new(),
            patrol_id: None,
            owner: owner.map(str::to_string),
            temp_hp: 0,
            rotation: 0.0,
            vision_angle: 360.0,
            timed_effects: Vec::new(),
            team: "players".to_string(),
            hide_name: false,
            light_radius: 0.0,
            light_color: "#f59e0b".to_string(),
            display_2d: "circle".to_string(),
            display_3d: "standee".to_string(),
            model_id: None,
            last_trail: Vec::new(),
            sheet: CharacterSheet::default(),
        }
    }

    fn assert_strict_subset_of_original(simplified: &[DrawPoint], original: &[DrawPoint]) {
        assert!(simplified.len() >= 3);
        assert!(simplified.len() <= MAX_FOG_MEMORY_POLYGON_VERTICES);
        assert!(!polygon_has_self_intersection(simplified));
        for pt in simplified {
            assert!(
                is_point_in_polygon(pt.x, pt.y, original),
                "vértice simplificado ({}, {}) fuera del polígono original",
                pt.x,
                pt.y
            );
        }
        let n = simplified.len();
        for i in 0..n {
            let a = &simplified[i];
            let b = &simplified[(i + 1) % n];
            for step in 1..=8 {
                let t = step as f64 / 9.0;
                let mx = a.x + (b.x - a.x) * t;
                let my = a.y + (b.y - a.y) * t;
                assert!(
                    is_point_in_polygon(mx, my, original),
                    "punto medio de arista simplificada ({}, {}) fuera del original",
                    mx,
                    my
                );
            }
        }
    }

    #[test]
    fn free_visibility_polygon_covers_observer_neighborhood() {
        let poly = compute_visibility_polygon(200.0, 200.0, 150.0, &[], 0.0, 360.0);
        assert!(poly.len() >= 12);
        assert!(is_point_in_polygon(200.0, 200.0, &poly));
        assert!(is_point_in_polygon(320.0, 200.0, &poly));
        assert!(!is_point_in_polygon(400.0, 200.0, &poly));
    }

    #[test]
    fn solid_wall_and_closed_door_occlude_while_open_door_and_window_allow_vision() {
        let solid_wall = Wall {
            id: "w1".to_string(),
            x1: 250.0,
            y1: 50.0,
            x2: 250.0,
            y2: 350.0,
            kind: "wall".to_string(),
            open: false,
        };
        let poly_wall = compute_visibility_polygon(
            200.0,
            200.0,
            180.0,
            std::slice::from_ref(&solid_wall),
            0.0,
            360.0,
        );
        assert!(is_point_in_polygon(220.0, 200.0, &poly_wall));
        assert!(!is_point_in_polygon(300.0, 200.0, &poly_wall));

        let closed_door = Wall {
            kind: "door".to_string(),
            open: false,
            ..solid_wall.clone()
        };
        let poly_closed = compute_visibility_polygon(
            200.0,
            200.0,
            180.0,
            std::slice::from_ref(&closed_door),
            0.0,
            360.0,
        );
        assert!(!is_point_in_polygon(300.0, 200.0, &poly_closed));

        let open_door = Wall {
            kind: "door".to_string(),
            open: true,
            ..solid_wall.clone()
        };
        let poly_open = compute_visibility_polygon(
            200.0,
            200.0,
            180.0,
            std::slice::from_ref(&open_door),
            0.0,
            360.0,
        );
        assert!(is_point_in_polygon(300.0, 200.0, &poly_open));

        let window = Wall {
            kind: "window".to_string(),
            open: false,
            ..solid_wall
        };
        let poly_window = compute_visibility_polygon(200.0, 200.0, 180.0, &[window], 0.0, 360.0);
        assert!(is_point_in_polygon(300.0, 200.0, &poly_window));
    }

    #[test]
    fn directional_vision_cone_faces_up_at_zero_deg_and_right_at_ninety() {
        let poly_up = compute_visibility_polygon(200.0, 200.0, 150.0, &[], 0.0, 90.0);
        assert!(is_point_in_polygon(200.0, 100.0, &poly_up));
        assert!(!is_point_in_polygon(200.0, 300.0, &poly_up));

        let poly_right = compute_visibility_polygon(200.0, 200.0, 150.0, &[], 90.0, 90.0);
        assert!(is_point_in_polygon(300.0, 200.0, &poly_right));
        assert!(!is_point_in_polygon(100.0, 200.0, &poly_right));
    }

    #[test]
    fn group_a_long_walls_crossing_circle_or_cone_always_block_behind() {
        let long_vertical = Wall {
            id: "long-v".to_string(),
            x1: 250.0,
            y1: -1000.0,
            x2: 250.0,
            y2: 1000.0,
            kind: "wall".to_string(),
            open: false,
        };

        // 1 & 2: Muro vertical largo con ambos extremos muy lejos del radio 180, visión 360°
        let poly_360 = compute_visibility_polygon(
            200.0,
            200.0,
            180.0,
            std::slice::from_ref(&long_vertical),
            0.0,
            360.0,
        );
        assert!(is_point_in_polygon(220.0, 200.0, &poly_360));
        assert!(is_point_in_polygon(100.0, 200.0, &poly_360));
        for blocked_pt in [
            (251.0, 200.0),
            (260.0, 200.0),
            (300.0, 200.0),
            (260.0, 120.0),
            (260.0, 280.0),
        ] {
            assert!(
                !is_point_in_polygon(blocked_pt.0, blocked_pt.1, &poly_360),
                "360° reveló punto {:?} detrás del muro largo",
                blocked_pt
            );
        }

        // 3: Mismo muro largo con cono de 90° apuntando hacia la derecha (+X, rotation = 90°)
        let poly_cone = compute_visibility_polygon(
            200.0,
            200.0,
            180.0,
            std::slice::from_ref(&long_vertical),
            90.0,
            90.0,
        );
        assert!(is_point_in_polygon(240.0, 200.0, &poly_cone));
        assert!(!is_point_in_polygon(260.0, 200.0, &poly_cone));
        assert!(!is_point_in_polygon(300.0, 200.0, &poly_cone));
        assert!(!is_point_in_polygon(260.0, 180.0, &poly_cone));

        // 4: Muro parcialmente dentro del radio (un extremo dentro en (250, 200), otro lejano en (250, -1000))
        let partial_wall = Wall {
            id: "partial".to_string(),
            x1: 250.0,
            y1: -1000.0,
            x2: 250.0,
            y2: 200.0,
            kind: "wall".to_string(),
            open: false,
        };
        let poly_partial =
            compute_visibility_polygon(200.0, 200.0, 180.0, &[partial_wall], 0.0, 360.0);
        assert!(!is_point_in_polygon(270.0, 140.0, &poly_partial));
        assert!(is_point_in_polygon(270.0, 260.0, &poly_partial));

        // 5: Muro completamente fuera del radio
        let far_wall = Wall {
            id: "far".to_string(),
            x1: 500.0,
            y1: -1000.0,
            x2: 500.0,
            y2: 1000.0,
            kind: "wall".to_string(),
            open: false,
        };
        let poly_far = compute_visibility_polygon(200.0, 200.0, 180.0, &[far_wall], 0.0, 360.0);
        assert!(is_point_in_polygon(360.0, 200.0, &poly_far));

        // 6: Muro largo cruza el círculo visual (en x=250), fuera del cono que mira a la izquierda (rotation = 270°)
        let poly_away = compute_visibility_polygon(
            200.0,
            200.0,
            180.0,
            std::slice::from_ref(&long_vertical),
            270.0,
            90.0,
        );
        assert!(is_point_in_polygon(100.0, 200.0, &poly_away));
        assert!(!is_point_in_polygon(260.0, 200.0, &poly_away));

        // 7: Muro diagonal largo con ambos extremos lejanos
        let long_diag = Wall {
            id: "long-diag".to_string(),
            x1: -1000.0,
            y1: 1450.0,
            x2: 1450.0,
            y2: -1000.0,
            kind: "wall".to_string(),
            open: false,
        };
        let poly_diag = compute_visibility_polygon(200.0, 200.0, 180.0, &[long_diag], 0.0, 360.0);
        assert!(is_point_in_polygon(180.0, 180.0, &poly_diag));
        assert!(!is_point_in_polygon(260.0, 260.0, &poly_diag));
    }

    #[test]
    fn group_b_conservative_polygon_simplification_preserves_subset_and_concavities() {
        // 1: Exactamente 256 vértices
        let circle_256: Vec<DrawPoint> = (0..256)
            .map(|i| {
                let a = (i as f64 / 256.0) * 2.0 * PI;
                DrawPoint {
                    x: 300.0 + 150.0 * a.cos(),
                    y: 300.0 + 150.0 * a.sin(),
                }
            })
            .collect();
        let simp_256 = simplify_polygon_points(circle_256.clone());
        assert_eq!(simp_256.len(), 256);
        assert_strict_subset_of_original(&simp_256, &circle_256);

        // 2 & 5: >256 vértices con cambios de dirección muy pequeños (arco/círculo de 400 puntos)
        let circle_400: Vec<DrawPoint> = (0..400)
            .map(|i| {
                let a = (i as f64 / 400.0) * 2.0 * PI;
                DrawPoint {
                    x: 400.0 + 180.0 * a.cos(),
                    y: 400.0 + 180.0 * a.sin(),
                }
            })
            .collect();
        let simp_400 = simplify_polygon_points(circle_400.clone());
        assert_strict_subset_of_original(&simp_400, &circle_400);

        // 3: Polígono con numerosas concavidades (estrella dentada de 320 vértices = 160 valles cóncavos)
        let star_320: Vec<DrawPoint> = (0..320)
            .map(|i| {
                let a = (i as f64 / 320.0) * 2.0 * PI;
                let r = if i % 2 == 0 { 220.0 } else { 110.0 };
                DrawPoint {
                    x: 500.0 + r * a.cos(),
                    y: 500.0 + r * a.sin(),
                }
            })
            .collect();
        let simp_star = simplify_polygon_points(star_320.clone());
        assert_strict_subset_of_original(&simp_star, &star_320);
        // Verificar que puntos dentro de los valles cóncavos externos (r = 160 entre puntas) siguen fuera
        for valley in (1..320).step_by(4) {
            let a = (valley as f64 / 320.0) * 2.0 * PI;
            let px = 500.0 + 160.0 * a.cos();
            let py = 500.0 + 160.0 * a.sin();
            assert!(!is_point_in_polygon(px, py, &star_320));
            assert!(
                !is_point_in_polygon(px, py, &simp_star),
                "valle cóncavo ({}, {}) fue invadido tras simplificar",
                px,
                py
            );
        }

        // 4: Polígono generado por múltiples muros próximos (> 256 rayos brutos)
        let mut dense_walls = Vec::new();
        let mut behind_points = Vec::new();
        for i in 0..64 {
            let a = (i as f64 / 64.0) * 2.0 * PI;
            let dist = 120.0;
            let cx = 500.0 + dist * a.cos();
            let cy = 500.0 + dist * a.sin();
            let tx = -a.sin();
            let ty = a.cos();
            dense_walls.push(Wall {
                id: format!("dw-{}", i),
                x1: cx - tx * 4.0,
                y1: cy - ty * 4.0,
                x2: cx + tx * 4.0,
                y2: cy + ty * 4.0,
                kind: "wall".to_string(),
                open: false,
            });
            behind_points.push((
                500.0 + (dist + 12.0) * a.cos(),
                500.0 + (dist + 12.0) * a.sin(),
            ));
        }
        let poly_dense = compute_visibility_polygon(500.0, 500.0, 220.0, &dense_walls, 0.0, 360.0);
        assert!(poly_dense.len() >= 3);
        assert!(poly_dense.len() <= MAX_FOG_MEMORY_POLYGON_VERTICES);
        assert!(!polygon_has_self_intersection(&poly_dense));
        let wall_refs: Vec<&Wall> = dense_walls.iter().collect();
        assert!(!polygon_crosses_any_wall(
            &poly_dense,
            &wall_refs,
            500.0,
            500.0
        ));
        for (bx, by) in behind_points {
            assert!(
                !is_point_in_polygon(bx, by, &poly_dense),
                "punto detrás de pilar cercano ({}, {}) quedó visible",
                bx,
                by
            );
        }

        // 6: Polígonos que no pueden simplificarse de forma segura -> fallan cerrado (Vec::new())
        let mut bowtie_300: Vec<DrawPoint> = (0..300)
            .map(|i| {
                let a = (i as f64 / 300.0) * 2.0 * PI;
                DrawPoint {
                    x: 300.0 + 100.0 * a.cos(),
                    y: 300.0 + 100.0 * a.sin(),
                }
            })
            .collect();
        bowtie_300.swap(10, 160);
        assert!(simplify_polygon_points(bowtie_300.clone()).is_empty());

        let oversized_non_collinear: Vec<DrawPoint> = (0..1_600)
            .map(|i| {
                let a = (i as f64 / 1_600.0) * 2.0 * PI;
                DrawPoint {
                    x: 300.0 + 100.0 * a.cos(),
                    y: 300.0 + 100.0 * a.sin(),
                }
            })
            .collect();
        assert!(simplify_polygon_points(oversized_non_collinear.clone()).is_empty());

        // merge_fog_memory_shapes tampoco persiste geometrías rechazadas
        let mut mem = Vec::new();
        assert!(
            merge_fog_memory_shapes(
                &mut mem,
                &[
                    FogMemoryShape::Polygon { points: bowtie_300 },
                    FogMemoryShape::Polygon {
                        points: oversized_non_collinear
                    },
                ],
            )
            .is_empty()
        );
        assert!(mem.is_empty());
    }

    #[test]
    fn visibility_polygon_performance_with_hundreds_of_walls() {
        let mut walls = Vec::with_capacity(500);
        walls.push(Wall {
            id: "long-blocker".to_string(),
            x1: 260.0,
            y1: -2000.0,
            x2: 260.0,
            y2: 2000.0,
            kind: "wall".to_string(),
            open: false,
        });
        for i in 0..499 {
            let x = 800.0 + (i as f64) * 15.0;
            walls.push(Wall {
                id: format!("far-{}", i),
                x1: x,
                y1: 0.0,
                x2: x,
                y2: 400.0,
                kind: "wall".to_string(),
                open: false,
            });
        }
        let start = Instant::now();
        let poly = compute_visibility_polygon(200.0, 200.0, 180.0, &walls, 0.0, 360.0);
        let elapsed = start.elapsed();
        assert!(poly.len() >= 3);
        assert!(!is_point_in_polygon(280.0, 200.0, &poly));
        assert!(
            elapsed.as_millis() < 200,
            "cálculo con 500 muros tardó demasiado: {:?}",
            elapsed
        );
    }

    #[test]
    fn visibility_polygon_fails_closed_on_nan_or_corrupt_wall() {
        assert!(compute_visibility_polygon(f64::NAN, 100.0, 150.0, &[], 0.0, 360.0).is_empty());
        assert!(compute_visibility_polygon(100.0, 100.0, 0.0, &[], 0.0, 360.0).is_empty());
        let bad_wall = Wall {
            id: "bad".to_string(),
            x1: f64::INFINITY,
            y1: 0.0,
            x2: 100.0,
            y2: 100.0,
            kind: "wall".to_string(),
            open: false,
        };
        assert!(
            compute_visibility_polygon(100.0, 100.0, 150.0, &[bad_wall], 0.0, 360.0).is_empty()
        );
    }

    #[test]
    fn merge_deduplicates_identical_shapes_and_caps_total() {
        let poly = compute_visibility_polygon(150.0, 150.0, 120.0, &[], 0.0, 360.0);
        let shape = FogMemoryShape::Polygon { points: poly };
        let mut existing = Vec::new();
        let added1 = merge_fog_memory_shapes(&mut existing, std::slice::from_ref(&shape));
        assert_eq!(added1.len(), 1);
        assert_eq!(existing.len(), 1);

        let added2 = merge_fog_memory_shapes(&mut existing, std::slice::from_ref(&shape));
        assert!(added2.is_empty());
        assert_eq!(existing.len(), 1);

        let mut capped = Vec::new();
        let many: Vec<FogMemoryShape> = (0..(MAX_FOG_MEMORY_SHAPES + 25))
            .map(|i| FogMemoryShape::Circle {
                x: (i as f64) * 100.0,
                y: 0.0,
                r: 10.0,
            })
            .collect();
        let added_many = merge_fog_memory_shapes(&mut capped, &many);
        assert_eq!(added_many.len(), MAX_FOG_MEMORY_SHAPES);
        assert_eq!(capped.len(), MAX_FOG_MEMORY_SHAPES);
    }

    #[test]
    fn active_memory_shapes_exclude_dm_reveals_and_foreign_tokens() {
        let p1 = sample_identity("p1", SessionRole::Player);
        let dm = sample_identity("dm", SessionRole::Dm);
        let mut tokens = HashMap::new();
        tokens.insert(
            "t1".to_string(),
            sample_token("t1", Some("p1"), 100.0, 100.0),
        );
        tokens.insert(
            "t2".to_string(),
            sample_token("t2", Some("p2"), 700.0, 700.0),
        );

        let snap = SceneVisibilitySnapshot {
            scene_id: "scene-1".to_string(),
            tokens,
            walls: Vec::new(),
            grid: GridConfig::default(),
            layers_state: HashMap::new(),
            fog_enabled: true,
            fog_explorer: true,
            fog_reveals: vec![FogReveal {
                x: 900.0,
                y: 900.0,
                r: 120.0,
            }],
            round: 1,
            active_turn_id: None,
        };

        assert!(compute_player_active_memory_shapes(&snap, &dm).is_empty());
        let p1_shapes = compute_player_active_memory_shapes(&snap, &p1);
        assert_eq!(p1_shapes.len(), 1);
        assert!(is_point_in_fog_memory(100.0, 100.0, &p1_shapes));
        assert!(!is_point_in_fog_memory(700.0, 700.0, &p1_shapes));
        assert!(!is_point_in_fog_memory(900.0, 900.0, &p1_shapes));
    }
}
