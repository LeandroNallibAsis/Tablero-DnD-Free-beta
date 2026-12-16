use crate::protocol::{
    AmbientSettings, CharacterSheet, FogMemoryShape, GridConfig, MapPin, MapProp, MonsterTemplate,
    TimedEffect, Wall,
};

pub const MAX_COORD: f64 = 1_000_000.0;
pub const MAX_RADIUS: f64 = 100_000.0;
pub const MAX_HP: i32 = 1_000_000;
pub const MIN_AC: i32 = -50;
pub const MAX_AC: i32 = 100;
pub const MIN_INITIATIVE: i32 = -100;
pub const MAX_INITIATIVE: i32 = 1_000;
pub const MAX_TOKEN_SIZE: u32 = 20;
pub const MAX_AURA_RADIUS: u32 = 500;
pub const MAX_ECONOMY_AMOUNT: i32 = 10_000_000;
pub const MAX_WEIGHT: f64 = 100_000.0;
pub const MAX_BATCH_SIZE: usize = 200;
pub const MAX_DRAWING_POINTS: usize = 5_000;
pub const MAX_UVTT_WALLS: usize = 10_000;
pub const MAX_INVENTORY_ITEMS: usize = 500;
pub const MAX_ITEM_QTY: u32 = 1_000_000;
pub const MAX_LABEL_LEN: usize = 200;
pub const MAX_CHAT_LEN: usize = 4_000;
pub const MAX_TEXT_LEN: usize = 16_000;
pub const MAX_FOG_MEMORY_SHAPES: usize = 2_000;
pub const MAX_FOG_MEMORY_POLYGON_VERTICES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub code: &'static str,
    pub message: String,
}

impl ValidationError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self {
            code: "invalid_input",
            message: message.into(),
        }
    }

    pub fn with_code(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// Validates that `val` is finite (not NaN or ±Infinity) and inside `[min, max]`.
pub fn validate_finite_range(
    val: f64,
    min: f64,
    max: f64,
    field: &str,
) -> Result<f64, ValidationError> {
    if !val.is_finite() {
        return Err(ValidationError::invalid(format!(
            "El campo '{}' debe ser un número finito válido.",
            field
        )));
    }
    if val < min || val > max {
        return Err(ValidationError::invalid(format!(
            "El campo '{}' está fuera del rango permitido ({}..={}).",
            field, min, max
        )));
    }
    Ok(val)
}

/// Validates 2D coordinates `(x, y)` for finiteness and world bounds.
pub fn validate_coord(x: f64, y: f64) -> Result<(), ValidationError> {
    validate_finite_range(x, -MAX_COORD, MAX_COORD, "x")?;
    validate_finite_range(y, -MAX_COORD, MAX_COORD, "y")?;
    Ok(())
}

/// Validates that text is non-empty after trimming and does not exceed `max_len` bytes.
pub fn validate_non_empty_text(
    s: &str,
    max_len: usize,
    field: &str,
) -> Result<(), ValidationError> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::invalid(format!(
            "El campo '{}' no puede estar vacío.",
            field
        )));
    }
    if s.len() > max_len {
        return Err(ValidationError::invalid(format!(
            "El campo '{}' excede el máximo de {} caracteres.",
            field, max_len
        )));
    }
    Ok(())
}

/// Validates optional/nullable text length without requiring it to be non-empty.
pub fn validate_text_len(s: &str, max_len: usize, field: &str) -> Result<(), ValidationError> {
    if s.len() > max_len {
        return Err(ValidationError::invalid(format!(
            "El campo '{}' excede el máximo de {} caracteres.",
            field, max_len
        )));
    }
    Ok(())
}

pub fn validate_layer(layer: &str) -> Result<(), ValidationError> {
    let trimmed = layer.trim();
    if trimmed.is_empty()
        || matches!(
            trimmed.to_ascii_lowercase().as_str(),
            "floor" | "furniture" | "rivals" | "tokens" | "environment" | "roofs" | "gm"
        )
    {
        Ok(())
    } else {
        Err(ValidationError::invalid(format!(
            "Capa '{}' no reconocida.",
            trimmed
        )))
    }
}

pub fn validate_team(team: &str) -> Result<(), ValidationError> {
    let trimmed = team.trim();
    if matches!(
        trimmed.to_ascii_lowercase().as_str(),
        "players" | "rivals" | "neutral" | "allies" | "npcs"
    ) {
        Ok(())
    } else {
        Err(ValidationError::invalid(format!(
            "Bando '{}' no reconocido.",
            trimmed
        )))
    }
}

