use std::collections::{HashMap, HashSet};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

use crate::auth::SessionIdentity;
use crate::protocol::{
    CampaignInfo, CharacterSheet, FogReveal, GridConfig, LayerConfig, ServerMessage, Token, Wall,
};
use crate::state::{RoomAudience, RoomBroadcast};
use crate::validation::segments_intersect;

const GEOM_EPS: f64 = 1e-6;
const UNKNOWN_CREATURE_LABEL: &str = "Criatura desconocida";

/// Snapshot autoritativo del estado espacial de la escena usado para proyectar visibilidad.
#[derive(Debug, Clone)]
pub struct SceneVisibilitySnapshot {
    pub scene_id: String,
    pub tokens: HashMap<String, Token>,
    pub walls: Vec<Wall>,
    pub grid: GridConfig,
    pub layers_state: HashMap<String, LayerConfig>,
    pub fog_enabled: bool,
    pub fog_explorer: bool,
    pub fog_reveals: Vec<FogReveal>,
    pub round: u32,
    pub active_turn_id: Option<String>,
}

/// Condición de visibilidad por token requerida para entregar mensajes de chat derivados a jugadores.
#[derive(Debug, Clone, Default)]
pub enum RoomChatVisibility {
    #[default]
    Unrestricted,
    RequireAnyTokenVisible(Vec<String>),
    RequireAllTokensVisible(Vec<String>),
}

/// Estado público de combate proyectado por conexión de jugador, desacoplado de rondas y turnos ocultos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerCombatView {
    pub public_round: u32,
    pub active_turn_id: Option<String>,
    pub last_seen_internal_round: Option<u32>,
    pub last_emitted_round: Option<u32>,
}

impl Default for PlayerCombatView {
    fn default() -> Self {
        Self {
            public_round: 1,
            active_turn_id: None,
            last_seen_internal_round: None,
            last_emitted_round: None,
        }
    }
}

impl PlayerCombatView {
    /// Inicializa el estado público de combate a partir del `Welcome` ya proyectado.
    pub fn from_welcome(
        projected_round: u32,
        projected_turn: Option<String>,
        internal_round: u32,
    ) -> Self {
        let public_round = projected_round.max(1);
        let last_seen_internal_round = projected_turn.as_ref().map(|_| internal_round);
        Self {
            public_round,
            active_turn_id: projected_turn,
            last_seen_internal_round,
            last_emitted_round: Some(public_round),
        }
    }
}

/// Verifica que un punto 2D tenga coordenadas finitas válidas.
pub fn is_valid_point(x: f64, y: f64) -> bool {
    x.is_finite() && y.is_finite()
}

/// Normaliza un ángulo en radianes al intervalo `[-PI, PI]`.
pub fn normalize_angle_rad(angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let mut res = angle % (2.0 * PI);
    if res < -PI {
        res += 2.0 * PI;
    }
    if res > PI {
        res -= 2.0 * PI;
    }
    res
}

/// Indica si un muro o puerta es visible para jugadores (las puertas/muros secretos no revelados son inexistentes).
pub fn is_wall_visible_to_players(wall: &Wall) -> bool {
    !wall.secret || wall.revealed
}

/// Proyecta un muro o puerta para un jugador, omitiendo secretos no revelados y limpiando metadatos privados del DM.
pub fn project_wall_for_player(wall: &Wall) -> Option<Wall> {
    if !is_wall_visible_to_players(wall) {
        return None;
    }
    Some(Wall {
        id: wall.id.clone(),
        x1: wall.x1,
        y1: wall.y1,
        x2: wall.x2,
        y2: wall.y2,
        kind: wall.kind.clone(),
        open: wall.open,
        locked: wall.locked,
        secret: false,
        revealed: false,
    })
}

/// Proyecta la lista de muros y puertas para un jugador.
pub fn project_walls_for_player(walls: &[Wall]) -> Vec<Wall> {
    walls.iter().filter_map(project_wall_for_player).collect()
}

/// Indica si un muro o portal bloquea la línea de visión.
/// Las puertas/muros secretos no revelados siempre bloquean visión; ventanas y puertas abiertas reveladas/normales no.
pub fn wall_blocks_vision(wall: &Wall) -> bool {
    if wall.secret && !wall.revealed {
        return true;
    }
    let kind = wall.kind.trim().to_ascii_lowercase();
    match kind.as_str() {
        "window" => false,
        "door" => !wall.open,
        "wall" | "" => true,
        _ => !wall.open,
    }
}

/// Comprueba si un punto `(px, py)` cae dentro de `vision_range` desde `(ox, oy)` (fail-closed).
pub fn is_point_in_vision_range(ox: f64, oy: f64, px: f64, py: f64, vision_range: f64) -> bool {
    if !is_valid_point(ox, oy)
        || !is_valid_point(px, py)
        || !vision_range.is_finite()
        || vision_range <= 0.0
    {
        return false;
    }
    (px - ox).hypot(py - oy) <= vision_range + GEOM_EPS
}

/// Comprueba si un punto `(px, py)` cae dentro del cono de visión del observador.
/// Sigue la convención del tablero: `rotation_deg = 0°` apunta hacia arriba (`-Y`).
pub fn is_point_in_vision_cone(
    ox: f64,
    oy: f64,
    px: f64,
    py: f64,
    rotation_deg: f64,
    vision_angle_deg: f64,
) -> bool {
    if !is_valid_point(ox, oy)
        || !is_valid_point(px, py)
        || !rotation_deg.is_finite()
        || !vision_angle_deg.is_finite()
        || vision_angle_deg <= 0.0
    {
        return false;
    }
    if (px - ox).abs() <= GEOM_EPS && (py - oy).abs() <= GEOM_EPS {
        return true;
    }
    if vision_angle_deg >= 360.0 {
        return true;
    }
    let facing_rad = -FRAC_PI_2 + rotation_deg.to_radians();
    let target_rad = (py - oy).atan2(px - ox);
    let diff = normalize_angle_rad(target_rad - facing_rad).abs();
    let half_arc = (vision_angle_deg * 0.5).to_radians();
    diff <= half_arc + GEOM_EPS
}

