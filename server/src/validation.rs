use std::collections::HashSet;

use crate::protocol::{
    AmbientSettings, CharacterSheet, FogReveal, GridConfig, LootItemInput, MapDrawing, MapPin,
    MapProp, MonsterTemplate, PinnedTemplate, SpawnEntry, TimedEffect, TokenMove, Wall,
};

pub const COORD_MIN: f64 = -100_000.0;
pub const COORD_MAX: f64 = 100_000.0;
pub const ZOOM_MIN: f64 = 0.05;
pub const ZOOM_MAX: f64 = 20.0;
pub const GRID_SIZE_MIN: f64 = 10.0;
pub const GRID_SIZE_MAX: f64 = 512.0;
pub const GRID_MAP_DIM_MAX: f64 = 500.0;
pub const FOG_RADIUS_MIN: f64 = 1.0;
pub const FOG_RADIUS_MAX: f64 = 20_000.0;
pub const VISION_LIGHT_MAX: f64 = 20_000.0;
pub const ROTATION_MIN: f64 = -3600.0;
pub const ROTATION_MAX: f64 = 3600.0;
pub const VISION_ANGLE_MIN: f64 = 15.0;
pub const VISION_ANGLE_MAX: f64 = 360.0;
pub const PROP_DIM_MIN: f64 = 1.0;
pub const PROP_DIM_MAX: f64 = 20_000.0;
pub const TOKEN_SIZE_MIN: u32 = 1;
pub const TOKEN_SIZE_MAX: u32 = 6;
pub const HP_MAX_ALLOWED: i32 = 100_000;
pub const AC_MAX_ALLOWED: i32 = 100;
pub const INITIATIVE_MIN: i32 = -100;
pub const INITIATIVE_MAX: i32 = 100;
pub const AURA_RADIUS_MAX: u32 = 500;
pub const CURRENCY_MAX: i32 = 10_000_000;
pub const ITEM_QTY_MAX: u32 = 100_000;
pub const ITEM_WEIGHT_MAX: f64 = 100_000.0;
pub const SHOP_PRICE_MAX: i32 = 1_000_000;
pub const XP_MAX: u32 = 100_000_000;
pub const XP_AWARD_MAX: u32 = 1_000_000;
pub const MAX_UVTT_WALLS: usize = 10_000;
pub const MAX_DRAWING_POINTS: usize = 10_000;
pub const MAX_TIMED_EFFECTS: usize = 200;
pub const MAX_SPAWN_PER_ENTRY: u32 = 24;
pub const MAX_SPAWN_TOTAL: u32 = 100;
pub const MAX_LOOT_RECIPIENTS: usize = 100;
pub const MAX_LOOT_ITEMS: usize = 100;
pub const MAX_ITEM_NAME_LEN: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShopCatalogItem {
    pub name: &'static str,
    pub price_gp: i32,
    pub weight: f64,
}

pub const SHOP_CATALOG: &[ShopCatalogItem] = &[
    ShopCatalogItem {
        name: "Poción de Curación (2d4+2)",
        price_gp: 50,
        weight: 0.5,
    },
    ShopCatalogItem {
        name: "Antorcha",
        price_gp: 1,
        weight: 1.0,
    },
    ShopCatalogItem {
        name: "Cuerda de Cáñamo (50 ft)",
        price_gp: 1,
        weight: 10.0,
    },
    ShopCatalogItem {
        name: "Raciones (1 día)",
        price_gp: 1,
        weight: 2.0,
    },
    ShopCatalogItem {
        name: "Herramientas de Ladrón",
        price_gp: 25,
        weight: 1.0,
    },
    ShopCatalogItem {
        name: "Escudo (+2 CA)",
        price_gp: 10,
        weight: 6.0,
    },
    ShopCatalogItem {
        name: "Armadura de Cuero",
        price_gp: 10,
        weight: 10.0,
    },
    ShopCatalogItem {
        name: "Cota de Mallas",
        price_gp: 75,
        weight: 55.0,
    },
    ShopCatalogItem {
        name: "Espada Larga",
        price_gp: 15,
        weight: 3.0,
    },
    ShopCatalogItem {
        name: "Arco Largo",
        price_gp: 50,
        weight: 2.0,
    },
];