pub fn validate_display_2d(v: &str) -> Result<(), ValidationError> {
    let trimmed = v.trim();
    if matches!(trimmed.to_ascii_lowercase().as_str(), "circle" | "image") {
        Ok(())
    } else {
        Err(ValidationError::invalid(
            "Modo de visualización 2D inválido.",
        ))
    }
}

pub fn validate_display_3d(v: &str) -> Result<(), ValidationError> {
    let trimmed = v.trim();
    if matches!(
        trimmed.to_ascii_lowercase().as_str(),
        "standee" | "flat" | "model3d"
    ) {
        Ok(())
    } else {
        Err(ValidationError::invalid(
            "Modo de visualización 3D inválido.",
        ))
    }
}

pub fn validate_timed_effects(effects: &[TimedEffect]) -> Result<(), ValidationError> {
    if effects.len() > 100 {
        return Err(ValidationError::invalid(
            "Demasiados efectos temporales en un mismo token.",
        ));
    }
    for eff in effects {
        validate_non_empty_text(&eff.name, MAX_LABEL_LEN, "effect.name")?;
        if eff.rounds_left > 10_000 {
            return Err(ValidationError::invalid(
                "La duración del efecto temporal excede el límite permitido.",
            ));
        }
    }
    Ok(())
}

pub fn validate_character_sheet(sheet: &CharacterSheet) -> Result<(), ValidationError> {
    if !(1..=30).contains(&sheet.level) {
        return Err(ValidationError::invalid(
            "El nivel del personaje debe estar entre 1 y 30.",
        ));
    }
    if !(4..=20).contains(&sheet.hit_die) {
        return Err(ValidationError::invalid(
            "El dado de golpe debe estar entre d4 y d20.",
        ));
    }
    for (name, val) in [
        ("str", sheet.str),
        ("dex", sheet.dex),
        ("con", sheet.con),
        ("int", sheet.int),
        ("wis", sheet.wis),
        ("cha", sheet.cha),
    ] {
        if !(0..=50).contains(&val) {
            return Err(ValidationError::invalid(format!(
                "La característica '{}' debe estar entre 0 y 50.",
                name
            )));
        }
    }
    if !(0..=1_000).contains(&sheet.speed) {
        return Err(ValidationError::invalid(
            "La velocidad debe estar entre 0 y 1000 pies.",
        ));
    }
    if !(-10..=20).contains(&sheet.proficiency) {
        return Err(ValidationError::invalid(
            "El bonificador de competencia está fuera de rango.",
        ));
    }
    if !(-10..=100).contains(&sheet.armor_base_ac) {
        return Err(ValidationError::invalid("La CA base está fuera de rango."));
    }
    if sheet.spell_points_current < 0
        || sheet.spell_points_max < 0
        || sheet.spell_points_current > 10_000
        || sheet.spell_points_max > 10_000
    {
        return Err(ValidationError::invalid(
            "Los puntos de conjuro están fuera de rango.",
        ));
    }
    if sheet.resources.len() > 100 {
        return Err(ValidationError::invalid(
            "Demasiados recursos de clase en la ficha.",
        ));
    }
    for res in &sheet.resources {
        if res.current < 0 || res.max < 0 || res.current > 10_000 || res.max > 10_000 {
            return Err(ValidationError::invalid(
                "Los valores de recurso de clase están fuera de rango.",
            ));
        }
    }
    if sheet.inventory.len() > MAX_INVENTORY_ITEMS {
        return Err(ValidationError::invalid(
            "El inventario excede el límite permitido de objetos.",
        ));
    }
    for item in &sheet.inventory {
        validate_text_len(&item.name, MAX_LABEL_LEN, "inventory.name")?;
        if item.quantity > MAX_ITEM_QTY {
            return Err(ValidationError::invalid(
                "Cantidad de objeto de inventario fuera de rango.",
            ));
        }
        validate_finite_range(item.weight, 0.0, MAX_WEIGHT, "inventory.weight")?;
    }
    for (coin, val) in [
        ("cp", sheet.currency.cp),
        ("sp", sheet.currency.sp),
        ("ep", sheet.currency.ep),
        ("gp", sheet.currency.gp),
        ("pp", sheet.currency.pp),
    ] {
        if val < 0 || val > MAX_ECONOMY_AMOUNT {
            return Err(ValidationError::invalid(format!(
                "La moneda '{}' no puede ser negativa ni exceder el límite.",
                coin
            )));
        }
    }
    if sheet.companions.len() > 50 {
        return Err(ValidationError::invalid(
            "Demasiados compañeros en la ficha.",
        ));
    }
    for comp in &sheet.companions {
        validate_non_empty_text(&comp.name, MAX_LABEL_LEN, "companion.name")?;
        if comp.hp < 0
            || comp.max_hp < 1
            || comp.hp > MAX_HP
            || comp.max_hp > MAX_HP
            || !(MIN_AC..=MAX_AC).contains(&comp.ac)
            || comp.size == 0
            || comp.size > MAX_TOKEN_SIZE
        {
            return Err(ValidationError::invalid(
                "Estadísticas de compañero fuera de rango.",
            ));
        }
    }
    if sheet.actions.len() > 100 {
        return Err(ValidationError::invalid("Demasiadas acciones en la ficha."));
    }
    for act in &sheet.actions {
        validate_text_len(&act.name, MAX_LABEL_LEN, "action.name")?;
        if !(-50..=100).contains(&act.attack_bonus) || act.multiattack_reps > 20 {
            return Err(ValidationError::invalid(
                "Bonificador de ataque o repeticiones fuera de rango.",
            ));
        }
    }
    Ok(())
}