/// Devuelve `true` si el segmento `[(ox, oy), (tx, ty)]` intersecta algún muro bloqueante (fail-closed).
pub fn segment_blocked_by_walls(ox: f64, oy: f64, tx: f64, ty: f64, walls: &[Wall]) -> bool {
    if !is_valid_point(ox, oy) || !is_valid_point(tx, ty) {
        return true;
    }
    for wall in walls {
        if !wall_blocks_vision(wall) {
            continue;
        }
        if !is_valid_point(wall.x1, wall.y1) || !is_valid_point(wall.x2, wall.y2) {
            return true;
        }
        if segments_intersect(ox, oy, tx, ty, wall.x1, wall.y1, wall.x2, wall.y2) {
            return true;
        }
    }
    false
}

/// Comprueba si existe línea de visión despejada entre `(ox, oy)` y `(tx, ty)`.
pub fn line_of_sight_clear(ox: f64, oy: f64, tx: f64, ty: f64, walls: &[Wall]) -> bool {
    is_valid_point(ox, oy)
        && is_valid_point(tx, ty)
        && !segment_blocked_by_walls(ox, oy, tx, ty, walls)
}

/// Genera los puntos de muestreo dentro de la huella del token para comprobar visión parcial o de tokens grandes.
pub fn token_footprint_sample_points(token: &Token, grid_size: f64) -> Vec<(f64, f64)> {
    if !is_valid_point(token.x, token.y) {
        return Vec::new();
    }
    let eff_grid = if grid_size.is_finite() && grid_size > 0.0 {
        grid_size.clamp(10.0, 500.0)
    } else {
        50.0
    };
    let clamped_size = token.size.clamp(1, 10) as f64;
    let sample_r = (clamped_size * eff_grid * 0.5) * 0.8;
    let mut points = Vec::with_capacity(9);
    points.push((token.x, token.y));
    if sample_r > GEOM_EPS {
        let diag = sample_r * FRAC_1_SQRT_2;
        points.push((token.x + sample_r, token.y));
        points.push((token.x - sample_r, token.y));
        points.push((token.x, token.y + sample_r));
        points.push((token.x, token.y - sample_r));
        points.push((token.x + diag, token.y + diag));
        points.push((token.x - diag, token.y + diag));
        points.push((token.x + diag, token.y - diag));
        points.push((token.x - diag, token.y - diag));
    }
    points
}

/// Determina si un observador puede ver un punto concreto considerando rango, cono y muros.
pub fn can_observer_see_point(observer: &Token, px: f64, py: f64, walls: &[Wall]) -> bool {
    if !is_valid_point(observer.x, observer.y) || !is_valid_point(px, py) {
        return false;
    }
    is_point_in_vision_range(observer.x, observer.y, px, py, observer.vision_range)
        && is_point_in_vision_cone(
            observer.x,
            observer.y,
            px,
            py,
            observer.rotation,
            observer.vision_angle,
        )
        && line_of_sight_clear(observer.x, observer.y, px, py, walls)
}

/// Filtra los puntos de huella del objetivo que están del mismo lado de los muros que su centro.
fn valid_target_sample_points(
    target: &Token,
    walls: &[Wall],
    grid: &GridConfig,
) -> Vec<(f64, f64)> {
    let raw = token_footprint_sample_points(target, grid.size);
    if raw.is_empty() {
        return raw;
    }
    let mut valid = Vec::with_capacity(raw.len());
    for (idx, (px, py)) in raw.into_iter().enumerate() {
        if idx == 0 || !segment_blocked_by_walls(target.x, target.y, px, py, walls) {
            valid.push((px, py));
        }
    }
    valid
}

/// Determina si un token observador puede ver a un token objetivo considerando su huella, rango, ángulo y muros.
pub fn can_observer_see_token(
    observer: &Token,
    target: &Token,
    walls: &[Wall],
    grid: &GridConfig,
) -> bool {
    if !is_valid_point(observer.x, observer.y) || !is_valid_point(target.x, target.y) {
        return false;
    }
    valid_target_sample_points(target, walls, grid)
        .into_iter()
        .any(|(px, py)| can_observer_see_point(observer, px, py, walls))
}

/// Comprueba si un token se encuentra dentro de alguna zona de revelación activa de niebla (`FogReveal`).
pub fn is_token_in_fog_reveals(
    target: &Token,
    reveals: &[FogReveal],
    walls: &[Wall],
    grid: &GridConfig,
) -> bool {
    if reveals.is_empty() || !is_valid_point(target.x, target.y) {
        return false;
    }
    let points = valid_target_sample_points(target, walls, grid);
    for rev in reveals {
        if !is_valid_point(rev.x, rev.y) || !rev.r.is_finite() || rev.r <= 0.0 {
            continue;
        }
        if points
            .iter()
            .any(|(px, py)| (*px - rev.x).hypot(*py - rev.y) <= rev.r + GEOM_EPS)
        {
            return true;
        }
    }
    false
}

/// Indica si una capa está oculta para los jugadores (`gm` siempre oculta).
pub fn is_layer_hidden_for_players(
    layers_state: &HashMap<String, LayerConfig>,
    layer: &str,
) -> bool {
    let trimmed = layer.trim();
    if trimmed.eq_ignore_ascii_case("gm") {
        return true;
    }
    let key = if trimmed.is_empty() {
        "tokens"
    } else {
        trimmed
    };
    layers_state.get(key).map(|cfg| cfg.hidden).unwrap_or(false)
}

/// Indica si el token está en una capa visible para jugadores (regla base de capas).
pub fn is_token_visible_to_players(
    token: &Token,
    layers_state: &HashMap<String, LayerConfig>,
) -> bool {
    !is_layer_hidden_for_players(layers_state, &token.layer)
}

/// Recopila IDs de tokens visibles según visibilidad por capa (sin restricción espacial).
pub fn collect_visible_token_ids(
    tokens: &HashMap<String, Token>,
    layers_state: &HashMap<String, LayerConfig>,
) -> HashSet<String> {
    tokens
        .values()
        .filter(|t| is_token_visible_to_players(t, layers_state))
        .map(|t| t.id.clone())
        .collect()
}