pub fn lookup_shop_catalog_item(name: &str) -> Option<&'static ShopCatalogItem> {
    let normalized = name.trim().to_lowercase();
    SHOP_CATALOG
        .iter()
        .find(|item| item.name.to_lowercase() == normalized)
}

pub fn validate_finite_range(
    value: f64,
    min: f64,
    max: f64,
    err: &'static str,
) -> Result<f64, &'static str> {
    if !value.is_finite() || value < min || value > max {
        return Err(err);
    }
    Ok(value)
}

pub fn validate_coord(value: f64) -> Result<f64, &'static str> {
    validate_finite_range(
        value,
        COORD_MIN,
        COORD_MAX,
        "Coordenada no finita o fuera de rango permitido.",
    )
}

pub fn validate_coords(x: f64, y: f64) -> Result<(), &'static str> {
    validate_coord(x)?;
    validate_coord(y)?;
    Ok(())
}

pub fn validate_zoom(zoom: f64) -> Result<f64, &'static str> {
    validate_finite_range(
        zoom,
        ZOOM_MIN,
        ZOOM_MAX,
        "Nivel de zoom no finito o fuera de rango permitido.",
    )
}

pub fn validate_grid(grid: &GridConfig) -> Result<(), &'static str> {
    validate_finite_range(
        grid.size,
        GRID_SIZE_MIN,
        GRID_SIZE_MAX,
        "Tamaño de cuadrícula no finito o fuera de rango permitido.",
    )?;
    validate_coords(grid.offset_x, grid.offset_y)?;
    validate_finite_range(
        grid.alpha,
        0.0,
        1.0,
        "Opacidad de cuadrícula no finita o fuera de rango [0, 1].",
    )?;
    validate_finite_range(
        grid.map_cols,
        0.0,
        GRID_MAP_DIM_MAX,
        "Columnas del mapa no finitas o fuera de rango permitido.",
    )?;
    validate_finite_range(
        grid.map_rows,
        0.0,
        GRID_MAP_DIM_MAX,
        "Filas del mapa no finitas o fuera de rango permitido.",
    )?;
    Ok(())
}

pub fn validate_fog_reveal(reveal: &FogReveal) -> Result<(), &'static str> {
    validate_coords(reveal.x, reveal.y)?;
    validate_finite_range(
        reveal.r,
        FOG_RADIUS_MIN,
        FOG_RADIUS_MAX,
        "Radio de revelación de niebla no finito o fuera de rango.",
    )?;
    Ok(())
}

pub fn validate_wall(wall: &Wall) -> Result<(), &'static str> {
    validate_coords(wall.x1, wall.y1)?;
    validate_coords(wall.x2, wall.y2)?;
    Ok(())
}

pub fn validate_template(tpl: &PinnedTemplate) -> Result<(), &'static str> {
    validate_coords(tpl.x1, tpl.y1)?;
    validate_coords(tpl.x2, tpl.y2)?;
    Ok(())
}

pub fn validate_drawing(drawing: &MapDrawing) -> Result<(), &'static str> {
    validate_coords(drawing.x, drawing.y)?;
    if drawing.points.len() > MAX_DRAWING_POINTS {
        return Err("El dibujo excede el máximo de puntos permitidos.");
    }
    for pt in &drawing.points {
        validate_coords(pt.x, pt.y)?;
    }
    Ok(())
}

pub fn validate_prop(prop: &MapProp) -> Result<(), &'static str> {
    validate_coords(prop.x, prop.y)?;
    validate_finite_range(
        prop.width,
        PROP_DIM_MIN,
        PROP_DIM_MAX,
        "Ancho del objeto no finito o fuera de rango permitido.",
    )?;
    validate_finite_range(
        prop.height,
        PROP_DIM_MIN,
        PROP_DIM_MAX,
        "Alto del objeto no finito o fuera de rango permitido.",
    )?;
    validate_finite_range(
        prop.rotation,
        ROTATION_MIN,
        ROTATION_MAX,
        "Rotación del objeto no finita o fuera de rango permitido.",
    )?;
    validate_finite_range(
        prop.light_radius,
        0.0,
        VISION_LIGHT_MAX,
        "Radio de luz del objeto no finito o fuera de rango permitido.",
    )?;
    Ok(())
}