pub fn validate_grid(grid: &GridConfig) -> Result<(), ValidationError> {
    validate_finite_range(grid.size, 10.0, 500.0, "grid.size")?;
    validate_finite_range(grid.offset_x, -MAX_COORD, MAX_COORD, "grid.offset_x")?;
    validate_finite_range(grid.offset_y, -MAX_COORD, MAX_COORD, "grid.offset_y")?;
    validate_finite_range(grid.alpha, 0.0, 1.0, "grid.alpha")?;
    validate_finite_range(grid.map_cols, 0.0, 500.0, "grid.map_cols")?;
    validate_finite_range(grid.map_rows, 0.0, 500.0, "grid.map_rows")?;
    if !grid.diagonal_rule.trim().is_empty()
        && !matches!(
            grid.diagonal_rule.trim(),
            "free" | "dnd5e" | "euclidean" | "manhattan"
        )
    {
        return Err(ValidationError::invalid(
            "Regla diagonal de cuadrícula inválida.",
        ));
    }
    if !grid.snap_mode.trim().is_empty()
        && !matches!(grid.snap_mode.trim(), "center" | "corners" | "free")
    {
        return Err(ValidationError::invalid(
            "Modo de ajuste de cuadrícula inválido.",
        ));
    }
    Ok(())
}

pub fn validate_wall(
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    kind: &str,
) -> Result<(), ValidationError> {
    validate_coord(x1, y1)?;
    validate_coord(x2, y2)?;
    if (x2 - x1).hypot(y2 - y1) <= 1e-6 {
        return Err(ValidationError::invalid(
            "El segmento de muro debe tener longitud mayor a cero.",
        ));
    }
    let k = kind.trim();
    if !matches!(
        k,
        "wall" | "door" | "window" | "invisible" | "ethereal" | "terrain"
    ) {
        return Err(ValidationError::invalid("Tipo de muro o puerta inválido."));
    }
    Ok(())
}

/// Normaliza invariantes de estado en un muro o puerta (`locked` implica cerrada,
/// `!secret` implica `!revealed`, y los muros/ventanas no-puerta no quedan abiertos ni bloqueados).
pub fn normalize_wall_state(w: &mut Wall) {
    w.kind = w.kind.trim().to_ascii_lowercase();
    if w.kind == "window" {
        w.secret = false;
        w.revealed = false;
    }
    if w.kind != "door" {
        w.open = false;
        w.locked = false;
    }
    if w.locked {
        w.open = false;
    }
    if !w.secret {
        w.revealed = false;
    }
}

