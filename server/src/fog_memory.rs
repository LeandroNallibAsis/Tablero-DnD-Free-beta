use std::f64::consts::{FRAC_PI_2, PI};

use crate::auth::SessionIdentity;
use crate::protocol::{DrawPoint, FogMemoryShape, Wall};
use crate::validation::{
    MAX_FOG_MEMORY_POLYGON_VERTICES, MAX_FOG_MEMORY_SHAPES, validate_fog_memory_shape,
};
use crate::visibility::{
    SceneVisibilitySnapshot, is_token_owned_by, is_token_visible_to_players, is_valid_point,
    normalize_angle_rad, wall_blocks_vision,
};

const QUANT_STEP: f64 = 0.5;
const SHAPE_MATCH_EPS: f64 = 1.0;
const WALL_INWARD_EPS: f64 = 0.05;
const MIN_POLYGON_AREA: f64 = 1e-3;
const MAX_CONSERVATIVE_PRUNE_INPUT: usize = 1_500;
const UNDERFLOW_GUARD: f64 = 1e-290;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OrientSign {
    Negative,
    Zero,
    Positive,
    Indeterminate,
}

impl OrientSign {
    fn mul(self, other: Self) -> Self {
        match (self, other) {
            (Self::Indeterminate, _) | (_, Self::Indeterminate) => Self::Indeterminate,
            (Self::Zero, _) | (_, Self::Zero) => Self::Zero,
            (Self::Positive, Self::Positive) | (Self::Negative, Self::Negative) => Self::Positive,
            (Self::Positive, Self::Negative) | (Self::Negative, Self::Positive) => Self::Negative,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Containment {
    Outside,
    InsideOrOnBoundary,
    Indeterminate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IntersectResult {
    Disjoint,
    ProperCrossing,
    TouchingOrCollinear,
    Indeterminate,
}

fn normalize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn quantize_coord(v: f64) -> f64 {
    let q = (v / QUANT_STEP).round() * QUANT_STEP;
    normalize_zero(q)
}

#[inline]
fn points_equal_exact(a: &DrawPoint, b: &DrawPoint) -> bool {
    a.x == b.x && a.y == b.y
}

#[inline]
fn point_in_bbox_exact(p: &DrawPoint, a: &DrawPoint, b: &DrawPoint) -> bool {
    p.x >= a.x.min(b.x) && p.x <= a.x.max(b.x) && p.y >= a.y.min(b.y) && p.y <= a.y.max(b.y)
}

#[inline]
fn two_sum(a: f64, b: f64) -> Option<(f64, f64)> {
    let x = a + b;
    if !x.is_finite() {
        return None;
    }
    let bvirt = x - a;
    let avirt = x - bvirt;
    let bround = b - bvirt;
    let around = a - avirt;
    let y = around + bround;
    if !y.is_finite() {
        return None;
    }
    if (x != 0.0 && x.abs() < UNDERFLOW_GUARD) || (y != 0.0 && y.abs() < UNDERFLOW_GUARD) {
        return None;
    }
    Some((x, y))
}

#[inline]
fn two_diff(a: f64, b: f64) -> Option<(f64, f64)> {
    two_sum(a, -b)
}

#[inline]
fn two_prod(a: f64, b: f64) -> Option<(f64, f64)> {
    if a == 0.0 || b == 0.0 {
        return Some((0.0, 0.0));
    }
    let p = a * b;
    let err = a.mul_add(b, -p);
    if !p.is_finite() || !err.is_finite() {
        return None;
    }
    if p.abs() < UNDERFLOW_GUARD || (err != 0.0 && err.abs() < UNDERFLOW_GUARD) {
        return None;
    }
    Some((p, err))
}

fn grow_expansion_stack<const N: usize>(exp: &mut [f64; N], len: &mut usize, b: f64) -> bool {
    if b == 0.0 {
        return true;
    }
    if !b.is_finite() || b.abs() < UNDERFLOW_GUARD {
        return false;
    }
    let mut q = b;
    let mut write = 0usize;
    let cur_len = *len;
    for i in 0..cur_len {
        let Some((q_new, h)) = two_sum(q, exp[i]) else {
            return false;
        };
        q = q_new;
        if h != 0.0 {
            exp[write] = h;
            write += 1;
        }
    }
    if q != 0.0 {
        if write >= N {
            return false;
        }
        exp[write] = q;
        write += 1;
    }
    *len = write;
    true
}

fn grow_expansion_vec(exp: &mut Vec<f64>, b: f64) -> bool {
    if b == 0.0 {
        return true;
    }
    if !b.is_finite() || b.abs() < UNDERFLOW_GUARD {
        return false;
    }
    let mut q = b;
    let mut write = 0usize;
    let cur_len = exp.len();
    for i in 0..cur_len {
        let Some((q_new, h)) = two_sum(q, exp[i]) else {
            return false;
        };
        q = q_new;
        if h != 0.0 {
            exp[write] = h;
            write += 1;
        }
    }
    exp.truncate(write);
    if q != 0.0 {
        exp.push(q);
    }
    true
}

fn compress_expansion(exp: &mut Vec<f64>) -> bool {
    let n = exp.len();
    if n == 0 {
        return true;
    }
    if n == 1 {
        return exp[0].is_finite();
    }
    let mut q = exp[n - 1];
    let mut bottom = n - 1;
    for i in (0..n - 1).rev() {
        let Some((q_new, h)) = two_sum(q, exp[i]) else {
            return false;
        };
        if h != 0.0 {
            exp[bottom] = q_new;
            bottom -= 1;
            q = h;
        } else {
            q = q_new;
        }
    }
    exp[bottom] = q;

    let mut top = 0usize;
    let mut q = exp[bottom];
    for i in (bottom + 1)..n {
        let Some((q_new, h)) = two_sum(exp[i], q) else {
            return false;
        };
        if h != 0.0 {
            exp[top] = h;
            top += 1;
        }
        q = q_new;
    }
    if q != 0.0 {
        exp[top] = q;
        top += 1;
    }
    exp.truncate(top);
    true
}

fn orient2d_exact_expansion(
    a: &DrawPoint,
    b: &DrawPoint,
    c: &DrawPoint,
) -> Option<([f64; 24], usize)> {
    let (ax1, ax0) = two_diff(b.x, a.x)?;
    let (ay1, ay0) = two_diff(b.y, a.y)?;
    let (cx1, cx0) = two_diff(c.x, a.x)?;
    let (cy1, cy0) = two_diff(c.y, a.y)?;

    let mut exp = [0.0; 24];
    let mut len = 0usize;

    for (u, v) in [(ax1, cy1), (ax1, cy0), (ax0, cy1), (ax0, cy0)] {
        let (hi, lo) = two_prod(u, v)?;
        if !grow_expansion_stack(&mut exp, &mut len, lo)
            || !grow_expansion_stack(&mut exp, &mut len, hi)
        {
            return None;
        }
    }
    for (u, v) in [(ay1, cx1), (ay1, cx0), (ay0, cx1), (ay0, cx0)] {
        let (hi, lo) = two_prod(u, v)?;
        if !grow_expansion_stack(&mut exp, &mut len, -lo)
            || !grow_expansion_stack(&mut exp, &mut len, -hi)
        {
            return None;
        }
    }

    Some((exp, len))
}

/// Predicado geométrico exacto para `orient2d(a, b, c) = (b.x - a.x)*(c.y - a.y) - (b.y - a.y)*(c.x - a.x)`.
/// Usa filtro rápido seguro y expansión flotante exacta sin tolerancias ante casos casi colineales.
/// Falla cerrado como `OrientSign::Indeterminate` ante entradas inválidas o subnormales/underflow.
fn orient2d_exact_detail(a: &DrawPoint, b: &DrawPoint, c: &DrawPoint) -> (OrientSign, f64) {
    if !is_valid_point(a.x, a.y) || !is_valid_point(b.x, b.y) || !is_valid_point(c.x, c.y) {
        return (OrientSign::Indeterminate, f64::NAN);
    }
    let detleft = (b.x - a.x) * (c.y - a.y);
    let detright = (b.y - a.y) * (c.x - a.x);
    let det = detleft - detright;
    let detsum = detleft.abs() + detright.abs();
    if !det.is_finite() || !detsum.is_finite() {
        return (OrientSign::Indeterminate, f64::NAN);
    }
    if (detleft == 0.0 || detleft.abs() >= UNDERFLOW_GUARD)
        && (detright == 0.0 || detright.abs() >= UNDERFLOW_GUARD)
        && det.abs() > 1e-14 * detsum + UNDERFLOW_GUARD
    {
        let sign = if det > 0.0 {
            OrientSign::Positive
        } else {
            OrientSign::Negative
        };
        return (sign, det);
    }

    let Some((exp, len)) = orient2d_exact_expansion(a, b, c) else {
        return (OrientSign::Indeterminate, f64::NAN);
    };
    if len == 0 {
        return (OrientSign::Zero, 0.0);
    }
    let top = exp[len - 1];
    let approx: f64 = exp[..len].iter().sum();
    if !top.is_finite() || !approx.is_finite() {
        return (OrientSign::Indeterminate, f64::NAN);
    }
    if top > 0.0 {
        (OrientSign::Positive, approx)
    } else if top < 0.0 {
        (OrientSign::Negative, approx)
    } else {
        (OrientSign::Zero, 0.0)
    }
}

#[inline]
fn orient2d_exact(a: &DrawPoint, b: &DrawPoint, c: &DrawPoint) -> OrientSign {
    orient2d_exact_detail(a, b, c).0
}

#[inline]
fn strictly_between_collinear(prev: &DrawPoint, curr: &DrawPoint, next: &DrawPoint) -> bool {
    if prev.x != next.x {
        (prev.x < curr.x && curr.x < next.x) || (next.x < curr.x && curr.x < prev.x)
    } else {
        (prev.y < curr.y && curr.y < next.y) || (next.y < curr.y && curr.y < prev.y)
    }
}

fn point_on_segment_exact(p: &DrawPoint, a: &DrawPoint, b: &DrawPoint) -> Containment {
    if !is_valid_point(p.x, p.y) || !is_valid_point(a.x, a.y) || !is_valid_point(b.x, b.y) {
        return Containment::Indeterminate;
    }
    if !point_in_bbox_exact(p, a, b) {
        return Containment::Outside;
    }
    match orient2d_exact(a, b, p) {
        OrientSign::Zero => Containment::InsideOrOnBoundary,
        OrientSign::Indeterminate => Containment::Indeterminate,
        OrientSign::Positive | OrientSign::Negative => Containment::Outside,
    }
}

fn segments_intersect_exact(
    a: &DrawPoint,
    b: &DrawPoint,
    c: &DrawPoint,
    d: &DrawPoint,
) -> IntersectResult {
    if !is_valid_point(a.x, a.y)
        || !is_valid_point(b.x, b.y)
        || !is_valid_point(c.x, c.y)
        || !is_valid_point(d.x, d.y)
    {
        return IntersectResult::Indeterminate;
    }
    if a.x.max(b.x) < c.x.min(d.x)
        || c.x.max(d.x) < a.x.min(b.x)
        || a.y.max(b.y) < c.y.min(d.y)
        || c.y.max(d.y) < a.y.min(b.y)
    {
        return IntersectResult::Disjoint;
    }

    let o1 = orient2d_exact(a, b, c);
    let o2 = orient2d_exact(a, b, d);
    let o3 = orient2d_exact(c, d, a);
    let o4 = orient2d_exact(c, d, b);

    if matches!(
        (o1, o2, o3, o4),
        (OrientSign::Indeterminate, _, _, _)
            | (_, OrientSign::Indeterminate, _, _)
            | (_, _, OrientSign::Indeterminate, _)
            | (_, _, _, OrientSign::Indeterminate)
    ) {
        return IntersectResult::Indeterminate;
    }

    let ab_straddles = matches!(
        (o1, o2),
        (OrientSign::Positive, OrientSign::Negative) | (OrientSign::Negative, OrientSign::Positive)
    );
    let cd_straddles = matches!(
        (o3, o4),
        (OrientSign::Positive, OrientSign::Negative) | (OrientSign::Negative, OrientSign::Positive)
    );

    if ab_straddles && cd_straddles {
        return IntersectResult::ProperCrossing;
    }

    if (o1 == OrientSign::Zero && point_in_bbox_exact(c, a, b))
        || (o2 == OrientSign::Zero && point_in_bbox_exact(d, a, b))
        || (o3 == OrientSign::Zero && point_in_bbox_exact(a, c, d))
        || (o4 == OrientSign::Zero && point_in_bbox_exact(b, c, d))
    {
        return IntersectResult::TouchingOrCollinear;
    }

    IntersectResult::Disjoint
}

fn point_in_or_on_triangle_exact(
    p: &DrawPoint,
    a: &DrawPoint,
    b: &DrawPoint,
    c: &DrawPoint,
    orientation: OrientSign,
) -> Containment {
    if orientation == OrientSign::Indeterminate || orientation == OrientSign::Zero {
        return Containment::Indeterminate;
    }
    let min_x = a.x.min(b.x).min(c.x);
    let max_x = a.x.max(b.x).max(c.x);
    let min_y = a.y.min(b.y).min(c.y);
    let max_y = a.y.max(b.y).max(c.y);
    if p.x < min_x || p.x > max_x || p.y < min_y || p.y > max_y {
        return Containment::Outside;
    }
    let s1 = orient2d_exact(a, b, p).mul(orientation);
    let s2 = orient2d_exact(b, c, p).mul(orientation);
    let s3 = orient2d_exact(c, a, p).mul(orientation);
    if s1 == OrientSign::Indeterminate
        || s2 == OrientSign::Indeterminate
        || s3 == OrientSign::Indeterminate
    {
        return Containment::Indeterminate;
    }
    if s1 == OrientSign::Negative || s2 == OrientSign::Negative || s3 == OrientSign::Negative {
        Containment::Outside
    } else {
        Containment::InsideOrOnBoundary
    }
}

fn polygon_signed_area_exact(points: &[DrawPoint]) -> Option<(OrientSign, f64)> {
    if points.len() < 3 {
        return Some((OrientSign::Zero, 0.0));
    }
    for pt in points {
        if !is_valid_point(pt.x, pt.y) {
            return None;
        }
    }
    let origin = &points[0];
    let mut acc: Vec<f64> = Vec::with_capacity(32);
    for i in 1..(points.len() - 1) {
        let (tri_exp, tri_len) = orient2d_exact_expansion(origin, &points[i], &points[i + 1])?;
        for &term in &tri_exp[..tri_len] {
            if !grow_expansion_vec(&mut acc, term) {
                return None;
            }
        }
        if acc.len() > 64 && !compress_expansion(&mut acc) {
            return None;
        }
    }
    if !compress_expansion(&mut acc) {
        return None;
    }
    let Some(&top) = acc.last() else {
        return Some((OrientSign::Zero, 0.0));
    };
    let approx = 0.5 * acc.iter().sum::<f64>();
    if !top.is_finite() || !approx.is_finite() {
        return None;
    }
    let sign = if top > 0.0 {
        OrientSign::Positive
    } else if top < 0.0 {
        OrientSign::Negative
    } else {
        OrientSign::Zero
    };
    Some((sign, approx))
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
    polygon_signed_area_exact(points).map_or(f64::NAN, |(_, area)| area)
}

/// Comprueba si un polígono tiene autointersecciones entre aristas no adyacentes o solapamiento degenerado.
pub fn polygon_has_self_intersection(points: &[DrawPoint]) -> bool {
    let n = points.len();
    if n < 3 {
        return true;
    }
    for i in 0..n {
        let prev = &points[(i + n - 1) % n];
        let a = &points[i];
        let b = &points[(i + 1) % n];
        if !is_valid_point(a.x, a.y) || !is_valid_point(b.x, b.y) {
            return true;
        }
        if points_equal_exact(a, b) {
            return true;
        }
        match orient2d_exact(prev, a, b) {
            OrientSign::Indeterminate => return true,
            OrientSign::Zero if !strictly_between_collinear(prev, a, b) => return true,
            _ => {}
        }
    }
    for i in 0..n {
        let a = &points[i];
        let b = &points[(i + 1) % n];
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let c = &points[j];
            let d = &points[(j + 1) % n];
            if segments_intersect_exact(a, b, c, d) != IntersectResult::Disjoint {
                return true;
            }
        }
    }
    false
}

/// Verifica si el vértice `idx` forma una oreja convexa exacta cuya eliminación reduce el polígono
/// a un subconjunto estricto sin eliminar concavidades ni introducir autointersecciones.
fn is_valid_convex_ear(points: &[DrawPoint], idx: usize, orientation: OrientSign) -> Option<f64> {
    let n = points.len();
    if n <= 3 || !matches!(orientation, OrientSign::Positive | OrientSign::Negative) {
        return None;
    }
    let prev_prev_idx = (idx + n - 2) % n;
    let prev_idx = (idx + n - 1) % n;
    let next_idx = (idx + 1) % n;
    let next_next_idx = (idx + 2) % n;

    let prev_prev = &points[prev_prev_idx];
    let prev = &points[prev_idx];
    let curr = &points[idx];
    let next = &points[next_idx];
    let next_next = &points[next_next_idx];

    if points_equal_exact(prev, next) {
        return None;
    }

    let (raw_sign, raw_approx) = orient2d_exact_detail(prev, curr, next);
    let turn = raw_sign.mul(orientation);
    // Nunca eliminar concavidades (ni siquiera micro-concavidades < 1e-9) ni casos indeterminados.
    match turn {
        OrientSign::Positive => {}
        OrientSign::Zero => {
            if !strictly_between_collinear(prev, curr, next) {
                return None;
            }
        }
        OrientSign::Negative | OrientSign::Indeterminate => return None,
    }

    // Asegurar que la nueva arista [prev, next] no crea repliegue de 180° ni giro indeterminado en los vecinos.
    match orient2d_exact(prev_prev, prev, next) {
        OrientSign::Indeterminate => return None,
        OrientSign::Zero if !strictly_between_collinear(prev_prev, prev, next) => return None,
        _ => {}
    }
    match orient2d_exact(prev, next, next_next) {
        OrientSign::Indeterminate => return None,
        OrientSign::Zero if !strictly_between_collinear(prev, next, next_next) => return None,
        _ => {}
    }

    for (k, pt) in points.iter().enumerate() {
        if k == prev_idx || k == idx || k == next_idx {
            continue;
        }
        let contained = if turn == OrientSign::Positive {
            point_in_or_on_triangle_exact(pt, prev, curr, next, orientation)
        } else {
            point_on_segment_exact(pt, prev, next)
        };
        if contained != Containment::Outside {
            return None;
        }
    }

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
        if segments_intersect_exact(prev, next, &points[e_idx], &points[e_next])
            != IntersectResult::Disjoint
        {
            return None;
        }
    }

    let ear_area = 0.5 * raw_approx.abs();
    if ear_area.is_finite() {
        Some(ear_area)
    } else {
        None
    }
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
        let w1 = DrawPoint { x: w.x1, y: w.y1 };
        let w2 = DrawPoint { x: w.x2, y: w.y2 };
        for i in 0..n {
            let a = &points[i];
            let b = &points[(i + 1) % n];
            if segments_intersect_exact(a, b, &w1, &w2) != IntersectResult::Disjoint {
                return true;
            }
        }
    }
    false
}

fn in_cone_exact(
    orig: &[DrawPoint],
    idx: usize,
    target: &DrawPoint,
    orientation: OrientSign,
) -> Option<bool> {
    let m = orig.len();
    if m < 3 || idx >= m || !matches!(orientation, OrientSign::Positive | OrientSign::Negative) {
        return None;
    }
    let a_prev = &orig[(idx + m - 1) % m];
    let a = &orig[idx];
    let a_next = &orig[(idx + 1) % m];

    let v_turn = orient2d_exact(a_prev, a, a_next).mul(orientation);
    let s_prev = orient2d_exact(a_prev, a, target).mul(orientation);
    let s_next = orient2d_exact(a, a_next, target).mul(orientation);
    if v_turn == OrientSign::Indeterminate
        || s_prev == OrientSign::Indeterminate
        || s_next == OrientSign::Indeterminate
    {
        return None;
    }
    if v_turn != OrientSign::Negative {
        Some(s_prev == OrientSign::Positive && s_next == OrientSign::Positive)
    } else {
        Some(s_prev == OrientSign::Positive || s_next == OrientSign::Positive)
    }
}

/// Comprueba de forma exacta que todo el polígono `sub_indexed` (borde e interior) sea
/// un subconjunto de `orig_clean`, verificando cada cuerda respecto a aristas y conos interiores.
fn polygon_is_subset_of_original_exact(
    sub_indexed: &[(DrawPoint, usize)],
    orig_clean: &[DrawPoint],
    orientation: OrientSign,
) -> bool {
    let n = sub_indexed.len();
    let m = orig_clean.len();
    if n < 3 || m < 3 {
        return false;
    }
    for i in 0..n {
        let (ref a, idx_a) = sub_indexed[i];
        let (ref b, idx_b) = sub_indexed[(i + 1) % n];
        if idx_a >= m || idx_b >= m {
            return false;
        }
        if !points_equal_exact(a, &orig_clean[idx_a]) || !points_equal_exact(b, &orig_clean[idx_b])
        {
            return false;
        }
        if (idx_a + 1) % m == idx_b {
            continue;
        }
        for e in 0..m {
            let e_next = (e + 1) % m;
            if matches!(
                segments_intersect_exact(a, b, &orig_clean[e], &orig_clean[e_next]),
                IntersectResult::ProperCrossing | IntersectResult::Indeterminate
            ) {
                return false;
            }
        }
        let mut on_chord: Vec<usize> = Vec::new();
        for (k, pt) in orig_clean.iter().enumerate() {
            match point_on_segment_exact(pt, a, b) {
                Containment::Indeterminate => return false,
                Containment::InsideOrOnBoundary => on_chord.push(k),
                Containment::Outside => {}
            }
        }
        if on_chord.len() < 2 {
            return false;
        }
        let cmp_by_x = a.x != b.x;
        let asc = if cmp_by_x { b.x > a.x } else { b.y > a.y };
        on_chord.sort_by(|&ka, &kb| {
            let pa = &orig_clean[ka];
            let pb = &orig_clean[kb];
            let va = if cmp_by_x { pa.x } else { pa.y };
            let vb = if cmp_by_x { pb.x } else { pb.y };
            if asc {
                va.total_cmp(&vb)
            } else {
                vb.total_cmp(&va)
            }
        });
        if on_chord.first() != Some(&idx_a) || on_chord.last() != Some(&idx_b) {
            return false;
        }
        for pair in on_chord.windows(2) {
            let u = pair[0];
            let w = pair[1];
            if (u + 1) % m == w {
                continue;
            }
            if in_cone_exact(orig_clean, u, &orig_clean[w], orientation) != Some(true)
                || in_cone_exact(orig_clean, w, &orig_clean[u], orientation) != Some(true)
            {
                return false;
            }
        }
    }
    true
}

/// Simplifica un polígono de forma exactamente conservadora (subconjunto estricto del polígono original)
/// hasta respetar `MAX_FOG_MEMORY_POLYGON_VERTICES`, o falla cerrado (`Vec::new()`) si no puede
/// demostrarse de forma exacta la ausencia de autointersecciones y la propiedad de subconjunto.
pub fn simplify_polygon_points(raw_points: Vec<DrawPoint>) -> Vec<DrawPoint> {
    // 1. Validar coordenadas, unificar -0.0 y eliminar únicamente duplicados exactamente iguales.
    let mut deduped: Vec<DrawPoint> = Vec::with_capacity(raw_points.len());
    for mut raw in raw_points {
        if !is_valid_point(raw.x, raw.y) {
            return Vec::new();
        }
        raw.x = normalize_zero(raw.x);
        raw.y = normalize_zero(raw.y);
        if deduped
            .last()
            .is_some_and(|prev| points_equal_exact(&raw, prev))
        {
            continue;
        }
        deduped.push(raw);
    }

    while deduped.len() > 2 && points_equal_exact(&deduped[0], &deduped[deduped.len() - 1]) {
        deduped.pop();
    }

    if deduped.len() < 3 {
        return Vec::new();
    }

    // Fase 1: eliminar únicamente vértices exactamente colineales entre [prev, next] (orient2d == 0).
    let mut orig_clean: Vec<DrawPoint> = Vec::with_capacity(deduped.len());
    let n = deduped.len();
    for i in 0..n {
        let prev = orig_clean.last().unwrap_or(&deduped[(i + n - 1) % n]);
        let curr = &deduped[i];
        let next = &deduped[(i + 1) % n];
        let keep = match orient2d_exact(prev, curr, next) {
            OrientSign::Indeterminate => return Vec::new(),
            OrientSign::Zero => !strictly_between_collinear(prev, curr, next),
            OrientSign::Positive | OrientSign::Negative => true,
        };
        if keep {
            orig_clean.push(curr.clone());
        }
    }

    // Colinealidad exacta en los vértices de cierre (último y primero).
    loop {
        if orig_clean.len() <= 3 {
            break;
        }
        let mut changed = false;
        let last = orig_clean.len() - 1;
        match orient2d_exact(&orig_clean[last - 1], &orig_clean[last], &orig_clean[0]) {
            OrientSign::Indeterminate => return Vec::new(),
            OrientSign::Zero
                if strictly_between_collinear(
                    &orig_clean[last - 1],
                    &orig_clean[last],
                    &orig_clean[0],
                ) =>
            {
                orig_clean.pop();
                changed = true;
            }
            _ => {}
        }
        if orig_clean.len() > 3 {
            let last = orig_clean.len() - 1;
            match orient2d_exact(&orig_clean[last], &orig_clean[0], &orig_clean[1]) {
                OrientSign::Indeterminate => return Vec::new(),
                OrientSign::Zero
                    if strictly_between_collinear(
                        &orig_clean[last],
                        &orig_clean[0],
                        &orig_clean[1],
                    ) =>
                {
                    orig_clean.remove(0);
                    changed = true;
                }
                _ => {}
            }
        }
        if !changed {
            break;
        }
    }

    if orig_clean.len() < 3 || orig_clean.len() > MAX_CONSERVATIVE_PRUNE_INPUT {
        return Vec::new();
    }

    let Some((orientation, orig_area)) = polygon_signed_area_exact(&orig_clean) else {
        return Vec::new();
    };
    if !matches!(orientation, OrientSign::Positive | OrientSign::Negative)
        || !orig_area.is_finite()
        || orig_area.abs() <= MIN_POLYGON_AREA
    {
        return Vec::new();
    }
    if polygon_has_self_intersection(&orig_clean) {
        return Vec::new();
    }

    let mut pts: Vec<DrawPoint> = orig_clean.clone();
    let mut orig_indices: Vec<usize> = (0..orig_clean.len()).collect();

    // Fase 2: recorte conservador por orejas convexas exactas de mínima área hasta <= 256 vértices.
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
                orig_indices.remove(fb_idx);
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
            orig_indices.remove(best_idx);
            ear_cache.remove(best_idx);

            let new_len = pts.len();
            if new_len < 3 {
                return Vec::new();
            }
            let prev_prev_after = (best_idx + new_len - 2) % new_len;
            let prev_after = (best_idx + new_len - 1) % new_len;
            let next_after = best_idx % new_len;
            let next_next_after = (best_idx + 1) % new_len;
            for neighbor in [prev_prev_after, prev_after, next_after, next_next_after] {
                ear_cache[neighbor] = is_valid_convex_ear(&pts, neighbor, orientation);
            }

            for i in 0..new_len {
                if i == prev_prev_after
                    || i == prev_after
                    || i == next_after
                    || i == next_next_after
                {
                    continue;
                }
                let ip = (i + new_len - 1) % new_len;
                let inx = (i + 1) % new_len;
                let e_min_x = pts[ip].x.min(pts[i].x).min(pts[inx].x);
                let e_max_x = pts[ip].x.max(pts[i].x).max(pts[inx].x);
                let e_min_y = pts[ip].y.min(pts[i].y).min(pts[inx].y);
                let e_max_y = pts[ip].y.max(pts[i].y).max(pts[inx].y);
                let overlaps = !(e_max_x < tri_min_x
                    || tri_max_x < e_min_x
                    || e_max_y < tri_min_y
                    || tri_max_y < e_min_y);
                if overlaps {
                    ear_cache[i] = is_valid_convex_ear(&pts, i, orientation);
                }
            }
        }
    }

    // Fase 3: verificación final exacta y fail-closed de la propiedad de subconjunto.
    if pts.len() < 3 || pts.len() > MAX_FOG_MEMORY_POLYGON_VERTICES {
        return Vec::new();
    }
    let Some((final_orientation, final_area)) = polygon_signed_area_exact(&pts) else {
        return Vec::new();
    };
    if final_orientation != orientation
        || !final_area.is_finite()
        || final_area.abs() <= MIN_POLYGON_AREA
        || final_area.abs() > orig_area.abs() * (1.0 + 1e-12)
    {
        return Vec::new();
    }
    if polygon_has_self_intersection(&pts) {
        return Vec::new();
    }
    let sub_indexed: Vec<(DrawPoint, usize)> = pts.iter().cloned().zip(orig_indices).collect();
    if !polygon_is_subset_of_original_exact(&sub_indexed, &orig_clean, orientation) {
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

/// Comprueba de forma exacta (sin tolerancias en borde ni división) si `(px, py)` está dentro o sobre el borde de un polígono 2D.
pub fn is_point_in_polygon(px: f64, py: f64, points: &[DrawPoint]) -> bool {
    if !is_valid_point(px, py) || points.len() < 3 {
        return false;
    }
    let p = DrawPoint {
        x: normalize_zero(px),
        y: normalize_zero(py),
    };
    let n = points.len();
    for i in 0..n {
        let a = &points[i];
        let b = &points[(i + 1) % n];
        match point_on_segment_exact(&p, a, b) {
            Containment::Indeterminate => return false,
            Containment::InsideOrOnBoundary => return true,
            Containment::Outside => {}
        }
    }

    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let a = &points[i];
        let b = &points[j];
        if (a.y > p.y) != (b.y > p.y) {
            let (low, high) = if a.y < b.y { (a, b) } else { (b, a) };
            match orient2d_exact(low, high, &p) {
                OrientSign::Indeterminate => return false,
                OrientSign::Positive => inside = !inside,
                OrientSign::Zero => return true,
                OrientSign::Negative => {}
            }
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

    fn build_orig_clean_for_test(raw_points: &[DrawPoint]) -> Vec<DrawPoint> {
        let mut deduped: Vec<DrawPoint> = Vec::with_capacity(raw_points.len());
        for raw in raw_points {
            let pt = DrawPoint {
                x: normalize_zero(raw.x),
                y: normalize_zero(raw.y),
            };
            if deduped
                .last()
                .is_some_and(|prev| points_equal_exact(&pt, prev))
            {
                continue;
            }
            deduped.push(pt);
        }
        while deduped.len() > 2 && points_equal_exact(&deduped[0], &deduped[deduped.len() - 1]) {
            deduped.pop();
        }
        let n = deduped.len();
        let mut clean = Vec::with_capacity(n);
        for i in 0..n {
            let prev = clean.last().unwrap_or(&deduped[(i + n - 1) % n]);
            let curr = &deduped[i];
            let next = &deduped[(i + 1) % n];
            let keep = !(orient2d_exact(prev, curr, next) == OrientSign::Zero
                && strictly_between_collinear(prev, curr, next));
            if keep {
                clean.push(curr.clone());
            }
        }
        loop {
            if clean.len() <= 3 {
                break;
            }
            let mut changed = false;
            let last = clean.len() - 1;
            if orient2d_exact(&clean[last - 1], &clean[last], &clean[0]) == OrientSign::Zero
                && strictly_between_collinear(&clean[last - 1], &clean[last], &clean[0])
            {
                clean.pop();
                changed = true;
            }
            if clean.len() > 3 {
                let last = clean.len() - 1;
                if orient2d_exact(&clean[last], &clean[0], &clean[1]) == OrientSign::Zero
                    && strictly_between_collinear(&clean[last], &clean[0], &clean[1])
                {
                    clean.remove(0);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        clean
    }

    fn assert_strict_subset_of_original(simplified: &[DrawPoint], original: &[DrawPoint]) {
        assert!(simplified.len() >= 3);
        assert!(simplified.len() <= MAX_FOG_MEMORY_POLYGON_VERTICES);
        assert!(!polygon_has_self_intersection(simplified));

        let orig_clean = build_orig_clean_for_test(original);
        let (orientation, orig_area) =
            polygon_signed_area_exact(&orig_clean).expect("área exacta original válida");
        let (simp_orientation, simp_area) =
            polygon_signed_area_exact(simplified).expect("área exacta simplificada válida");
        assert_eq!(simp_orientation, orientation);
        assert!(simp_area.abs() <= orig_area.abs() * (1.0 + 1e-12));

        let mut indexed = Vec::with_capacity(simplified.len());
        for pt in simplified {
            let norm = DrawPoint {
                x: normalize_zero(pt.x),
                y: normalize_zero(pt.y),
            };
            assert!(
                is_point_in_polygon(norm.x, norm.y, original),
                "vértice simplificado ({}, {}) fuera del polígono original",
                norm.x,
                norm.y
            );
            let idx = orig_clean
                .iter()
                .position(|o| points_equal_exact(o, &norm))
                .expect("vértice simplificado debe pertenecer al original limpio");
            indexed.push((norm, idx));
        }

        assert!(
            polygon_is_subset_of_original_exact(&indexed, &orig_clean, orientation),
            "falló demostración exacta de propiedad de subconjunto"
        );

        let n = indexed.len();
        let m = orig_clean.len();
        for i in 0..n {
            let (ref a, idx_a) = indexed[i];
            let (ref b, idx_b) = indexed[(i + 1) % n];
            if (idx_a + 1) % m == idx_b {
                continue;
            }
            for step in 1..=8 {
                let t = step as f64 / 9.0;
                let mx = a.x + (b.x - a.x) * t;
                let my = a.y + (b.y - a.y) * t;
                assert!(
                    is_point_in_polygon(mx, my, original),
                    "punto interior de cuerda simplificada ({}, {}) fuera del original",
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
            ..Default::default()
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
            ..Default::default()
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
            ..Default::default()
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
            ..Default::default()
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
            ..Default::default()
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
                ..Default::default()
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
    fn exact_geometric_predicates_classify_extreme_near_collinear_magnitudes() {
        let a = DrawPoint { x: 0.0, y: 0.0 };
        let c = DrawPoint { x: 100.0, y: 0.0 };
        let exact_mid = DrawPoint { x: 50.0, y: 0.0 };
        assert_eq!(orient2d_exact(&a, &exact_mid, &c), OrientSign::Zero);

        let tiny_left = DrawPoint {
            x: 50.0,
            y: -2.0_f64.powi(-46),
        };
        let (sign_pos, det_pos) = orient2d_exact_detail(&a, &tiny_left, &c);
        assert_eq!(sign_pos, OrientSign::Positive);
        assert!(det_pos > 0.0);

        let tiny_concavity = DrawPoint {
            x: 50.0,
            y: 2.0_f64.powi(-46),
        };
        let (sign_neg, det_neg) = orient2d_exact_detail(&a, &tiny_concavity, &c);
        assert_eq!(sign_neg, OrientSign::Negative);
        assert!(det_neg < 0.0 && det_neg.abs() < 1e-11);

        let underflow_a = DrawPoint { x: 0.0, y: 0.0 };
        let underflow_b = DrawPoint {
            x: 1e-150,
            y: 1e-150,
        };
        let underflow_c = DrawPoint {
            x: 1e-150,
            y: 2e-150,
        };
        assert_eq!(
            orient2d_exact(&underflow_a, &underflow_b, &underflow_c),
            OrientSign::Indeterminate
        );
    }

    #[test]
    fn mandatory_1_close_consecutive_vertices_below_0001_with_angle_preserve_region() {
        // Caso 1a: <= 256 vértices con muesca cóncava de vértices separados < 0.001
        let poly_small = vec![
            DrawPoint { x: 0.0, y: 0.0 },
            DrawPoint { x: 49.9997, y: 0.0 },
            DrawPoint { x: 50.0, y: 0.0004 },
            DrawPoint { x: 50.0003, y: 0.0 },
            DrawPoint { x: 100.0, y: 0.0 },
            DrawPoint { x: 100.0, y: 50.0 },
            DrawPoint { x: 0.0, y: 50.0 },
        ];
        let simp_small = simplify_polygon_points(poly_small.clone());
        assert_eq!(simp_small.len(), poly_small.len());
        assert_strict_subset_of_original(&simp_small, &poly_small);
        assert!(!is_point_in_polygon(50.0, 0.0001, &poly_small));
        assert!(!is_point_in_polygon(50.0, 0.0001, &simp_small));
        assert!(is_point_in_polygon(50.0, 0.001, &simp_small));

        // Caso 1b: > 256 vértices con la misma muesca (< 0.001 entre vértices) + arco superior denso
        let mut poly_large = vec![
            DrawPoint { x: 0.0, y: 0.0 },
            DrawPoint { x: 49.9997, y: 0.0 },
            DrawPoint { x: 50.0, y: 0.0004 },
            DrawPoint { x: 50.0003, y: 0.0 },
            DrawPoint { x: 100.0, y: 0.0 },
        ];
        for i in 1..280 {
            let theta = (i as f64 / 280.0) * PI;
            poly_large.push(DrawPoint {
                x: 50.0 + 50.0 * theta.cos(),
                y: 50.0 * theta.sin(),
            });
        }
        let simp_large = simplify_polygon_points(poly_large.clone());
        assert_strict_subset_of_original(&simp_large, &poly_large);
        assert!(!is_point_in_polygon(50.0, 0.0001, &poly_large));
        assert!(!is_point_in_polygon(50.0, 0.0001, &simp_large));
        assert!(is_point_in_polygon(50.0, 1.0, &simp_large));

        // Caso 1c: cierre primero/último separado < 0.001 con desviación angular no debe colapsarse
        let wrap_poly = vec![
            DrawPoint { x: 0.0, y: 0.0 },
            DrawPoint { x: 50.0, y: 0.0 },
            DrawPoint { x: 50.0, y: 50.0 },
            DrawPoint { x: 0.0, y: 50.0 },
            DrawPoint {
                x: 0.0003,
                y: 0.0004,
            },
        ];
        let simp_wrap = simplify_polygon_points(wrap_poly.clone());
        assert_eq!(simp_wrap.len(), wrap_poly.len());
        assert_strict_subset_of_original(&simp_wrap, &wrap_poly);
        assert!(!is_point_in_polygon(0.0001, 0.0002, &simp_wrap));
        assert!(is_point_in_polygon(1.0, 1.0, &simp_wrap));
    }

    #[test]
    fn mandatory_2_micro_concavity_below_1e9_is_never_treated_as_convex() {
        // Concavidad cuyo determinante |orient2d| es 2^-40 (~9.09e-13 < 1e-9).
        let notch_y = 2.0_f64.powi(-40);
        let micro_mid_out = 2.0_f64.powi(-41);
        let mut poly = vec![
            DrawPoint { x: 0.0, y: 0.0 },
            DrawPoint { x: 49.5, y: 0.0 },
            DrawPoint {
                x: 50.0,
                y: notch_y,
            },
            DrawPoint { x: 50.5, y: 0.0 },
            DrawPoint { x: 100.0, y: 0.0 },
        ];
        assert!(orient2d_exact_detail(&poly[1], &poly[2], &poly[3]).1.abs() < 1e-9);
        for i in 1..270 {
            let theta = (i as f64 / 270.0) * PI;
            poly.push(DrawPoint {
                x: 50.0 + 50.0 * theta.cos(),
                y: 50.0 * theta.sin(),
            });
        }

        let simp = simplify_polygon_points(poly.clone());
        assert_strict_subset_of_original(&simp, &poly);
        assert!(
            simp.iter().any(|pt| points_equal_exact(
                pt,
                &DrawPoint {
                    x: 50.0,
                    y: notch_y
                }
            )),
            "vértice micro-cóncavo fue eliminado indebidamente"
        );
        assert!(!is_point_in_polygon(50.0, micro_mid_out, &poly));
        assert!(!is_point_in_polygon(50.0, micro_mid_out, &simp));
        assert!(is_point_in_polygon(50.0, 0.001, &simp));
    }

    #[test]
    fn mandatory_3_small_salient_delimiting_exterior_region() {
        // Saliente pequeña (< 1e-6 de altura) flanqueada por región exterior inmediatamente contigua.
        let salient_top = 100.0 + 2.0_f64.powi(-21);
        let exterior_flank_y = 100.0 + 2.0_f64.powi(-22);
        let base = vec![
            DrawPoint { x: 0.0, y: 0.0 },
            DrawPoint { x: 100.0, y: 0.0 },
            DrawPoint { x: 100.0, y: 100.0 },
            DrawPoint { x: 50.01, y: 100.0 },
            DrawPoint {
                x: 50.0,
                y: salient_top,
            },
            DrawPoint { x: 49.99, y: 100.0 },
            DrawPoint { x: 0.0, y: 100.0 },
        ];

        // Con <= 256 vértices conserva exactamente el vértice saliente sin redondearlo ni colapsarlo.
        let simp_exact = simplify_polygon_points(base.clone());
        assert_eq!(simp_exact.len(), base.len());
        assert_strict_subset_of_original(&simp_exact, &base);
        assert!(is_point_in_polygon(50.0, exterior_flank_y, &simp_exact));
        assert!(!is_point_in_polygon(50.008, exterior_flank_y, &simp_exact));
        assert!(!is_point_in_polygon(49.992, exterior_flank_y, &simp_exact));

        // Con > 256 vértices el subconjunto nunca puede revelar puntos exteriores que rodean la saliente.
        let mut many = Vec::with_capacity(285);
        for i in 0..280 {
            let theta = PI + (i as f64 / 280.0) * PI;
            many.push(DrawPoint {
                x: 50.0 + 50.0 * theta.cos(),
                y: 100.0 + 50.0 * theta.sin(),
            });
        }
        many.push(DrawPoint { x: 100.0, y: 100.0 });
        many.push(DrawPoint { x: 50.01, y: 100.0 });
        many.push(DrawPoint {
            x: 50.0,
            y: salient_top,
        });
        many.push(DrawPoint { x: 49.99, y: 100.0 });
        many.push(DrawPoint { x: 0.0, y: 100.0 });

        let simp_many = simplify_polygon_points(many.clone());
        assert_strict_subset_of_original(&simp_many, &many);
        for (ex, ey) in [
            (50.008, exterior_flank_y),
            (49.992, exterior_flank_y),
            (50.0, 100.0 + 2.0_f64.powi(-20)),
        ] {
            assert!(!is_point_in_polygon(ex, ey, &many));
            assert!(
                !is_point_in_polygon(ex, ey, &simp_many),
                "punto exterior ({}, {}) cercano a saliente quedó cubierto",
                ex,
                ey
            );
        }
        assert!(is_point_in_polygon(50.0, 99.0, &simp_many));
    }

    #[test]
    fn mandatory_4_near_duplicates_and_alternating_concavities() {
        let mut poly = Vec::new();
        let mut exterior_checks = Vec::new();

        // Fondo horizontal con múltiples vértices casi duplicados (< 0.001) y pequeñas concavidades alternadas
        poly.push(DrawPoint { x: 0.0, y: 0.0 });
        for i in 0..10 {
            let bx = 10.0 + (i as f64) * 8.0;
            poly.push(DrawPoint { x: bx, y: 0.0 });
            poly.push(DrawPoint {
                x: bx + 0.0003,
                y: 0.0005,
            });
            poly.push(DrawPoint {
                x: bx + 0.0006,
                y: 0.0,
            });
            exterior_checks.push((bx + 0.0003, 0.0002));
        }
        poly.push(DrawPoint { x: 100.0, y: 0.0 });

        // Parte superior con dientes/concavidades alternadas y vértices totales > 256
        let tooth_count = 135usize;
        for i in 0..=tooth_count {
            let theta = (i as f64 / tooth_count as f64) * PI;
            let r = if i % 2 == 0 { 50.0 } else { 44.0 };
            poly.push(DrawPoint {
                x: 50.0 + r * theta.cos(),
                y: 20.0 + r * theta.sin(),
            });
            if i % 2 == 1 {
                exterior_checks.push((50.0 + 47.0 * theta.cos(), 20.0 + 47.0 * theta.sin()));
            }
        }
        // Asegurar > 256 añadiendo arco convexo suave inferior adicional? Ya hay ~170, duplicamos densidad superior.
        assert!(poly.len() < 256);
        let mut poly_dense = Vec::new();
        poly_dense.push(DrawPoint { x: 0.0, y: 0.0 });
        for i in 0..12 {
            let bx = 6.0 + (i as f64) * 7.5;
            poly_dense.push(DrawPoint { x: bx, y: 0.0 });
            poly_dense.push(DrawPoint {
                x: bx + 0.0003,
                y: 0.0005,
            });
            poly_dense.push(DrawPoint {
                x: bx + 0.0006,
                y: 0.0,
            });
            exterior_checks.push((bx + 0.0003, 0.0002));
        }
        poly_dense.push(DrawPoint { x: 100.0, y: 0.0 });
        let teeth = 240usize;
        for i in 1..teeth {
            let theta = (i as f64 / teeth as f64) * PI;
            let r = if i % 2 == 0 { 50.0 } else { 45.0 };
            poly_dense.push(DrawPoint {
                x: 50.0 + r * theta.cos(),
                y: r * theta.sin(),
            });
            if i % 2 == 1 && i > 1 && i < teeth - 1 {
                exterior_checks.push((50.0 + 48.0 * theta.cos(), 48.0 * theta.sin()));
            }
        }
        assert!(poly_dense.len() > MAX_FOG_MEMORY_POLYGON_VERTICES);

        let simp = simplify_polygon_points(poly_dense.clone());
        assert_strict_subset_of_original(&simp, &poly_dense);
        assert!(is_point_in_polygon(50.0, 20.0, &simp));
        for (ex, ey) in exterior_checks {
            if !is_point_in_polygon(ex, ey, &poly_dense) {
                assert!(
                    !is_point_in_polygon(ex, ey, &simp),
                    "punto exterior ({}, {}) invadido tras simplificar concavidades/casi-duplicados",
                    ex,
                    ey
                );
            }
        }
    }

    #[test]
    fn mandatory_5_unsafely_simplifiable_polygon_fails_closed() {
        // Banda anular delgada simple de 1000 vértices (< 1500): solo puede podarse desde los extremos
        // hasta <= 256 vértices, lo que colapsa su área por debajo de MIN_POLYGON_AREA y falla cerrado.
        let n_arc = 500usize;
        let r_out = 100.00001;
        let r_in = 100.0;
        let mut thin_crescent = Vec::with_capacity(n_arc * 2);
        for i in 0..n_arc {
            let theta = (i as f64 / (n_arc - 1) as f64) * PI;
            thin_crescent.push(DrawPoint {
                x: 200.0 + r_out * theta.cos(),
                y: 200.0 + r_out * theta.sin(),
            });
        }
        for i in (0..n_arc).rev() {
            let theta = (i as f64 / (n_arc - 1) as f64) * PI;
            thin_crescent.push(DrawPoint {
                x: 200.0 + r_in * theta.cos(),
                y: 200.0 + r_in * theta.sin(),
            });
        }
        assert_eq!(thin_crescent.len(), 1000);
        assert!(!polygon_has_self_intersection(&thin_crescent));
        assert!(polygon_signed_area(&thin_crescent).abs() > MIN_POLYGON_AREA);
        assert!(simplify_polygon_points(thin_crescent.clone()).is_empty());

        let mut mem = Vec::new();
        assert!(
            merge_fog_memory_shapes(
                &mut mem,
                &[FogMemoryShape::Polygon {
                    points: thin_crescent,
                }],
            )
            .is_empty()
        );
        assert!(mem.is_empty());

        // Arco con base cóncava donde los >256 vértices sí permiten simplificar la cúpula superior
        // manteniendo intacto todo el hueco cóncavo inferior.
        let mut safe_arch = Vec::new();
        for i in 0..60 {
            let theta = PI - (i as f64 / 59.0) * PI;
            safe_arch.push(DrawPoint {
                x: 200.0 + 60.0 * theta.cos(),
                y: 200.0 + 40.0 * theta.sin(),
            });
        }
        for i in 1..230 {
            let theta = (i as f64 / 230.0) * PI;
            safe_arch.push(DrawPoint {
                x: 200.0 + 100.0 * theta.cos(),
                y: 200.0 + 100.0 * theta.sin(),
            });
        }
        let simp_arch = simplify_polygon_points(safe_arch.clone());
        assert_strict_subset_of_original(&simp_arch, &safe_arch);
        assert!(is_point_in_polygon(200.0, 270.0, &simp_arch));
        assert!(!is_point_in_polygon(200.0, 220.0, &simp_arch));
        assert!(!is_point_in_polygon(180.0, 215.0, &simp_arch));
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
            ..Default::default()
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
                ..Default::default()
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
            ..Default::default()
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