pub fn validate_pin(pin: &MapPin) -> Result<(), &'static str> {
    validate_coords(pin.x, pin.y)
}

pub fn validate_ambience(ambience: &AmbientSettings) -> Result<(), &'static str> {
    validate_finite_range(
        ambience.sun_angle,
        -360.0,
        360.0,
        "Ángulo solar no finito o fuera de rango permitido.",
    )?;
    validate_finite_range(
        ambience.light_intensity,
        0.0,
        5.0,
        "Intensidad lumínica no finita o fuera de rango permitido.",
    )?;
    validate_finite_range(
        ambience.rain_pct,
        0.0,
        1.0,
        "Porcentaje de lluvia no finito o fuera de rango [0, 1].",
    )?;
    validate_finite_range(
        ambience.snow_pct,
        0.0,
        1.0,
        "Porcentaje de nieve no finito o fuera de rango [0, 1].",
    )?;
    validate_finite_range(
        ambience.wind_speed,
        0.0,
        5.0,
        "Velocidad de viento no finita o fuera de rango permitido.",
    )?;
    validate_finite_range(
        ambience.fog_density,
        0.0,
        1.0,
        "Densidad de niebla no finita o fuera de rango [0, 1].",
    )?;
    Ok(())
}

pub fn validate_token_moves(moves: &[TokenMove]) -> Result<(), &'static str> {
    if moves.is_empty() {
        return Err("La lista de movimientos no puede estar vacía.");
    }
    if moves.len() > MAX_LOOT_RECIPIENTS {
        return Err("Demasiados tokens en una sola operación de movimiento.");
    }
    let mut seen_ids = HashSet::with_capacity(moves.len());
    for mv in moves {
        if mv.id.trim().is_empty() {
            return Err("Identificador de token inválido.");
        }
        if !seen_ids.insert(mv.id.as_str()) {
            return Err("La operación contiene identificadores de token duplicados.");
        }
        validate_coords(mv.x, mv.y)?;
    }
    Ok(())
}

pub fn validate_token_size(size: u32) -> Result<u32, &'static str> {
    if !(TOKEN_SIZE_MIN..=TOKEN_SIZE_MAX).contains(&size) {
        return Err("El tamaño del token debe estar entre 1 y 6.");
    }
    Ok(size)
}

pub fn validate_max_hp(max_hp: i32) -> Result<i32, &'static str> {
    if !(1..=HP_MAX_ALLOWED).contains(&max_hp) {
        return Err("Los PG máximos deben estar entre 1 y 100000.");
    }
    Ok(max_hp)
}

pub fn validate_hp(hp: i32) -> Result<i32, &'static str> {
    if !(0..=HP_MAX_ALLOWED).contains(&hp) {
        return Err("Los PG deben estar entre 0 y 100000.");
    }
    Ok(hp)
}

pub fn validate_temp_hp(temp_hp: i32) -> Result<i32, &'static str> {
    if !(0..=HP_MAX_ALLOWED).contains(&temp_hp) {
        return Err("Los PG temporales deben estar entre 0 y 100000.");
    }
    Ok(temp_hp)
}

pub fn validate_ac(ac: i32) -> Result<i32, &'static str> {
    if !(0..=AC_MAX_ALLOWED).contains(&ac) {
        return Err("La CA debe estar entre 0 y 100.");
    }
    Ok(ac)
}

pub fn validate_initiative(init: i32) -> Result<i32, &'static str> {
    if !(INITIATIVE_MIN..=INITIATIVE_MAX).contains(&init) {
        return Err("La iniciativa debe estar entre -100 y 100.");
    }
    Ok(init)
}

pub fn validate_aura_radius(radius: u32) -> Result<u32, &'static str> {
    if radius > AURA_RADIUS_MAX {
        return Err("El radio de aura debe estar entre 0 y 500.");
    }
    Ok(radius)
}

pub fn validate_vision_range(range: f64) -> Result<f64, &'static str> {
    validate_finite_range(
        range,
        0.0,
        VISION_LIGHT_MAX,
        "El rango de visión no es finito o está fuera de rango permitido.",
    )
}

pub fn validate_light_radius(radius: f64) -> Result<f64, &'static str> {
    validate_finite_range(
        radius,
        0.0,
        VISION_LIGHT_MAX,
        "El radio de luz no es finito o está fuera de rango permitido.",
    )
}