pub fn validate_ambience(amb: &AmbientSettings) -> Result<(), ValidationError> {
    validate_finite_range(amb.sun_angle, 0.0, 360.0, "ambience.sun_angle")?;
    validate_finite_range(amb.light_intensity, 0.0, 10.0, "ambience.light_intensity")?;
    validate_finite_range(amb.rain_pct, 0.0, 100.0, "ambience.rain_pct")?;
    validate_finite_range(amb.snow_pct, 0.0, 100.0, "ambience.snow_pct")?;
    validate_finite_range(amb.wind_speed, 0.0, 100.0, "ambience.wind_speed")?;
    validate_finite_range(amb.fog_density, 0.0, 100.0, "ambience.fog_density")?;
    validate_non_empty_text(&amb.light_preset, 64, "ambience.light_preset")?;
    validate_non_empty_text(&amb.weather_preset, 64, "ambience.weather_preset")?;
    validate_non_empty_text(&amb.sky_preset, 64, "ambience.sky_preset")?;
    Ok(())
}

pub fn validate_prop(prop: &MapProp) -> Result<(), ValidationError> {
    validate_non_empty_text(&prop.label, MAX_LABEL_LEN, "prop.label")?;
    validate_coord(prop.x, prop.y)?;
    validate_finite_range(prop.width, 1.0, MAX_RADIUS, "prop.width")?;
    validate_finite_range(prop.height, 1.0, MAX_RADIUS, "prop.height")?;
    validate_finite_range(prop.rotation, -36_000.0, 36_000.0, "prop.rotation")?;
    validate_finite_range(prop.light_radius, 0.0, MAX_RADIUS, "prop.light_radius")?;
    validate_layer(&prop.layer)?;
    Ok(())
}

pub fn validate_pin(pin: &MapPin) -> Result<(), ValidationError> {
    validate_coord(pin.x, pin.y)?;
    validate_non_empty_text(&pin.title, MAX_LABEL_LEN, "pin.title")?;
    validate_text_len(&pin.notes, MAX_TEXT_LEN, "pin.notes")?;
    Ok(())
}

pub fn validate_template(
    kind: &str,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
) -> Result<(), ValidationError> {
    validate_coord(x1, y1)?;
    validate_coord(x2, y2)?;
    if !matches!(kind.trim(), "circle" | "cone" | "cube" | "line_aoe") {
        return Err(ValidationError::invalid("Tipo de plantilla AoE inválido."));
    }
    Ok(())
}

pub fn validate_drawing(
    kind: &str,
    points: &[(f64, f64)],
    x: f64,
    y: f64,
    text: &str,
    layer: &str,
) -> Result<(), ValidationError> {
    if !matches!(kind.trim(), "freehand" | "text") {
        return Err(ValidationError::invalid("Tipo de dibujo inválido."));
    }
    validate_coord(x, y)?;
    if points.len() > MAX_DRAWING_POINTS {
        return Err(ValidationError::invalid(
            "El trazo excede el máximo de puntos permitido.",
        ));
    }
    for &(px, py) in points {
        validate_coord(px, py)?;
    }
    validate_text_len(text, MAX_TEXT_LEN, "drawing.text")?;
    validate_layer(layer)?;
    Ok(())
}

pub fn validate_fog_memory_shape(shape: &FogMemoryShape) -> Result<(), ValidationError> {
    match shape {
        FogMemoryShape::Circle { x, y, r } => {
            validate_coord(*x, *y)?;
            validate_finite_range(*r, 1.0, MAX_RADIUS, "r")?;
            Ok(())
        }
        FogMemoryShape::Polygon { points } => {
            if points.len() < 3 || points.len() > MAX_FOG_MEMORY_POLYGON_VERTICES {
                return Err(ValidationError::invalid(format!(
                    "El polígono de memoria debe tener entre 3 y {} vértices.",
                    MAX_FOG_MEMORY_POLYGON_VERTICES
                )));
            }
            for pt in points {
                validate_coord(pt.x, pt.y)?;
            }
            Ok(())
        }
    }
}

pub fn validate_fog_memory_shapes(shapes: &[FogMemoryShape]) -> Result<(), ValidationError> {
    if shapes.len() > MAX_FOG_MEMORY_SHAPES {
        return Err(ValidationError::invalid(format!(
            "La memoria explorada excede el máximo de {} formas.",
            MAX_FOG_MEMORY_SHAPES
        )));
    }
    for shape in shapes {
        validate_fog_memory_shape(shape)?;
    }
    Ok(())
}