/// Comprueba si un token pertenece al jugador autenticado (`player_id`).
pub fn is_token_owned_by(token: &Token, identity: &SessionIdentity) -> bool {
    if token.layer.trim().eq_ignore_ascii_case("gm") {
        return false;
    }
    if token.team.trim().eq_ignore_ascii_case("rivals") {
        return false;
    }
    let Some(owner) = token
        .owner
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return false;
    };
    if owner == "__GM__" {
        return false;
    }
    owner.eq_ignore_ascii_case(&identity.player_id)
}

/// Elimina las notas privadas del DM de `CampaignInfo` al proyectar hacia jugadores.
pub fn sanitize_campaign_for_player(campaign: &CampaignInfo) -> CampaignInfo {
    let mut sanitized = campaign.clone();
    sanitized.private_notes = String::new();
    sanitized
}

/// Oculta la configuración interna de la capa `gm` al proyectar `layers_state` hacia jugadores.
pub fn sanitize_layers_state_for_player(
    layers_state: &HashMap<String, LayerConfig>,
) -> HashMap<String, LayerConfig> {
    layers_state
        .iter()
        .filter(|(k, _)| !k.trim().eq_ignore_ascii_case("gm"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Proyecta y redacta un token para un jugador concreto manteniendo privacidad de ficha, `hide_name` e iniciativa rival.
pub fn project_token_for_player(
    token: &Token,
    identity: &SessionIdentity,
    layers_state: &HashMap<String, LayerConfig>,
) -> Option<Token> {
    if !is_token_visible_to_players(token, layers_state) {
        return None;
    }
    if is_token_owned_by(token, identity) {
        return Some(token.clone());
    }

    let mut projected = token.clone();
    if projected.hide_name {
        projected.label = UNKNOWN_CREATURE_LABEL.to_string();
    }
    projected.patrol_id = None;

    let is_rival = projected.team.trim().eq_ignore_ascii_case("rivals");
    if is_rival {
        projected.initiative = None;
    }

    let is_unowned_or_dm_or_rival = is_rival
        || projected
            .owner
            .as_deref()
            .map(str::trim)
            .is_none_or(|o| o.is_empty() || o == "__GM__");

    if is_unowned_or_dm_or_rival {
        projected.sheet = CharacterSheet::default();
    } else {
        projected.sheet.notes = String::new();
        for comp in &mut projected.sheet.companions {
            comp.notes = String::new();
        }
    }

    Some(projected)
}

/// Proyecta una lista de tokens aplicando visibilidad por capa y redacción de datos privados.
pub fn project_tokens_for_player(
    tokens: &[Token],
    identity: &SessionIdentity,
    layers_state: &HashMap<String, LayerConfig>,
) -> Vec<Token> {
    tokens
        .iter()
        .filter_map(|t| project_token_for_player(t, identity, layers_state))
        .collect()
}

/// Calcula el conjunto autoritativo de IDs de tokens visibles para `identity` en el estado actual de escena.
pub fn compute_visible_token_ids_for_player(
    snapshot: &SceneVisibilitySnapshot,
    identity: &SessionIdentity,
) -> HashSet<String> {
    if identity.role.is_dm() {
        return snapshot.tokens.keys().cloned().collect();
    }
    if !snapshot.fog_enabled {
        return collect_visible_token_ids(&snapshot.tokens, &snapshot.layers_state);
    }

    let observers: Vec<&Token> = snapshot
        .tokens
        .values()
        .filter(|t| {
            is_token_visible_to_players(t, &snapshot.layers_state) && is_token_owned_by(t, identity)
        })
        .collect();

    let mut visible = HashSet::new();
    for token in snapshot.tokens.values() {
        if !is_token_visible_to_players(token, &snapshot.layers_state) {
            continue;
        }
        if is_token_owned_by(token, identity) {
            visible.insert(token.id.clone());
            continue;
        }
        if is_token_in_fog_reveals(
            token,
            &snapshot.fog_reveals,
            &snapshot.walls,
            &snapshot.grid,
        ) || observers
            .iter()
            .any(|obs| can_observer_see_token(obs, token, &snapshot.walls, &snapshot.grid))
        {
            visible.insert(token.id.clone());
        }
    }
    visible
}

/// Proyecta un `ServerMessage` individual para el destinatario aplicando reglas de rol, capas y visibilidad espacial.
pub fn filter_for_player(
    msg: &ServerMessage,
    identity: &SessionIdentity,
    layers_state: &HashMap<String, LayerConfig>,
    visible_token_ids: Option<&HashSet<String>>,
) -> Option<ServerMessage> {
    if identity.role.is_dm() {
        return Some(msg.clone());
    }

    match msg {
        ServerMessage::Welcome {
            user_id,
            room_id,
            tokens,
            map_url,
            grid,
            round,
            active_turn_id,
            fog_enabled,
            fog_explorer,
            fog_reveals,
            fog_memory,
            walls,
            templates,
            drawings,
            weather,
            ambient_light,
            props,
            pins,
            layers_state: welcome_layers,
            camera_locked,
            spawn_zone: _,
            ambience,
            audio,
            scenes,
            active_scene_id,
            bestiary: _,
            campaign,
            users,
            handouts,
        } => {
            let eff_layers = if welcome_layers.is_empty() {
                layers_state
            } else {
                welcome_layers
            };
            let snap = SceneVisibilitySnapshot {
                scene_id: active_scene_id.clone(),
                tokens: tokens.iter().map(|t| (t.id.clone(), t.clone())).collect(),
                walls: walls.clone(),
                grid: grid.clone(),
                layers_state: eff_layers.clone(),
                fog_enabled: *fog_enabled,
                fog_explorer: *fog_explorer,
                fog_reveals: fog_reveals.clone(),
                round: *round,
                active_turn_id: active_turn_id.clone(),
            };
            let computed_vis = compute_visible_token_ids_for_player(&snap, identity);
            let proj_tokens: Vec<Token> = tokens
                .iter()
                .filter(|t| computed_vis.contains(&t.id))
                .filter_map(|t| project_token_for_player(t, identity, eff_layers))
                .collect();
            let filtered_turn = active_turn_id
                .as_ref()
                .filter(|tid| computed_vis.contains(*tid))
                .cloned();
            let projected_round = if filtered_turn.is_some() {
                (*round).max(1)
            } else {
                1
            };
            let filtered_props = props
                .iter()
                .filter(|p| !is_layer_hidden_for_players(eff_layers, &p.layer))
                .cloned()
                .collect();
            let filtered_drawings = drawings
                .iter()
                .filter(|d| !is_layer_hidden_for_players(eff_layers, &d.layer))
                .cloned()
                .collect();
            let filtered_pins = pins
                .iter()
                .filter(|p| p.visible_to_players)
                .cloned()
                .collect();
            let filtered_handouts = handouts
                .iter()
                .filter(|h| h.visible_to_players)
                .cloned()
                .collect();
            let filtered_scenes = scenes
                .iter()
                .filter(|s| s.id == *active_scene_id)
                .cloned()
                .collect();
            Some(ServerMessage::Welcome {
                user_id: user_id.clone(),
                room_id: room_id.clone(),
                tokens: proj_tokens,
                map_url: map_url.clone(),
                grid: grid.clone(),
                round: projected_round,
                active_turn_id: filtered_turn,
                fog_enabled: *fog_enabled,
                fog_explorer: *fog_explorer,
                fog_reveals: fog_reveals.clone(),
                fog_memory: fog_memory.clone(),
                walls: project_walls_for_player(walls),
                templates: templates.clone(),
                drawings: filtered_drawings,
                weather: weather.clone(),
                ambient_light: ambient_light.clone(),
                props: filtered_props,
                pins: filtered_pins,
                layers_state: sanitize_layers_state_for_player(eff_layers),
                camera_locked: *camera_locked,
                spawn_zone: None,
                ambience: ambience.clone(),
                audio: audio.clone(),
                scenes: filtered_scenes,
                active_scene_id: active_scene_id.clone(),
                bestiary: Vec::new(),
                campaign: sanitize_campaign_for_player(campaign),
                users: users.clone(),
                handouts: filtered_handouts,
            })
        }
        ServerMessage::SceneSwitched {
            active_scene_id,
            tokens,
            map_url,
            grid,
            fog_enabled,
            fog_explorer,
            fog_reveals,
            fog_memory,
            walls,
            templates,
            drawings,
            weather,
            ambient_light,
            props,
            pins,
            layers_state: switched_layers,
            spawn_zone: _,
            ambience,
        } => {
            let eff_layers = if switched_layers.is_empty() {
                layers_state
            } else {
                switched_layers
            };
            let snap = SceneVisibilitySnapshot {
                scene_id: active_scene_id.clone(),
                tokens: tokens.iter().map(|t| (t.id.clone(), t.clone())).collect(),
                walls: walls.clone(),
                grid: grid.clone(),
                layers_state: eff_layers.clone(),
                fog_enabled: *fog_enabled,
                fog_explorer: *fog_explorer,
                fog_reveals: fog_reveals.clone(),
                round: 1,
                active_turn_id: None,
            };
            let computed_vis = compute_visible_token_ids_for_player(&snap, identity);
            let proj_tokens: Vec<Token> = tokens
                .iter()
                .filter(|t| computed_vis.contains(&t.id))
                .filter_map(|t| project_token_for_player(t, identity, eff_layers))
                .collect();
            Some(ServerMessage::SceneSwitched {
                active_scene_id: active_scene_id.clone(),
                tokens: proj_tokens,
                map_url: map_url.clone(),
                grid: grid.clone(),
                fog_enabled: *fog_enabled,
                fog_explorer: *fog_explorer,
                fog_reveals: fog_reveals.clone(),
                fog_memory: fog_memory.clone(),
                walls: project_walls_for_player(walls),
                templates: templates.clone(),
                drawings: drawings
                    .iter()
                    .filter(|d| !is_layer_hidden_for_players(eff_layers, &d.layer))
                    .cloned()
                    .collect(),
                weather: weather.clone(),
                ambient_light: ambient_light.clone(),
                props: props
                    .iter()
                    .filter(|p| !is_layer_hidden_for_players(eff_layers, &p.layer))
                    .cloned()
                    .collect(),
                pins: pins
                    .iter()
                    .filter(|p| p.visible_to_players)
                    .cloned()
                    .collect(),
                layers_state: sanitize_layers_state_for_player(eff_layers),
                spawn_zone: None,
                ambience: ambience.clone(),
            })
        }
        ServerMessage::ScenesUpdated {
            scenes,
            active_scene_id,
        } => Some(ServerMessage::ScenesUpdated {
            scenes: scenes
                .iter()
                .filter(|s| s.id == *active_scene_id)
                .cloned()
                .collect(),
            active_scene_id: active_scene_id.clone(),
        }),
        ServerMessage::CampaignUpdated { campaign } => Some(ServerMessage::CampaignUpdated {
            campaign: sanitize_campaign_for_player(campaign),
        }),
        ServerMessage::HandoutsUpdated { handouts } => Some(ServerMessage::HandoutsUpdated {
            handouts: handouts
                .iter()
                .filter(|h| h.visible_to_players)
                .cloned()
                .collect(),
        }),
        ServerMessage::HandoutPresented { handout } => {
            if handout.visible_to_players {
                Some(ServerMessage::HandoutPresented {
                    handout: handout.clone(),
                })
            } else {
                None
            }
        }
        ServerMessage::PinsUpdated { pins } => Some(ServerMessage::PinsUpdated {
            pins: pins
                .iter()
                .filter(|p| p.visible_to_players)
                .cloned()
                .collect(),
        }),
        ServerMessage::PropsUpdated { props } => Some(ServerMessage::PropsUpdated {
            props: props
                .iter()
                .filter(|p| !is_layer_hidden_for_players(layers_state, &p.layer))
                .cloned()
                .collect(),
        }),
        ServerMessage::DrawingsUpdated { drawings } => Some(ServerMessage::DrawingsUpdated {
            drawings: drawings
                .iter()
                .filter(|d| !is_layer_hidden_for_players(layers_state, &d.layer))
                .cloned()
                .collect(),
        }),
        ServerMessage::TokenAdded { token } => {
            if visible_token_ids.is_some_and(|vis| !vis.contains(&token.id)) {
                return None;
            }
            project_token_for_player(token, identity, layers_state)
                .map(|projected| ServerMessage::TokenAdded { token: projected })
        }
        ServerMessage::TokenUpdated { token } => {
            if visible_token_ids.is_some_and(|vis| !vis.contains(&token.id)) {
                return None;
            }
            project_token_for_player(token, identity, layers_state)
                .map(|projected| ServerMessage::TokenUpdated { token: projected })
        }
        ServerMessage::TokensAdded { tokens } => {
            let projected: Vec<Token> = tokens
                .iter()
                .filter(|t| visible_token_ids.is_none_or(|vis| vis.contains(&t.id)))
                .filter_map(|t| project_token_for_player(t, identity, layers_state))
                .collect();
            if projected.is_empty() {
                None
            } else {
                Some(ServerMessage::TokensAdded { tokens: projected })
            }
        }
        ServerMessage::TokensUpdated { tokens } => {
            let projected: Vec<Token> = tokens
                .iter()
                .filter(|t| visible_token_ids.is_none_or(|vis| vis.contains(&t.id)))
                .filter_map(|t| project_token_for_player(t, identity, layers_state))
                .collect();
            if projected.is_empty() {
                None
            } else {
                Some(ServerMessage::TokensUpdated { tokens: projected })
            }
        }
        ServerMessage::TokenMoved {
            id,
            x,
            y,
            last_trail,
        } => match visible_token_ids {
            Some(vis) if vis.contains(id) => Some(ServerMessage::TokenMoved {
                id: id.clone(),
                x: *x,
                y: *y,
                last_trail: last_trail.clone(),
            }),
            _ => None,
        },
        ServerMessage::TokensMoved { moves } => {
            let vis = visible_token_ids?;
            let filtered: Vec<_> = moves
                .iter()
                .filter(|m| vis.contains(&m.id))
                .cloned()
                .collect();
            if filtered.is_empty() {
                None
            } else {
                Some(ServerMessage::TokensMoved { moves: filtered })
            }
        }
        ServerMessage::TokenRemoved { id } => match visible_token_ids {
            Some(vis) if vis.contains(id) => Some(ServerMessage::TokenRemoved { id: id.clone() }),
            _ => None,
        },
        ServerMessage::TurnUpdated {
            round,
            active_turn_id,
        } => match active_turn_id {
            None if *round == 1 => Some(ServerMessage::TurnUpdated {
                round: 1,
                active_turn_id: None,
            }),
            None => None,
            Some(tid) => {
                if visible_token_ids.is_some_and(|vis| vis.contains(tid)) {
                    Some(ServerMessage::TurnUpdated {
                        round: *round,
                        active_turn_id: Some(tid.clone()),
                    })
                } else {
                    None
                }
            }
        },
        ServerMessage::LayerStateUpdated {
            layers_state: updated_layers,
        } => Some(ServerMessage::LayerStateUpdated {
            layers_state: sanitize_layers_state_for_player(updated_layers),
        }),
        ServerMessage::DiceRolled { sender, result } => {
            if result.secret {
                None
            } else {
                Some(ServerMessage::DiceRolled {
                    sender: sender.clone(),
                    result: result.clone(),
                })
            }
        }
        // Variantes privadas del DM (nunca se envían a jugadores)
        ServerMessage::BestiaryUpdated { .. } | ServerMessage::SpawnZoneUpdated { .. } => None,
        // Variantes directas de conexión/sesión (solo deben viajar por tx_direct)
        ServerMessage::AuthResult { .. }
        | ServerMessage::AuthError { .. }
        | ServerMessage::JoinResult { .. }
        | ServerMessage::Pong { .. }
        | ServerMessage::DiceError { .. } => None,
        // Variantes públicas explícitas (sin comodín)
        ServerMessage::UsersUpdated { users } => Some(ServerMessage::UsersUpdated {
            users: users.clone(),
        }),
        ServerMessage::UserJoined { user_id, user_name } => Some(ServerMessage::UserJoined {
            user_id: user_id.clone(),
            user_name: user_name.clone(),
        }),
        ServerMessage::UserLeft { user_id } => Some(ServerMessage::UserLeft {
            user_id: user_id.clone(),
        }),
        ServerMessage::Chat { sender, text } => Some(ServerMessage::Chat {
            sender: sender.clone(),
            text: text.clone(),
        }),
        ServerMessage::CameraFocused { x, y, zoom } => Some(ServerMessage::CameraFocused {
            x: *x,
            y: *y,
            zoom: *zoom,
        }),
        ServerMessage::CameraLockUpdated { locked } => {
            Some(ServerMessage::CameraLockUpdated { locked: *locked })
        }
        ServerMessage::AmbientLightUpdated { ambient } => {
            Some(ServerMessage::AmbientLightUpdated {
                ambient: ambient.clone(),
            })
        }
        ServerMessage::MapUpdated { url } => Some(ServerMessage::MapUpdated { url: url.clone() }),
        ServerMessage::GridUpdated { grid } => {
            Some(ServerMessage::GridUpdated { grid: grid.clone() })
        }
        ServerMessage::FogUpdated {
            enabled,
            explorer_mode,
            reveals,
            reset_memory,
        } => Some(ServerMessage::FogUpdated {
            enabled: *enabled,
            explorer_mode: *explorer_mode,
            reveals: reveals.clone(),
            reset_memory: *reset_memory,
        }),
        ServerMessage::FogMemoryUpdated {
            scene_id,
            revision,
            reset,
            added_shapes,
        } => Some(ServerMessage::FogMemoryUpdated {
            scene_id: scene_id.clone(),
            revision: *revision,
            reset: *reset,
            added_shapes: added_shapes.clone(),
        }),
        ServerMessage::WallsUpdated { walls } => Some(ServerMessage::WallsUpdated {
            walls: project_walls_for_player(walls),
        }),
        ServerMessage::WallRemoved { id } => Some(ServerMessage::WallRemoved { id: id.clone() }),
        ServerMessage::TemplatesUpdated { templates } => Some(ServerMessage::TemplatesUpdated {
            templates: templates.clone(),
        }),
        ServerMessage::WeatherUpdated { weather } => Some(ServerMessage::WeatherUpdated {
            weather: weather.clone(),
        }),
        ServerMessage::AmbienceUpdated { ambience } => Some(ServerMessage::AmbienceUpdated {
            ambience: ambience.clone(),
        }),
        ServerMessage::LightningTriggered => Some(ServerMessage::LightningTriggered),
        ServerMessage::AudioUpdated { audio } => Some(ServerMessage::AudioUpdated {
            audio: audio.clone(),
        }),
        ServerMessage::SfxPlayed { sfx } => Some(ServerMessage::SfxPlayed { sfx: sfx.clone() }),
        ServerMessage::MapPinged {
            sender,
            x,
            y,
            color,
        } => Some(ServerMessage::MapPinged {
            sender: sender.clone(),
            x: *x,
            y: *y,
            color: color.clone(),
        }),
    }
}

fn chat_visibility_allows(rule: &RoomChatVisibility, vis_ids: &HashSet<String>) -> bool {
    match rule {
        RoomChatVisibility::Unrestricted => true,
        RoomChatVisibility::RequireAnyTokenVisible(ids) => {
            ids.iter().any(|id| vis_ids.contains(id))
        }
        RoomChatVisibility::RequireAllTokensVisible(ids) => {
            !ids.is_empty() && ids.iter().all(|id| vis_ids.contains(id))
        }
    }
}

fn collect_projected_tokens_by_ids(
    ids: &[String],
    snap: &SceneVisibilitySnapshot,
    identity: &SessionIdentity,
) -> Vec<Token> {
    ids.iter()
        .filter_map(|id| snap.tokens.get(id))
        .filter_map(|tok| project_token_for_player(tok, identity, &snap.layers_state))
        .collect()
}

fn push_entered_and_left_diffs(
    out: &mut Vec<ServerMessage>,
    entered_ids: &[String],
    left_ids: &[String],
    skip_id: Option<&str>,
    prefer_single_add: bool,
    snap: &SceneVisibilitySnapshot,
    identity: &SessionIdentity,
) {
    for id in left_ids {
        if skip_id != Some(id.as_str()) {
            out.push(ServerMessage::TokenRemoved { id: id.clone() });
        }
    }
    let filtered_enter: Vec<String> = entered_ids
        .iter()
        .filter(|id| skip_id != Some(id.as_str()))
        .cloned()
        .collect();
    let added = collect_projected_tokens_by_ids(&filtered_enter, snap, identity);
    if added.len() == 1 && prefer_single_add {
        out.push(ServerMessage::TokenAdded {
            token: added.into_iter().next().expect("un token agregado"),
        });
    } else if !added.is_empty() {
        out.push(ServerMessage::TokensAdded { tokens: added });
    }
}

/// Aplica la política de privacidad de combate sobre un turno ya filtrado:
/// - Los turnos ocultos no avanzan `public_round` ni emiten eventos si no había un turno visible previo.
/// - Al pasar de un turno visible a uno oculto, emite una única limpieza (`active_turn_id: None`)
///   conservando la ronda pública para no dejar resaltado el token anterior.
/// - Los incrementos de `public_round` solo ocurren (+1) cuando un turno visible progresa de ronda interna.
fn apply_turn_projection(
    internal_round: u32,
    filtered_turn: Option<String>,
    combat_view: &mut PlayerCombatView,
    out: &mut Vec<ServerMessage>,
) {
    match filtered_turn {
        Some(vis_tid) => {
            match combat_view.last_seen_internal_round {
                None => {
                    combat_view.last_seen_internal_round = Some(internal_round);
                }
                Some(prev_internal) if internal_round > prev_internal => {
                    combat_view.public_round = combat_view.public_round.saturating_add(1);
                    combat_view.last_seen_internal_round = Some(internal_round);
                }
                Some(_) => {}
            }
            if combat_view.active_turn_id.as_deref() != Some(vis_tid.as_str())
                || combat_view.last_emitted_round != Some(combat_view.public_round)
            {
                combat_view.active_turn_id = Some(vis_tid.clone());
                combat_view.last_emitted_round = Some(combat_view.public_round);
                out.push(ServerMessage::TurnUpdated {
                    round: combat_view.public_round,
                    active_turn_id: Some(vis_tid),
                });
            }
        }
        None => {
            if combat_view.active_turn_id.is_some() {
                combat_view.active_turn_id = None;
                combat_view.last_emitted_round = Some(combat_view.public_round);
                out.push(ServerMessage::TurnUpdated {
                    round: combat_view.public_round,
                    active_turn_id: None,
                });
            }
        }
    }
}

fn handle_turn_updated_broadcast(
    round: u32,
    active_turn_id: &Option<String>,
    visible_ids: &HashSet<String>,
    allow_noop_reset: bool,
    combat_view: &mut PlayerCombatView,
    out: &mut Vec<ServerMessage>,
) {
    let is_explicit_reset = active_turn_id.is_none() && round == 1;
    if is_explicit_reset {
        let changed = combat_view.active_turn_id.is_some() || combat_view.public_round != 1;
        *combat_view = PlayerCombatView {
            public_round: 1,
            active_turn_id: None,
            last_seen_internal_round: None,
            last_emitted_round: Some(1),
        };
        if changed || allow_noop_reset {
            out.push(ServerMessage::TurnUpdated {
                round: 1,
                active_turn_id: None,
            });
        }
    } else {
        let filtered_turn = active_turn_id
            .as_ref()
            .filter(|tid| visible_ids.contains(*tid))
            .cloned();
        apply_turn_projection(round, filtered_turn, combat_view, out);
    }
}

fn reconcile_visible_turn(
    snap: &SceneVisibilitySnapshot,
    new_visible_ids: &HashSet<String>,
    combat_view: &mut PlayerCombatView,
    out: &mut Vec<ServerMessage>,
) {
    let next_vis_turn = snap
        .active_turn_id
        .as_ref()
        .filter(|tid| new_visible_ids.contains(*tid))
        .cloned();
    apply_turn_projection(snap.round, next_vis_turn, combat_view, out);
}

/// Filtra y reconcilia un `RoomBroadcast` para una conexión específica manteniendo consistencia
/// entre el snapshot inicial, la visibilidad espacial por jugador y los eventos incrementales.
pub fn filter_broadcast_for_player(
    event: &RoomBroadcast,
    identity: &SessionIdentity,
    known_visible_tokens: &mut HashSet<String>,
    combat_view: &mut PlayerCombatView,
) -> Vec<ServerMessage> {
    match &event.audience {
        RoomAudience::DmOnly if !identity.role.is_dm() => return Vec::new(),
        RoomAudience::PlayersOnly if identity.role.is_dm() => return Vec::new(),
        RoomAudience::SpecificUsers(allowed) if !allowed.contains(&identity.player_id) => {
            return Vec::new();
        }
        _ => {}
    }

    if identity.role.is_dm() {
        return vec![event.message.clone()];
    }

    if matches!(event.message, ServerMessage::FogMemoryUpdated { .. })
        && !matches!(event.audience, RoomAudience::SpecificUsers(_))
    {
        return Vec::new();
    }

    if let ServerMessage::SceneSwitched { .. } = &event.message {
        let Some(projected) = filter_for_player(
            &event.message,
            identity,
            &event.layers_state,
            event.visible_token_ids.as_ref(),
        ) else {
            return Vec::new();
        };
        if let ServerMessage::SceneSwitched { ref tokens, .. } = projected {
            *known_visible_tokens = tokens.iter().map(|t| t.id.clone()).collect();
        }
        let mut out = vec![projected];
        if let Some(ref snap) = event.visibility_snapshot {
            reconcile_visible_turn(snap, known_visible_tokens, combat_view, &mut out);
        } else {
            apply_turn_projection(1, None, combat_view, &mut out);
        }
        return out;
    }

    let Some(ref snap) = event.visibility_snapshot else {
        if !chat_visibility_allows(&event.chat_visibility, known_visible_tokens) {
            return Vec::new();
        }
        if let ServerMessage::TurnUpdated {
            round,
            active_turn_id,
        } = &event.message
        {
            let effective_visible: HashSet<String> = match &event.visible_token_ids {
                Some(event_vis) => known_visible_tokens
                    .intersection(event_vis)
                    .cloned()
                    .collect(),
                None => known_visible_tokens.clone(),
            };
            let mut out = Vec::new();
            handle_turn_updated_broadcast(
                *round,
                active_turn_id,
                &effective_visible,
                false,
                combat_view,
                &mut out,
            );
            return out;
        }
        return filter_for_player(
            &event.message,
            identity,
            &event.layers_state,
            event
                .visible_token_ids
                .as_ref()
                .or(Some(known_visible_tokens)),
        )
        .into_iter()
        .collect();
    };

    let new_visible_ids = compute_visible_token_ids_for_player(snap, identity);
    if !chat_visibility_allows(&event.chat_visibility, &new_visible_ids) {
        return Vec::new();
    }

    let mut entered_ids: Vec<String> = new_visible_ids
        .difference(known_visible_tokens)
        .cloned()
        .collect();
    entered_ids.sort();

    let mut left_ids: Vec<String> = known_visible_tokens
        .difference(&new_visible_ids)
        .cloned()
        .collect();
    left_ids.sort();

    let mut out = Vec::new();

    match &event.message {
        ServerMessage::TokenAdded { token } => {
            if entered_ids.iter().any(|id| id == &token.id) {
                if let Some(proj) = snap
                    .tokens
                    .get(&token.id)
                    .or(Some(token))
                    .and_then(|t| project_token_for_player(t, identity, &snap.layers_state))
                {
                    out.push(ServerMessage::TokenAdded { token: proj });
                }
            }
            push_entered_and_left_diffs(
                &mut out,
                &entered_ids,
                &left_ids,
                Some(&token.id),
                true,
                snap,
                identity,
            );
            reconcile_visible_turn(snap, &new_visible_ids, combat_view, &mut out);
        }
        ServerMessage::TokensAdded { tokens } => {
            let mut ordered_enter: Vec<String> = Vec::with_capacity(entered_ids.len());
            let mut seen_enter: HashSet<String> = HashSet::new();
            for t in tokens {
                if new_visible_ids.contains(&t.id)
                    && !known_visible_tokens.contains(&t.id)
                    && seen_enter.insert(t.id.clone())
                {
                    ordered_enter.push(t.id.clone());
                }
            }
            for id in &entered_ids {
                if seen_enter.insert(id.clone()) {
                    ordered_enter.push(id.clone());
                }
            }
            push_entered_and_left_diffs(
                &mut out,
                &ordered_enter,
                &left_ids,
                None,
                false,
                snap,
                identity,
            );
            reconcile_visible_turn(snap, &new_visible_ids, combat_view, &mut out);
        }
        ServerMessage::TokenRemoved { id } => {
            if left_ids.iter().any(|l| l == id) {
                out.push(ServerMessage::TokenRemoved { id: id.clone() });
            }
            push_entered_and_left_diffs(
                &mut out,
                &entered_ids,
                &left_ids,
                Some(id.as_str()),
                true,
                snap,
                identity,
            );
            if snap.active_turn_id.as_deref() != Some(id.as_str()) {
                reconcile_visible_turn(snap, &new_visible_ids, combat_view, &mut out);
            }
        }
        ServerMessage::TokenMoved {
            id,
            x,
            y,
            last_trail,
        } => {
            let stayed = known_visible_tokens.contains(id) && new_visible_ids.contains(id);
            if stayed {
                out.push(ServerMessage::TokenMoved {
                    id: id.clone(),
                    x: *x,
                    y: *y,
                    last_trail: last_trail.clone(),
                });
            } else if entered_ids.iter().any(|e| e == id) {
                if let Some(proj) = snap
                    .tokens
                    .get(id)
                    .and_then(|t| project_token_for_player(t, identity, &snap.layers_state))
                {
                    out.push(ServerMessage::TokenAdded { token: proj });
                }
            } else if left_ids.iter().any(|l| l == id) {
                out.push(ServerMessage::TokenRemoved { id: id.clone() });
            }
            push_entered_and_left_diffs(
                &mut out,
                &entered_ids,
                &left_ids,
                Some(id.as_str()),
                true,
                snap,
                identity,
            );
            reconcile_visible_turn(snap, &new_visible_ids, combat_view, &mut out);
        }
        ServerMessage::TokensMoved { moves } => {
            let stayed_moves: Vec<_> = moves
                .iter()
                .filter(|m| known_visible_tokens.contains(&m.id) && new_visible_ids.contains(&m.id))
                .cloned()
                .collect();
            if !stayed_moves.is_empty() {
                out.push(ServerMessage::TokensMoved {
                    moves: stayed_moves,
                });
            }
            push_entered_and_left_diffs(
                &mut out,
                &entered_ids,
                &left_ids,
                None,
                true,
                snap,
                identity,
            );
            reconcile_visible_turn(snap, &new_visible_ids, combat_view, &mut out);
        }
        ServerMessage::TokenUpdated { token } => {
            if !snap.fog_enabled {
                if new_visible_ids.contains(&token.id) {
                    if let Some(proj) =
                        project_token_for_player(token, identity, &snap.layers_state)
                    {
                        out.push(ServerMessage::TokenUpdated { token: proj });
                    }
                } else if left_ids.iter().any(|l| l == &token.id) {
                    out.push(ServerMessage::TokenRemoved {
                        id: token.id.clone(),
                    });
                }
                reconcile_visible_turn(snap, &new_visible_ids, combat_view, &mut out);
            } else {
                let stayed =
                    known_visible_tokens.contains(&token.id) && new_visible_ids.contains(&token.id);
                if stayed {
                    if let Some(proj) =
                        project_token_for_player(token, identity, &snap.layers_state)
                    {
                        out.push(ServerMessage::TokenUpdated { token: proj });
                    }
                } else if entered_ids.iter().any(|e| e == &token.id) {
                    if let Some(proj) = snap
                        .tokens
                        .get(&token.id)
                        .or(Some(token))
                        .and_then(|t| project_token_for_player(t, identity, &snap.layers_state))
                    {
                        out.push(ServerMessage::TokenAdded { token: proj });
                    }
                } else if left_ids.iter().any(|l| l == &token.id) {
                    out.push(ServerMessage::TokenRemoved {
                        id: token.id.clone(),
                    });
                }
                push_entered_and_left_diffs(
                    &mut out,
                    &entered_ids,
                    &left_ids,
                    Some(&token.id),
                    true,
                    snap,
                    identity,
                );
                reconcile_visible_turn(snap, &new_visible_ids, combat_view, &mut out);
            }
        }
        ServerMessage::TokensUpdated { tokens } => {
            if !snap.fog_enabled {
                let projected: Vec<Token> = tokens
                    .iter()
                    .filter(|t| new_visible_ids.contains(&t.id))
                    .filter_map(|t| project_token_for_player(t, identity, &snap.layers_state))
                    .collect();
                if !projected.is_empty() {
                    out.push(ServerMessage::TokensUpdated { tokens: projected });
                }
                for t in tokens {
                    if left_ids.iter().any(|l| l == &t.id) {
                        out.push(ServerMessage::TokenRemoved { id: t.id.clone() });
                    }
                }
                reconcile_visible_turn(snap, &new_visible_ids, combat_view, &mut out);
            } else {
                let stayed_tokens: Vec<Token> = tokens
                    .iter()
                    .filter(|t| {
                        known_visible_tokens.contains(&t.id) && new_visible_ids.contains(&t.id)
                    })
                    .filter_map(|t| project_token_for_player(t, identity, &snap.layers_state))
                    .collect();
                if !stayed_tokens.is_empty() {
                    out.push(ServerMessage::TokensUpdated {
                        tokens: stayed_tokens,
                    });
                }
                push_entered_and_left_diffs(
                    &mut out,
                    &entered_ids,
                    &left_ids,
                    None,
                    false,
                    snap,
                    identity,
                );
                reconcile_visible_turn(snap, &new_visible_ids, combat_view, &mut out);
            }
        }
        ServerMessage::FogUpdated { .. }
        | ServerMessage::WallsUpdated { .. }
        | ServerMessage::WallRemoved { .. }
        | ServerMessage::GridUpdated { .. }
        | ServerMessage::LayerStateUpdated { .. } => {
            if let Some(base) = filter_for_player(
                &event.message,
                identity,
                &snap.layers_state,
                Some(&new_visible_ids),
            ) {
                out.push(base);
            }
            push_entered_and_left_diffs(
                &mut out,
                &entered_ids,
                &left_ids,
                None,
                false,
                snap,
                identity,
            );
            reconcile_visible_turn(snap, &new_visible_ids, combat_view, &mut out);
        }
        ServerMessage::TurnUpdated {
            round,
            active_turn_id,
        } => {
            handle_turn_updated_broadcast(
                *round,
                active_turn_id,
                &new_visible_ids,
                !snap.fog_enabled,
                combat_view,
                &mut out,
            );
        }
        _ => {
            if let Some(projected) = filter_for_player(
                &event.message,
                identity,
                &snap.layers_state,
                Some(&new_visible_ids),
            ) {
                out.push(projected);
            }
        }
    }

    *known_visible_tokens = new_visible_ids;
    out
}