pub fn validate_rotation(rotation: f64) -> Result<f64, &'static str> {
    validate_finite_range(
        rotation,
        ROTATION_MIN,
        ROTATION_MAX,
        "La rotación del token no es finita o está fuera de rango permitido.",
    )
}

pub fn validate_vision_angle(angle: f64) -> Result<f64, &'static str> {
    validate_finite_range(
        angle,
        VISION_ANGLE_MIN,
        VISION_ANGLE_MAX,
        "El ángulo de visión debe ser finito y estar entre 15 y 360 grados.",
    )
}

pub fn validate_timed_effects(effects: &[TimedEffect]) -> Result<(), &'static str> {
    if effects.len() > MAX_TIMED_EFFECTS {
        return Err("Demasiados efectos temporizados en el token.");
    }
    for ef in effects {
        if ef.rounds_left > 10_000 {
            return Err("La duración de un efecto temporizado excede el máximo permitido.");
        }
    }
    Ok(())
}

pub fn validate_sheet(sheet: &CharacterSheet) -> Result<(), &'static str> {
    if !(1..=30).contains(&sheet.level) {
        return Err("El nivel de personaje debe estar entre 1 y 30.");
    }
    if !(1..=100).contains(&sheet.hit_die) {
        return Err("El dado de golpe debe estar entre 1 y 100.");
    }
    if sheet.hit_dice_used > 100 {
        return Err("Los dados de golpe usados exceden el máximo permitido.");
    }
    for stat in [
        sheet.str, sheet.dex, sheet.con, sheet.int, sheet.wis, sheet.cha,
    ] {
        if !(1..=50).contains(&stat) {
            return Err("Las características de la ficha deben estar entre 1 y 50.");
        }
    }
    if !(0..=20).contains(&sheet.proficiency) {
        return Err("El bonificador de competencia debe estar entre 0 y 20.");
    }
    if !(0..=1_000).contains(&sheet.speed) {
        return Err("La velocidad debe estar entre 0 y 1000 pies.");
    }
    if !(0..=AC_MAX_ALLOWED).contains(&sheet.armor_base_ac) {
        return Err("La CA base de armadura debe estar entre 0 y 100.");
    }
    if sheet.death_saves_success > 3 || sheet.death_saves_fail > 3 {
        return Err("Las salvaciones de muerte deben estar entre 0 y 3.");
    }
    if !(0..=10_000).contains(&sheet.spell_points_current)
        || !(0..=10_000).contains(&sheet.spell_points_max)
    {
        return Err("Los puntos de conjuro están fuera de rango permitido.");
    }
    if sheet.xp > XP_MAX {
        return Err("La experiencia excede el máximo permitido.");
    }
    for coin in [
        sheet.currency.cp,
        sheet.currency.sp,
        sheet.currency.ep,
        sheet.currency.gp,
        sheet.currency.pp,
    ] {
        if !(0..=CURRENCY_MAX).contains(&coin) {
            return Err("Las monedas de la ficha deben estar entre 0 y 10000000.");
        }
    }
    for item in &sheet.inventory {
        if !(1..=ITEM_QTY_MAX).contains(&item.quantity) {
            return Err("La cantidad de un objeto en inventario debe estar entre 1 y 100000.");
        }
        validate_finite_range(
            item.weight,
            0.0,
            ITEM_WEIGHT_MAX,
            "El peso de un objeto en inventario no es finito o está fuera de rango.",
        )?;
    }
    for slot in &sheet.spell_slots {
        if slot.level > 9 || slot.total > 50 || slot.used > 50 {
            return Err("Los espacios de conjuro están fuera de rango permitido.");
        }
    }
    for res in &sheet.resources {
        if !(0..=10_000).contains(&res.current) || !(0..=10_000).contains(&res.max) {
            return Err("Un recurso de clase está fuera de rango permitido.");
        }
    }
    for act in &sheet.actions {
        if !(-50..=50).contains(&act.attack_bonus) || act.multiattack_reps > 20 {
            return Err("Una acción de la ficha contiene valores fuera de rango.");
        }
    }
    for comp in &sheet.companions {
        validate_max_hp(comp.max_hp)?;
        validate_hp(comp.hp)?;
        validate_ac(comp.ac)?;
        validate_token_size(comp.size)?;
    }
    Ok(())
}