pub fn validate_monster(m: &MonsterTemplate) -> Result<(), ValidationError> {
    validate_non_empty_text(&m.name, MAX_LABEL_LEN, "monster.name")?;
    if m.size == 0 || m.size > MAX_TOKEN_SIZE {
        return Err(ValidationError::invalid(
            "El tamaño de la criatura está fuera de rango.",
        ));
    }
    if m.hp_avg < 1 || m.hp_avg > MAX_HP {
        return Err(ValidationError::invalid(
            "Los PG promedio de la criatura están fuera de rango.",
        ));
    }
    if !(MIN_AC..=MAX_AC).contains(&m.ac) {
        return Err(ValidationError::invalid(
            "La CA de la criatura está fuera de rango.",
        ));
    }
    if !(0..=1_000).contains(&m.speed) || !(0..=1_000).contains(&m.darkvision_ft) {
        return Err(ValidationError::invalid(
            "La velocidad o visión oscura están fuera de rango.",
        ));
    }
    for val in [m.str, m.dex, m.con, m.int, m.wis, m.cha] {
        if !(0..=50).contains(&val) {
            return Err(ValidationError::invalid(
                "Las características de la criatura deben estar entre 0 y 50.",
            ));
        }
    }
    Ok(())
}

fn orient2d(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64) -> f64 {
    (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
}

fn on_segment(ax: f64, ay: f64, bx: f64, by: f64, px: f64, py: f64, eps: f64) -> bool {
    px >= ax.min(bx) - eps
        && px <= ax.max(bx) + eps
        && py >= ay.min(by) - eps
        && py <= ay.max(by) + eps
}

/// Checks if two closed 2D segments `[A, B]` and `[C, D]` intersect or overlap.
pub fn segments_intersect(
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    cx: f64,
    cy: f64,
    dx: f64,
    dy: f64,
) -> bool {
    const EPS: f64 = 1e-6;
    if ax.max(bx) + EPS < cx.min(dx)
        || cx.max(dx) + EPS < ax.min(bx)
        || ay.max(by) + EPS < cy.min(dy)
        || cy.max(dy) + EPS < ay.min(by)
    {
        return false;
    }

    let o1 = orient2d(ax, ay, bx, by, cx, cy);
    let o2 = orient2d(ax, ay, bx, by, dx, dy);
    let o3 = orient2d(cx, cy, dx, dy, ax, ay);
    let o4 = orient2d(cx, cy, dx, dy, bx, by);

    if ((o1 > EPS && o2 < -EPS) || (o1 < -EPS && o2 > EPS))
        && ((o3 > EPS && o4 < -EPS) || (o3 < -EPS && o4 > EPS))
    {
        return true;
    }
    if o1.abs() <= EPS && on_segment(ax, ay, bx, by, cx, cy, EPS) {
        return true;
    }
    if o2.abs() <= EPS && on_segment(ax, ay, bx, by, dx, dy, EPS) {
        return true;
    }
    if o3.abs() <= EPS && on_segment(cx, cy, dx, dy, ax, ay, EPS) {
        return true;
    }
    if o4.abs() <= EPS && on_segment(cx, cy, dx, dy, bx, by, EPS) {
        return true;
    }
    false
}

/// Returns `true` if movement from `(ax, ay)` to `(bx, by)` crosses any blocking wall/window/closed door.
pub fn movement_blocked_by_walls(ax: f64, ay: f64, bx: f64, by: f64, walls: &[Wall]) -> bool {
    if (bx - ax).hypot(by - ay) <= 1e-6 {
        return false;
    }
    walls.iter().any(|w| {
        let blocks = (w.secret && !w.revealed)
            || w.kind == "wall"
            || w.kind == "window"
            || (w.kind == "door" && !w.open);
        blocks && segments_intersect(ax, ay, bx, by, w.x1, w.y1, w.x2, w.y2)
    })
}

/// Parses `/w <target> <message>` or `/whisper <target> <message>` commands.
/// Supports quoted target names (`"Nombre Con Espacios"`).
/// Returns `Ok(None)` when `text` is not a whisper command.
pub fn parse_whisper_command(text: &str) -> Result<Option<(&str, &str)>, ValidationError> {
    let trimmed = text.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = if lower == "/w" || lower == "/whisper" {
        return Err(ValidationError::with_code(
            "invalid_whisper",
            "Uso: /w <destinatario> <mensaje>.",
        ));
    } else if let Some(after) = trimmed
        .strip_prefix("/w ")
        .or_else(|| trimmed.strip_prefix("/W "))
    {
        after.trim_start()
    } else if trimmed.len() > 9 && lower.starts_with("/whisper ") {
        trimmed[9..].trim_start()
    } else if let Some(after) = trimmed
        .strip_prefix("/w\t")
        .or_else(|| trimmed.strip_prefix("/W\t"))
    {
        after.trim_start()
    } else {
        return Ok(None);
    };

    if rest.is_empty() {
        return Err(ValidationError::with_code(
            "invalid_whisper",
            "Uso: /w <destinatario> <mensaje>.",
        ));
    }

    let (target, msg) = if let Some(after_quote) = rest.strip_prefix('"') {
        let Some(end_idx) = after_quote.find('"') else {
            return Err(ValidationError::with_code(
                "invalid_whisper",
                "Falta comilla de cierre en el destinatario del susurro.",
            ));
        };
        let target = after_quote[..end_idx].trim();
        let body = after_quote[end_idx + 1..].trim();
        (target, body)
    } else {
        match rest.split_once(char::is_whitespace) {
            Some((t, b)) => (t.trim(), b.trim()),
            None => (rest.trim(), ""),
        }
    };

    if target.is_empty() || msg.is_empty() {
        return Err(ValidationError::with_code(
            "invalid_whisper",
            "Uso: /w <destinatario> <mensaje>.",
        ));
    }

    Ok(Some((target, msg)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ClientMessage;

    #[test]
    fn finite_range_rejects_nan_infinity_and_out_of_bounds() {
        assert!(validate_finite_range(f64::NAN, 0.0, 100.0, "x").is_err());
        assert!(validate_finite_range(f64::INFINITY, 0.0, 100.0, "x").is_err());
        assert!(validate_finite_range(f64::NEG_INFINITY, -100.0, 100.0, "x").is_err());
        assert!(validate_finite_range(-0.1, 0.0, 100.0, "x").is_err());
        assert!(validate_finite_range(100.1, 0.0, 100.0, "x").is_err());
        assert_eq!(validate_finite_range(0.0, 0.0, 100.0, "x").unwrap(), 0.0);
        assert_eq!(
            validate_finite_range(100.0, 0.0, 100.0, "x").unwrap(),
            100.0
        );
    }

    #[test]
    fn update_token_double_option_distinguishes_omitted_null_and_value() {
        let omitted: ClientMessage =
            serde_json::from_str(r#"{"type":"update_token","id":"t1"}"#).unwrap();
        match omitted {
            ClientMessage::UpdateToken {
                initiative,
                avatar,
                owner,
                model_id,
                ..
            } => {
                assert_eq!(initiative, None);
                assert_eq!(avatar, None);
                assert_eq!(owner, None);
                assert_eq!(model_id, None);
            }
            _ => panic!("variante inesperada"),
        }

        let nulled: ClientMessage = serde_json::from_str(
            r#"{"type":"update_token","id":"t1","initiative":null,"avatar":null,"owner":null,"model_id":null}"#,
        )
        .unwrap();
        match nulled {
            ClientMessage::UpdateToken {
                initiative,
                avatar,
                owner,
                model_id,
                ..
            } => {
                assert_eq!(initiative, Some(None));
                assert_eq!(avatar, Some(None));
                assert_eq!(owner, Some(None));
                assert_eq!(model_id, Some(None));
            }
            _ => panic!("variante inesperada"),
        }

        let valued: ClientMessage = serde_json::from_str(
            r#"{"type":"update_token","id":"t1","initiative":17,"avatar":"/a.png","owner":"p1","model_id":"dragon"}"#,
        )
        .unwrap();
        match valued {
            ClientMessage::UpdateToken {
                initiative,
                avatar,
                owner,
                model_id,
                ..
            } => {
                assert_eq!(initiative, Some(Some(17)));
                assert_eq!(avatar, Some(Some("/a.png".to_string())));
                assert_eq!(owner, Some(Some("p1".to_string())));
                assert_eq!(model_id, Some(Some("dragon".to_string())));
            }
            _ => panic!("variante inesperada"),
        }
    }

    #[test]
    fn wall_collision_blocks_solid_wall_and_closed_door_but_allows_open_door() {
        let wall = Wall {
            id: "w1".into(),
            x1: 100.0,
            y1: 0.0,
            x2: 100.0,
            y2: 200.0,
            kind: "wall".into(),
            open: false,
            ..Default::default()
        };
        assert!(movement_blocked_by_walls(
            50.0,
            100.0,
            150.0,
            100.0,
            std::slice::from_ref(&wall)
        ));
        assert!(!movement_blocked_by_walls(
            50.0,
            100.0,
            80.0,
            100.0,
            std::slice::from_ref(&wall)
        ));

        let closed_door = Wall {
            kind: "door".into(),
            open: false,
            ..wall.clone()
        };
        assert!(movement_blocked_by_walls(
            50.0,
            100.0,
            150.0,
            100.0,
            std::slice::from_ref(&closed_door)
        ));

        let open_door = Wall {
            kind: "door".into(),
            open: true,
            ..wall
        };
        assert!(!movement_blocked_by_walls(
            50.0,
            100.0,
            150.0,
            100.0,
            std::slice::from_ref(&open_door)
        ));
    }

    #[test]
    fn normalize_wall_state_enforces_invariants_and_secret_blocks_movement() {
        let mut locked_open = Wall {
            id: "d-lock".into(),
            x1: 100.0,
            y1: 0.0,
            x2: 100.0,
            y2: 200.0,
            kind: " Door ".into(),
            open: true,
            locked: true,
            secret: false,
            revealed: true,
        };
        crate::validation::normalize_wall_state(&mut locked_open);
        assert_eq!(locked_open.kind, "door");
        assert!(!locked_open.open);
        assert!(locked_open.locked);
        assert!(!locked_open.revealed);

        let mut win = Wall {
            kind: "window".into(),
            open: true,
            locked: true,
            secret: true,
            revealed: true,
            ..locked_open.clone()
        };
        crate::validation::normalize_wall_state(&mut win);
        assert!(!win.open);
        assert!(!win.locked);
        assert!(!win.secret);
        assert!(!win.revealed);

        // Puerta secreta no revelada siempre bloquea movimiento aunque tenga open=true
        let unrevealed_open_secret = Wall {
            kind: "door".into(),
            open: true,
            locked: false,
            secret: true,
            revealed: false,
            ..locked_open
        };
        assert!(movement_blocked_by_walls(
            50.0,
            100.0,
            150.0,
            100.0,
            &[unrevealed_open_secret]
        ));
    }

    #[test]
    fn whisper_parser_handles_plain_quoted_and_malformed_commands() {
        assert_eq!(parse_whisper_command("Hola mesa"), Ok(None));
        assert_eq!(
            parse_whisper_command("/w JugadorB Hola secreto"),
            Ok(Some(("JugadorB", "Hola secreto")))
        );
        assert_eq!(
            parse_whisper_command("/WHISPER \"El Bardo\" Toca algo"),
            Ok(Some(("El Bardo", "Toca algo")))
        );
        assert!(parse_whisper_command("/w").is_err());
        assert!(parse_whisper_command("/w JugadorB").is_err());
        assert!(parse_whisper_command("/w \"Sin cerrar hola").is_err());
    }

    #[test]
    fn fog_memory_shape_validation_rejects_invalid_geometry() {
        use crate::protocol::DrawPoint;

        assert!(
            validate_fog_memory_shape(&FogMemoryShape::Circle {
                x: f64::NAN,
                y: 100.0,
                r: 50.0,
            })
            .is_err()
        );
        assert!(
            validate_fog_memory_shape(&FogMemoryShape::Circle {
                x: 100.0,
                y: f64::INFINITY,
                r: 50.0,
            })
            .is_err()
        );
        assert!(
            validate_fog_memory_shape(&FogMemoryShape::Circle {
                x: 100.0,
                y: 100.0,
                r: 0.5,
            })
            .is_err()
        );
        assert!(
            validate_fog_memory_shape(&FogMemoryShape::Polygon {
                points: vec![DrawPoint { x: 0.0, y: 0.0 }, DrawPoint { x: 10.0, y: 0.0 }],
            })
            .is_err()
        );

        let too_many_pts = (0..=MAX_FOG_MEMORY_POLYGON_VERTICES)
            .map(|i| DrawPoint {
                x: i as f64,
                y: (i % 2) as f64,
            })
            .collect();
        assert!(
            validate_fog_memory_shape(&FogMemoryShape::Polygon {
                points: too_many_pts
            })
            .is_err()
        );

        assert!(
            validate_fog_memory_shape(&FogMemoryShape::Polygon {
                points: vec![
                    DrawPoint { x: 0.0, y: 0.0 },
                    DrawPoint { x: 50.0, y: 0.0 },
                    DrawPoint { x: 50.0, y: 50.0 },
                ],
            })
            .is_ok()
        );
    }
}
