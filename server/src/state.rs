use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use tokio::sync::{broadcast, mpsc, RwLock};

use crate::{
    auth::AuthRateLimiter,
    db::{Db, LoadedRoom},
    dice::{DiceRng, SystemDiceRng},
    protocol::{
        AmbientSettings, AudioState, FogReveal, GridConfig, LayerConfig, MapDrawing, MapPin,
        MapProp, PinnedTemplate, RoomUser, SceneInfo, ServerMessage, SpawnZone, Token, Wall,
    },
    visibility::{RoomChatVisibility, SceneVisibilitySnapshot},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoomAudience {
    All,
    DmOnly,
    PlayersOnly,
    SpecificUsers(HashSet<String>),
}

#[derive(Debug, Clone)]
pub struct RoomBroadcast {
    pub message: ServerMessage,
    pub audience: RoomAudience,
    pub layers_state: HashMap<String, LayerConfig>,
    pub visible_token_ids: Option<HashSet<String>>,
    pub visibility_snapshot: Option<Arc<SceneVisibilitySnapshot>>,
    pub chat_visibility: RoomChatVisibility,
}

impl RoomBroadcast {
    pub fn public(message: ServerMessage) -> Self {
        Self {
            message,
            audience: RoomAudience::All,
            layers_state: HashMap::new(),
            visible_token_ids: None,
            visibility_snapshot: None,
            chat_visibility: RoomChatVisibility::Unrestricted,
        }
    }

    pub fn dm_only(message: ServerMessage) -> Self {
        Self {
            message,
            audience: RoomAudience::DmOnly,
            layers_state: HashMap::new(),
            visible_token_ids: None,
            visibility_snapshot: None,
            chat_visibility: RoomChatVisibility::Unrestricted,
        }
    }

    pub fn players_only(
        message: ServerMessage,
        layers_state: HashMap<String, LayerConfig>,
    ) -> Self {
        Self {
            message,
            audience: RoomAudience::PlayersOnly,
            layers_state,
            visible_token_ids: None,
            visibility_snapshot: None,
            chat_visibility: RoomChatVisibility::Unrestricted,
        }
    }

    pub fn players_only_with_visible_tokens(
        message: ServerMessage,
        layers_state: HashMap<String, LayerConfig>,
        visible_token_ids: HashSet<String>,
    ) -> Self {
        Self {
            message,
            audience: RoomAudience::PlayersOnly,
            layers_state,
            visible_token_ids: Some(visible_token_ids),
            visibility_snapshot: None,
            chat_visibility: RoomChatVisibility::Unrestricted,
        }
    }

    pub fn players_only_with_snapshot(
        message: ServerMessage,
        snapshot: Arc<SceneVisibilitySnapshot>,
        chat_visibility: RoomChatVisibility,
    ) -> Self {
        let layers_state = snapshot.layers_state.clone();
        Self {
            message,
            audience: RoomAudience::PlayersOnly,
            layers_state,
            visible_token_ids: None,
            visibility_snapshot: Some(snapshot),
            chat_visibility,
        }
    }

    pub fn with_layers(
        message: ServerMessage,
        layers_state: HashMap<String, LayerConfig>,
    ) -> Self {
        Self {
            message,
            audience: RoomAudience::All,
            layers_state,
            visible_token_ids: None,
            visibility_snapshot: None,
            chat_visibility: RoomChatVisibility::Unrestricted,
        }
    }

    pub fn with_visible_tokens(
        message: ServerMessage,
        layers_state: HashMap<String, LayerConfig>,
        visible_token_ids: HashSet<String>,
    ) -> Self {
        Self {
            message,
            audience: RoomAudience::All,
            layers_state,
            visible_token_ids: Some(visible_token_ids),
            visibility_snapshot: None,
            chat_visibility: RoomChatVisibility::Unrestricted,
        }
    }

    pub fn with_snapshot(
        message: ServerMessage,
        snapshot: Arc<SceneVisibilitySnapshot>,
    ) -> Self {
        let layers_state = snapshot.layers_state.clone();
        Self {
            message,
            audience: RoomAudience::All,
            layers_state,
            visible_token_ids: None,
            visibility_snapshot: Some(snapshot),
            chat_visibility: RoomChatVisibility::Unrestricted,
        }
    }

    pub fn for_users(message: ServerMessage, player_ids: HashSet<String>) -> Self {
        Self {
            message,
            audience: RoomAudience::SpecificUsers(player_ids),
            layers_state: HashMap::new(),
            visible_token_ids: None,
            visibility_snapshot: None,
            chat_visibility: RoomChatVisibility::Unrestricted,
        }
    }
}

#[derive(Debug, Clone)]
pub enum SessionControl {
    Revoked(String),
    Replaced,
    Logout,
}

#[derive(Debug, Clone)]
pub struct CombatState {
    pub round: u32,
    pub active_turn_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FogState {
    pub enabled: bool,
    pub explorer_mode: bool,
    pub reveals: Vec<FogReveal>,
}

#[derive(Clone)]
pub struct Room {
    pub id: String,
    pub tx: broadcast::Sender<RoomBroadcast>,
    pub active_scene_id: Arc<RwLock<String>>,
    pub scenes: Arc<RwLock<Vec<SceneInfo>>>,
    pub tokens: Arc<RwLock<HashMap<String, Token>>>,
    pub map_url: Arc<RwLock<Option<String>>>,
    pub grid: Arc<RwLock<GridConfig>>,
    pub combat: Arc<RwLock<CombatState>>,
    pub fog: Arc<RwLock<FogState>>,
    pub walls: Arc<RwLock<Vec<Wall>>>,
    pub templates: Arc<RwLock<Vec<PinnedTemplate>>>,
    pub drawings: Arc<RwLock<Vec<MapDrawing>>>,
    pub weather: Arc<RwLock<String>>,
    pub ambient_light: Arc<RwLock<String>>,
    pub props: Arc<RwLock<Vec<MapProp>>>,
    pub pins: Arc<RwLock<Vec<MapPin>>>,
    pub layers_state: Arc<RwLock<HashMap<String, LayerConfig>>>,
    pub camera_locked: Arc<RwLock<bool>>,
    pub spawn_zone: Arc<RwLock<Option<SpawnZone>>>,
    pub ambience: Arc<RwLock<AmbientSettings>>,
    pub audio: Arc<RwLock<AudioState>>,
    pub users: Arc<RwLock<HashMap<String, RoomUser>>>,
}

impl Room {
    pub fn from_loaded(room_id: &str, loaded: LoadedRoom) -> Self {
        let (tx, _rx) = broadcast::channel(128);

        Self {
            id: room_id.to_string(),
            tx,
            active_scene_id: Arc::new(RwLock::new(loaded.active_scene_id)),
            scenes: Arc::new(RwLock::new(loaded.scenes)),
            tokens: Arc::new(RwLock::new(loaded.active_scene.tokens)),
            map_url: Arc::new(RwLock::new(loaded.active_scene.map_url)),
            grid: Arc::new(RwLock::new(loaded.active_scene.grid)),
            combat: Arc::new(RwLock::new(CombatState {
                round: loaded.round,
                active_turn_id: loaded.active_turn_id,
            })),
            fog: Arc::new(RwLock::new(FogState {
                enabled: loaded.active_scene.fog_enabled,
                explorer_mode: loaded.active_scene.fog_explorer,
                reveals: loaded.active_scene.fog_reveals,
            })),
            walls: Arc::new(RwLock::new(loaded.active_scene.walls)),
            templates: Arc::new(RwLock::new(loaded.active_scene.templates)),
            drawings: Arc::new(RwLock::new(loaded.active_scene.drawings)),
            weather: Arc::new(RwLock::new(loaded.active_scene.weather)),
            ambient_light: Arc::new(RwLock::new(loaded.active_scene.ambient_light)),
            props: Arc::new(RwLock::new(loaded.active_scene.props)),
            pins: Arc::new(RwLock::new(loaded.active_scene.pins)),
            layers_state: Arc::new(RwLock::new(loaded.active_scene.layers_state)),
            camera_locked: Arc::new(RwLock::new(false)),
            spawn_zone: Arc::new(RwLock::new(loaded.active_scene.spawn_zone)),
            ambience: Arc::new(RwLock::new(loaded.active_scene.ambience)),
            audio: Arc::new(RwLock::new(AudioState::default())),
            users: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn from_db(room_id: &str, db: &Db) -> Self {
        let loaded = db.load_or_create_room(room_id);
        Self::from_loaded(room_id, loaded)
    }

    /// Captura un snapshot secuencial del estado espacial de la escena sin anidar locks.
    pub async fn visibility_snapshot(&self) -> Arc<SceneVisibilitySnapshot> {
        let scene_id = self.active_scene_id.read().await.clone();
        let tokens = self.tokens.read().await.clone();
        let walls = self.walls.read().await.clone();
        let grid = self.grid.read().await.clone();
        let layers_state = self.layers_state.read().await.clone();
        let fog = self.fog.read().await.clone();
        let combat = self.combat.read().await.clone();
        Arc::new(SceneVisibilitySnapshot {
            scene_id,
            tokens,
            walls,
            grid,
            layers_state,
            fog_enabled: fog.enabled,
            fog_explorer: fog.explorer_mode,
            fog_reveals: fog.reveals,
            round: combat.round,
            active_turn_id: combat.active_turn_id,
        })
    }
}

#[derive(Clone)]
pub struct AppState {
    pub rooms: Arc<RwLock<HashMap<String, Room>>>,
    pub db: Arc<Db>,
    pub auth_limiter: Arc<AuthRateLimiter>,
    pub active_sessions: Arc<RwLock<HashMap<String, (u64, mpsc::UnboundedSender<SessionControl>)>>>,
    pub rng: Arc<dyn DiceRng>,
    next_conn_id: Arc<AtomicU64>,
}

impl AppState {
    pub fn new(db: Db) -> Self {
        Self::with_rng(db, Arc::new(SystemDiceRng))
    }

    /// Crea el estado de la aplicación con un generador RNG explícito (uso en pruebas de integración).
    pub fn with_rng(db: Db, rng: Arc<dyn DiceRng>) -> Self {
        Self {
            rooms: Arc::new(RwLock::new(HashMap::new())),
            db: Arc::new(db),
            auth_limiter: Arc::new(AuthRateLimiter::default()),
            active_sessions: Arc::new(RwLock::new(HashMap::new())),
            rng,
            next_conn_id: Arc::new(AtomicU64::new(1)),
        }
    }

    pub fn allocate_conn_id(&self) -> u64 {
        self.next_conn_id.fetch_add(1, Ordering::Relaxed)
    }

    pub async fn get_or_create_room(&self, room_id: &str) -> Room {
        let rooms = self.rooms.read().await;
        if let Some(room) = rooms.get(room_id) {
            return room.clone();
        }
        drop(rooms);

        let mut rooms = self.rooms.write().await;
        rooms
            .entry(room_id.to_string())
            .or_insert_with(|| Room::from_db(room_id, &self.db))
            .clone()
    }

    pub async fn get_existing_room(&self, room_id: &str) -> Option<Room> {
        {
            let rooms = self.rooms.read().await;
            if let Some(room) = rooms.get(room_id) {
                return Some(room.clone());
            }
        }

        let loaded = self.db.load_existing_room(room_id)?;
        let mut rooms = self.rooms.write().await;
        Some(
            rooms
                .entry(room_id.to_string())
                .or_insert_with(|| Room::from_loaded(room_id, loaded))
                .clone(),
        )
    }

    pub async fn register_active_session(
        &self,
        session_id: &str,
        conn_id: u64,
        ctrl_tx: mpsc::UnboundedSender<SessionControl>,
    ) {
        let old = {
            let mut map = self.active_sessions.write().await;
            map.insert(session_id.to_string(), (conn_id, ctrl_tx))
        };
        if let Some((old_conn_id, old_tx)) = old {
            if old_conn_id != conn_id {
                let _ = old_tx.send(SessionControl::Replaced);
            }
        }
    }

    pub async fn unregister_active_session(&self, session_id: &str, conn_id: u64) {
        let mut map = self.active_sessions.write().await;
        if let Some((current_id, _)) = map.get(session_id) {
            if *current_id == conn_id {
                map.remove(session_id);
            }
        }
    }

    pub async fn notify_session_control(&self, session_id: &str, ctrl: SessionControl) {
        let tx = {
            let map = self.active_sessions.read().await;
            map.get(session_id).map(|(_, tx)| tx.clone())
        };
        if let Some(tx) = tx {
            let _ = tx.send(ctrl);
        }
    }
}