pub fn validate_monster(monster: &MonsterTemplate) -> Result<(), &'static str> {
    if monster.name.trim().is_empty() {
        return Err("El nombre de la criatura no puede estar vacío.");
    }
    validate_token_size(monster.size)?;
    validate_ac(monster.ac)?;
    validate_max_hp(monster.hp_avg)?;
    if !(0..=1_000).contains(&monster.speed) {
        return Err("La velocidad de la criatura debe estar entre 0 y 1000 pies.");
    }
    if !(0..=1_000).contains(&monster.darkvision_ft) {
        return Err("La visión en la oscuridad debe estar entre 0 y 1000 pies.");
    }
    for stat in [
        monster.str,
        monster.dex,
        monster.con,
        monster.int,
        monster.wis,
        monster.cha,
    ] {
        if !(1..=50).contains(&stat) {
            return Err("Las características de la criatura deben estar entre 1 y 50.");
        }
    }
    if monster.xp > XP_AWARD_MAX {
        return Err("Los PX de la criatura exceden el máximo permitido.");
    }
    Ok(())
}

pub fn validate_spawn_encounter(
    entries: &[SpawnEntry],
    origin_x: f64,
    origin_y: f64,
) -> Result<(), &'static str> {
    validate_coords(origin_x, origin_y)?;
    if entries.is_empty() {
        return Err("El encuentro debe contener al menos una criatura.");
    }
    let mut total: u32 = 0;
    for entry in entries {
        if entry.monster_id.trim().is_empty() {
            return Err("Identificador de criatura inválido.");
        }
        if !(1..=MAX_SPAWN_PER_ENTRY).contains(&entry.count) {
            return Err("La cantidad por criatura debe estar entre 1 y 24.");
        }
        total = total
            .checked_add(entry.count)
            .ok_or("La cantidad total de criaturas excede el máximo permitido.")?;
        if total > MAX_SPAWN_TOTAL {
            return Err("El encuentro excede el máximo de 100 criaturas por despliegue.");
        }
    }
    Ok(())
}

pub fn validate_group_hp_delta(delta: i32) -> Result<i32, &'static str> {
    if delta == 0 || !(-HP_MAX_ALLOWED..=HP_MAX_ALLOWED).contains(&delta) {
        return Err("El ajuste de PG debe ser distinto de cero y estar entre -100000 y 100000.");
    }
    Ok(delta)
}

pub fn validate_award_xp(token_ids: &[String], xp_each: u32) -> Result<(), &'static str> {
    if token_ids.is_empty() || token_ids.len() > MAX_LOOT_RECIPIENTS {
        return Err("La lista de destinatarios de experiencia es inválida.");
    }
    if !(1..=XP_AWARD_MAX).contains(&xp_each) {
        return Err("La experiencia otorgada debe estar entre 1 y 1000000.");
    }
    let mut seen = HashSet::with_capacity(token_ids.len());
    for tid in token_ids {
        if tid.trim().is_empty() || !seen.insert(tid.as_str()) {
            return Err("La lista de destinatarios contiene identificadores inválidos o duplicados.");
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedShopPurchase {
    pub canonical_name: String,
    pub price_gp: i32,
    pub weight: f64,
}

pub fn validate_buy_shop_item(
    name: &str,
    price_gp: i32,
    weight: f64,
) -> Result<ValidatedShopPurchase, &'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_ITEM_NAME_LEN {
        return Err("El nombre del artículo es inválido.");
    }
    if !(1..=SHOP_PRICE_MAX).contains(&price_gp) {
        return Err("El precio del artículo debe ser un entero positivo dentro de rango.");
    }
    validate_finite_range(
        weight,
        0.0,
        ITEM_WEIGHT_MAX,
        "El peso del artículo no es finito o está fuera de rango.",
    )?;

    if let Some(catalog_entry) = lookup_shop_catalog_item(trimmed) {
        if price_gp != catalog_entry.price_gp {
            return Err("El precio enviado no coincide con el catálogo de la tienda.");
        }
        return Ok(ValidatedShopPurchase {
            canonical_name: catalog_entry.name.to_string(),
            price_gp: catalog_entry.price_gp,
            weight: catalog_entry.weight,
        });
    }

    Ok(ValidatedShopPurchase {
        canonical_name: trimmed.to_string(),
        price_gp,
        weight,
    })
}

