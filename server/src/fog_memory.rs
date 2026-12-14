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
const DEDUP_DIST_EPS: f64 = 0.75;
const COLLINEAR_DIST_EPS: f64 = 0.5;
const SHAPE_MATCH_EPS: f64 = 1.0;

fn quantize_coord(v: f64) -> f64 {
    let q = (v / QUANT_STEP).round() * QUANT_STEP;
    if q == -0.0 { 0.0 } else { q }
}

fn quantize_point(pt: &DrawPoint) -> DrawPoint {
    DrawPoint {
        x: quantize_coord(pt.x),
        y: quantize_coord(pt.y),
    }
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
    if t.is_finite() && u.is_finite() && t >= 0.0 && (0.0..=1.0).contains(&u) {
        Some(t)
    } else {
        None
    }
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

    let mut opaque_walls: Vec<&Wall> = Vec::new();
    for wall in walls {
        if !wall_blocks_vision(wall) {
            continue;
        }
        if !is_valid_point(wall.x1, wall.y1) || !is_valid_point(wall.x2, wall.y2) {
            // Fail-closed si existe un muro bloqueante con coordenadas corruptas.
            return Vec::new();
        }
        opaque_walls.push(wall);
    }

    let is_cone = vision_angle_deg < 359.0;
    let center_rad = normalize_angle_rad(-FRAC_PI_2 + rotation_deg.to_radians());
    let half_arc = (vision_angle_deg.clamp(15.0, 359.0) * 0.5).to_radians();

    let mut raw_points: Vec<DrawPoint> = Vec::new();
    let r_pad = max_dist + 40.0;

    if is_cone {
        let steps = 28usize;
        let mut angles: Vec<f64> = Vec::with_capacity(steps + 1 + opaque_walls.len() * 6);
        for i in 0..=steps {
            let rel = -half_arc + (i as f64 / steps as f64) * (half_arc * 2.0);
            angles.push(rel);
        }
        for w in &opaque_walls {
            if (w.x1 - ox).hypot(w.y1 - oy) <= r_pad || (w.x2 - ox).hypot(w.y2 - oy) <= r_pad {
                for raw in [(w.y1 - oy).atan2(w.x1 - ox), (w.y2 - oy).atan2(w.x2 - ox)] {
                    let rel = normalize_angle_rad(raw - center_rad);
                    if rel.abs() < half_arc {
                        angles.push((rel - 0.0005).max(-half_arc));
                        angles.push(rel);
                        angles.push((rel + 0.0005).min(half_arc));
                    }
                }
            }
        }
        angles.sort_by(|a, b| a.total_cmp(b));

        raw_points.push(DrawPoint { x: ox, y: oy });
        for rel in angles {
            let abs_angle = center_rad + rel;
            let dx = abs_angle.cos();
            let dy = abs_angle.sin();
            let mut closest_t = max_dist;
            for w in &opaque_walls {
                if let Some(t) = ray_segment_intersection(ox, oy, dx, dy, w.x1, w.y1, w.x2, w.y2)
                    && t < closest_t
                {
                    closest_t = t;
                }
            }
            raw_points.push(DrawPoint {
                x: ox + dx * closest_t,
                y: oy + dy * closest_t,
            });
        }
    } else {
        let steps = 48usize;
        let mut angles: Vec<f64> = Vec::with_capacity(steps + opaque_walls.len() * 6);
        for i in 0..steps {
            angles.push((i as f64 / steps as f64) * 2.0 * PI - PI);
        }
        for w in &opaque_walls {
            if (w.x1 - ox).hypot(w.y1 - oy) <= r_pad || (w.x2 - ox).hypot(w.y2 - oy) <= r_pad {
                let a1 = (w.y1 - oy).atan2(w.x1 - ox);
                let a2 = (w.y2 - oy).atan2(w.x2 - ox);
                angles.push(a1 - 0.0005);
                angles.push(a1);
                angles.push(a1 + 0.0005);
                angles.push(a2 - 0.0005);
                angles.push(a2);
                angles.push(a2 + 0.0005);
            }
        }
        angles.sort_by(|a, b| a.total_cmp(b));

        for angle in angles {
            let dx = angle.cos();
            let dy = angle.sin();
            let mut closest_t = max_dist;
            for w in &opaque_walls {
                if let Some(t) = ray_segment_intersection(ox, oy, dx, dy, w.x1, w.y1, w.x2, w.y2)
                    && t < closest_t
                {
                    closest_t = t;
                }
            }
            raw_points.push(DrawPoint {
                x: ox + dx * closest_t,
                y: oy + dy * closest_t,
            });
        }
    }

    simplify_polygon_points(raw_points)
}

fn simplify_polygon_points(raw_points: Vec<DrawPoint>) -> Vec<DrawPoint> {
    let mut deduped: Vec<DrawPoint> = Vec::with_capacity(raw_points.len());
    for raw in raw_points {
        if !is_valid_point(raw.x, raw.y) {
            return Vec::new();
        }
        let q = quantize_point(&raw);
        if let Some(prev) = deduped.last()
            && (q.x - prev.x).hypot(q.y - prev.y) < DEDUP_DIST_EPS
        {
            continue;
        }
        deduped.push(q);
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

    // Eliminar vértices colineales conservando la forma exacta dentro de 0.5 px.
    let mut simplified: Vec<DrawPoint> = Vec::with_capacity(deduped.len());
    let n = deduped.len();
    for i in 0..n {
        let prev = simplified.last().unwrap_or(&deduped[(i + n - 1) % n]);
        let curr = &deduped[i];
        let next = &deduped[(i + 1) % n];
        let dist = point_to_segment_distance(curr.x, curr.y, prev.x, prev.y, next.x, next.y);
        if dist >= COLLINEAR_DIST_EPS || deduped.len() <= 3 {
            simplified.push(curr.clone());
        }
    }

    if simplified.len() < 3 {
        simplified = deduped;
    }

    if simplified.len() > MAX_FOG_MEMORY_POLYGON_VERTICES {
        let step = simplified.len() as f64 / MAX_FOG_MEMORY_POLYGON_VERTICES as f64;
        let mut capped = Vec::with_capacity(MAX_FOG_MEMORY_POLYGON_VERTICES);
        for i in 0..MAX_FOG_MEMORY_POLYGON_VERTICES {
            let idx = ((i as f64) * step).floor() as usize;
            capped.push(simplified[idx.min(simplified.len() - 1)].clone());
        }
        simplified = capped;
    }

    if simplified.len() < 3 {
        Vec::new()
    } else {
        simplified
    }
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
