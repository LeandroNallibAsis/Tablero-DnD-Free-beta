use std::{collections::HashMap, sync::Arc};
use tokio::sync::{broadcast, RwLock};

use crate::{
    db::Db,
    protocol::{
        AmbientSettings, AudioState, FogReveal, GridConfig, LayerConfig, MapDrawing, MapPin,
        MapProp, PinnedTemplate, RoomUser, SceneInfo, SpawnZone, Token, Wall,
    },
};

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
    pub tx: broadcast::Sender<String>,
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
    pub fn from_db(room_id: &str, db: &Db) -> Self {
        let loaded = db.load_or_create_room(room_id);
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
}

#[derive(Clone)]
pub struct AppState {
    pub rooms: Arc<RwLock<HashMap<String, Room>>>,
    pub db: Arc<Db>,
}

impl AppState {
    pub fn new(db: Db) -> Self {
        Self {
            rooms: Arc::new(RwLock::new(HashMap::new())),
            db: Arc::new(db),
        }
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
}