pub fn validate_grant_loot(
    token_ids: &[String],
    gp: i32,
    sp: i32,
    cp: i32,
    items: &[LootItemInput],
) -> Result<(), &'static str> {
    if token_ids.is_empty() || token_ids.len() > MAX_LOOT_RECIPIENTS {
        return Err("Debe indicarse entre 1 y 100 tokens destinatarios.");
    }
    let mut seen = HashSet::with_capacity(token_ids.len());
    for tid in token_ids {
        if tid.trim().is_empty() {
            return Err("Identificador de token destinatario inválido.");
        }
        if !seen.insert(tid.as_str()) {
            return Err("La entrega de botín no puede incluir destinatarios duplicados.");
        }
    }
    if !(0..=CURRENCY_MAX).contains(&gp)
        || !(0..=CURRENCY_MAX).contains(&sp)
        || !(0..=CURRENCY_MAX).contains(&cp)
    {
        return Err("Las monedas del botín deben ser no negativas y estar dentro de rango.");
    }
    if items.len() > MAX_LOOT_ITEMS {
        return Err("Demasiados objetos en una sola entrega de botín.");
    }
    for item in items {
        let trimmed = item.name.trim();
        if trimmed.is_empty() || trimmed.chars().count() > MAX_ITEM_NAME_LEN {
            return Err("El nombre de un objeto del botín es inválido.");
        }
        if !(1..=ITEM_QTY_MAX).contains(&item.quantity) {
            return Err("La cantidad de cada objeto debe estar entre 1 y 100000.");
        }
        validate_finite_range(
            item.weight,
            0.0,
            ITEM_WEIGHT_MAX,
            "El peso de un objeto del botín no es finito o está fuera de rango.",
        )?;
    }
    if gp == 0 && sp == 0 && cp == 0 && items.is_empty() {
        return Err("El botín debe incluir al menos monedas o algún objeto.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ClientMessage;

    #[test]
    fn double_option_distinguishes_omitted_value_and_null() {
        let omitted: ClientMessage =
            serde_json::from_str(r#"{"type":"update_token","id":"tok-1"}"#).unwrap();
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
            _ => panic!("expected UpdateToken"),
        }

        let explicit_values: ClientMessage = serde_json::from_str(
            r#"{
                "type":"update_token",
                "id":"tok-1",
                "initiative":14,
                "avatar":"https://example.com/a.png",
                "owner":"player-1",
                "model_id":"knight_01"
            }"#,
        )
        .unwrap();
        match explicit_values {
            ClientMessage::UpdateToken {
                initiative,
                avatar,
                owner,
                model_id,
                ..
            } => {
                assert_eq!(initiative, Some(Some(14)));
                assert_eq!(avatar, Some(Some("https://example.com/a.png".to_string())));
                assert_eq!(owner, Some(Some("player-1".to_string())));
                assert_eq!(model_id, Some(Some("knight_01".to_string())));
            }
            _ => panic!("expected UpdateToken"),
        }

        let explicit_nulls: ClientMessage = serde_json::from_str(
            r#"{
                "type":"update_token",
                "id":"tok-1",
                "initiative":null,
                "avatar":null,
                "owner":null,
                "model_id":null
            }"#,
        )
        .unwrap();
        match explicit_nulls {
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
            _ => panic!("expected UpdateToken"),
        }
    }

    #[test]
    fn non_finite_and_out_of_range_floats_are_rejected() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, -f64::MAX] {
            assert!(validate_coord(bad).is_err());
            assert!(validate_zoom(bad).is_err());
            assert!(validate_vision_range(bad).is_err());
            assert!(validate_light_radius(bad).is_err());
            assert!(validate_rotation(bad).is_err());
            assert!(validate_vision_angle(bad).is_err());
        }
        assert!(validate_coord(100_000.0).is_ok());
        assert!(validate_coord(-100_000.0).is_ok());
        assert!(validate_coord(100_000.1).is_err());
        assert!(validate_vision_range(-0.1).is_err());
        assert!(validate_light_radius(-1.0).is_err());
        assert!(validate_vision_angle(14.9).is_err());
        assert!(validate_vision_angle(360.1).is_err());
        assert!(validate_vision_angle(90.0).is_ok());
    }

    #[test]
    fn grid_fog_prop_and_ambience_reject_non_finite_and_invalid_ranges() {
        let mut grid = GridConfig::default();
        assert!(validate_grid(&grid).is_ok());
        grid.size = f64::NAN;
        assert!(validate_grid(&grid).is_err());
        grid.size = 5.0;
        assert!(validate_grid(&grid).is_err());
        grid.size = 50.0;
        grid.alpha = f64::INFINITY;
        assert!(validate_grid(&grid).is_err());
        grid.alpha = 1.5;
        assert!(validate_grid(&grid).is_err());

        assert!(validate_fog_reveal(&FogReveal {
            x: 10.0,
            y: 20.0,
            r: f64::NAN
        })
        .is_err());
        assert!(validate_fog_reveal(&FogReveal {
            x: 10.0,
            y: 20.0,
            r: 0.0
        })
        .is_err());
        assert!(validate_fog_reveal(&FogReveal {
            x: 10.0,
            y: 20.0,
            r: -50.0
        })
        .is_err());

        let bad_prop = MapProp {
            id: "p1".to_string(),
            label: "Mesa".to_string(),
            icon: String::new(),
            image_url: None,
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 50.0,
            rotation: 0.0,
            layer: "map".to_string(),
            locked: false,
            light_radius: 0.0,
            light_color: "#ffffff".to_string(),
            model_id: None,
        };
        assert!(validate_prop(&bad_prop).is_err());

        let mut amb = AmbientSettings::default();
        assert!(validate_ambience(&amb).is_ok());
        amb.rain_pct = f64::NEG_INFINITY;
        assert!(validate_ambience(&amb).is_err());
        amb.rain_pct = -0.1;
        assert!(validate_ambience(&amb).is_err());
    }

    #[test]
    fn shop_and_loot_validators_enforce_economic_invariants() {
        // Precios negativos y cero
        assert!(validate_buy_shop_item("Espada", -50, 3.0).is_err());
        assert!(validate_buy_shop_item("Espada", 0, 3.0).is_err());
        assert!(validate_buy_shop_item("", 10, 1.0).is_err());
        assert!(validate_buy_shop_item("Espada", 10, f64::NAN).is_err());
        assert!(validate_buy_shop_item("Espada", 10, -1.0).is_err());

        // Precio manipulado de artículo del catálogo
        assert!(validate_buy_shop_item("Cota de Mallas", 1, 55.0).is_err());
        assert!(validate_buy_shop_item("cota de mallas", 75, 1.0).is_ok());
        let verified = validate_buy_shop_item("cota de mallas", 75, 1.0).unwrap();
        assert_eq!(verified.canonical_name, "Cota de Mallas");
        assert_eq!(verified.price_gp, 75);
        assert_eq!(verified.weight, 55.0);

        // GrantLoot: monedas negativas, duplicados, cantidad 0, peso NaN
        assert!(validate_grant_loot(&["t1".to_string()], -1, 0, 0, &[]).is_err());
        assert!(validate_grant_loot(&["t1".to_string()], 0, -5, 0, &[]).is_err());
        assert!(validate_grant_loot(&["t1".to_string()], 0, 0, -10, &[]).is_err());
        assert!(
            validate_grant_loot(&["t1".to_string(), "t1".to_string()], 10, 0, 0, &[]).is_err()
        );
        assert!(validate_grant_loot(
            &["t1".to_string()],
            0,
            0,
            0,
            &[LootItemInput {
                name: "Poción".to_string(),
                quantity: 0,
                weight: 0.5,
            }],
        )
        .is_err());
        assert!(validate_grant_loot(
            &["t1".to_string()],
            0,
            0,
            0,
            &[LootItemInput {
                name: "Poción".to_string(),
                quantity: 1,
                weight: f64::INFINITY,
            }],
        )
        .is_err());
        assert!(validate_grant_loot(&["t1".to_string()], 0, 0, 0, &[]).is_err());
        assert!(validate_grant_loot(&["t1".to_string()], 10, 5, 0, &[]).is_ok());
    }
}
