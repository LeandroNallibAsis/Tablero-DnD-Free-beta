use rusqlite::{params, Connection, OptionalExtension};
use std::{collections::HashMap, sync::Mutex};
use uuid::Uuid;

use crate::{
    bestiary::builtin_srd_monsters,
    compendium::{builtin_compendium_entries, builtin_srd_manual},
    protocol::{
        AssetItem, CampaignInfo, CharacterSheet, CompendiumEntry, FogReveal, GridConfig, Handout,
        ManualInfo, MapDrawing, MapPin, MapProp, MonsterTemplate, PinnedTemplate, SceneInfo,
        Token, Wall,
    },
};

pub struct LoadedScene {
    pub id: String,
    pub map_url: Option<String>,
    pub grid: GridConfig,
    pub fog_enabled: bool,
    pub fog_explorer: bool,
    pub fog_reveals: Vec<FogReveal>,
    pub walls: Vec<Wall>,
    pub templates: Vec<PinnedTemplate>,
    pub drawings: Vec<MapDrawing>,
    pub weather: String,
    pub ambient_light: String,
    pub props: Vec<MapProp>,
    pub pins: Vec<MapPin>,
    pub tokens: HashMap<String, Token>,
}

pub struct LoadedRoom {
    pub active_scene_id: String,
    pub scenes: Vec<SceneInfo>,
    pub active_scene: LoadedScene,
    pub round: u32,
    pub active_turn_id: Option<String>,
}

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &str) -> Result<Self, rusqlite::Error> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS rooms (
                id TEXT PRIMARY KEY,
                active_scene_id TEXT NOT NULL,
                round INTEGER NOT NULL DEFAULT 1,
                active_turn_id TEXT
            );
            CREATE TABLE IF NOT EXISTS scenes (
                id TEXT PRIMARY KEY,
                room_id TEXT NOT NULL,
                name TEXT NOT NULL,
                map_url TEXT,
                fog_enabled INTEGER NOT NULL DEFAULT 0,
                fog_explorer INTEGER NOT NULL DEFAULT 1,
                fog_reveals_json TEXT NOT NULL DEFAULT '[]',
                walls_json TEXT NOT NULL DEFAULT '[]',
                templates_json TEXT NOT NULL DEFAULT '[]',
                drawings_json TEXT NOT NULL DEFAULT '[]',
                grid_json TEXT NOT NULL DEFAULT '{}',
                weather TEXT NOT NULL DEFAULT 'none',
                ambient_light TEXT NOT NULL DEFAULT 'day',
                props_json TEXT NOT NULL DEFAULT '[]',
                pins_json TEXT NOT NULL DEFAULT '[]'
            );
            CREATE TABLE IF NOT EXISTS assets (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                category TEXT NOT NULL,
                url TEXT NOT NULL,
                created_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS tokens (
                id TEXT PRIMARY KEY,
                scene_id TEXT NOT NULL,
                data_json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS bestiary (
                id TEXT PRIMARY KEY,
                data_json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS campaigns (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                gm_secret TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS handouts (
                id TEXT PRIMARY KEY,
                room_id TEXT NOT NULL,
                folder TEXT NOT NULL DEFAULT 'General',
                title TEXT NOT NULL,
                content TEXT NOT NULL DEFAULT '',
                image_url TEXT,
                visible_to_players INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS manuals (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                version TEXT NOT NULL DEFAULT '1.0',
                author TEXT NOT NULL DEFAULT '',
                description TEXT NOT NULL DEFAULT '',
                is_builtin INTEGER NOT NULL DEFAULT 0,
                enabled INTEGER NOT NULL DEFAULT 1
            );
            CREATE TABLE IF NOT EXISTS compendium_entries (
                id TEXT PRIMARY KEY,
                manual_id TEXT NOT NULL,
                category TEXT NOT NULL,
                name TEXT NOT NULL,
                data_json TEXT NOT NULL DEFAULT '{}',
                mechanics_json TEXT NOT NULL DEFAULT '{}'
            );
            ",
        )?;
        // Migraciones seguras para tablas existentes
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN walls_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN grid_json TEXT NOT NULL DEFAULT '{}'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN fog_explorer INTEGER NOT NULL DEFAULT 1",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN templates_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN drawings_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN ambient_light TEXT NOT NULL DEFAULT 'day'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN props_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN pins_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );

        // Migración incremental: insertar monstruos y entradas SRD faltantes sin duplicar ni borrar personalizados
        for m in builtin_srd_monsters() {
            if let Ok(json) = serde_json::to_string(&m) {
                let _ = conn.execute(
                    "INSERT OR IGNORE INTO bestiary (id, data_json) VALUES (?1, ?2)",
                    params![&m.id, json],
                );
            }
        }

        let srd = builtin_srd_manual();
        let _ = conn.execute(
            "INSERT OR IGNORE INTO manuals (id, title, version, author, description, is_builtin, enabled)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, 1)",
            params![&srd.id, &srd.title, &srd.version, &srd.author, &srd.description],
        );
        for entry in builtin_compendium_entries() {
            let _ = conn.execute(
                "INSERT OR IGNORE INTO compendium_entries (id, manual_id, category, name, data_json, mechanics_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    &entry.id,
                    &entry.manual_id,
                    &entry.category,
                    &entry.name,
                    &entry.data_json,
                    &entry.mechanics_json
                ],
            );
        }
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn load_or_create_room(&self, room_id: &str) -> LoadedRoom {
        let conn = self.conn.lock().unwrap();
        let existing: Option<(String, u32, Option<String>)> = conn
            .query_row(
                "SELECT active_scene_id, round, active_turn_id FROM rooms WHERE id = ?1",
                params![room_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .unwrap_or(None);

        if let Some((active_scene_id, round, active_turn_id)) = existing {
            Self::ensure_campaign_inner(&conn, room_id);
            let scenes = Self::list_scenes_inner(&conn, room_id);
            if let Some(active_scene) = Self::load_scene_inner(&conn, &active_scene_id) {
                return LoadedRoom {
                    active_scene_id,
                    scenes,
                    active_scene,
                    round,
                    active_turn_id,
                };
            }
        }

        // Crear sala, campaña y escena inicial por defecto
        Self::ensure_campaign_inner(&conn, room_id);
        let scene_id = Uuid::new_v4().to_string();
        let _ = conn.execute(
            "INSERT OR REPLACE INTO rooms (id, active_scene_id, round, active_turn_id) VALUES (?1, ?2, 1, NULL)",
            params![room_id, &scene_id],
        );
        let _ = conn.execute(
            "INSERT INTO scenes (id, room_id, name, map_url, fog_enabled, fog_reveals_json, weather) VALUES (?1, ?2, 'Escena 1', NULL, 0, '[]', 'none')",
            params![&scene_id, room_id],
        );

        let default_tokens = vec![
            Token {
                id: format!("{}-hero", &scene_id[..8]),
                label: "Guerrero".to_string(),
                x: 225.0,
                y: 225.0,
                color: "#3b82f6".to_string(),
                size: 1,
                layer: "tokens".to_string(),
                hp: 24,
                max_hp: 24,
                ac: 16,
                initiative: Some(15),
                avatar: None,
                aura_radius: 0,
                aura_color: "#38bdf8".to_string(),
                vision_range: 250.0,
                conditions: Vec::new(),
                patrol_id: None,
                owner: None,
                temp_hp: 0,
                rotation: 0.0,
                vision_angle: 360.0,
                timed_effects: Vec::new(),
                sheet: CharacterSheet::default(),
            },
            Token {
                id: format!("{}-goblin", &scene_id[..8]),
                label: "Goblin".to_string(),
                x: 375.0,
                y: 275.0,
                color: "#ef4444".to_string(),
                size: 1,
                layer: "tokens".to_string(),
                hp: 7,
                max_hp: 7,
                ac: 13,
                initiative: Some(12),
                avatar: None,
                aura_radius: 0,
                aura_color: "#ef4444".to_string(),
                vision_range: 250.0,
                conditions: Vec::new(),
                patrol_id: None,
                owner: None,
                temp_hp: 0,
                rotation: 0.0,
                vision_angle: 360.0,
                timed_effects: Vec::new(),
                sheet: CharacterSheet::default(),
            },
        ];

        let mut tokens_map = HashMap::new();
        for tok in default_tokens {
            if let Ok(json) = serde_json::to_string(&tok) {
                let _ = conn.execute(
                    "INSERT INTO tokens (id, scene_id, data_json) VALUES (?1, ?2, ?3)",
                    params![&tok.id, &scene_id, json],
                );
            }
            tokens_map.insert(tok.id.clone(), tok);
        }

        LoadedRoom {
            active_scene_id: scene_id.clone(),
            scenes: vec![SceneInfo {
                id: scene_id.clone(),
                name: "Escena 1".to_string(),
            }],
            active_scene: LoadedScene {
                id: scene_id,
                map_url: None,
                grid: GridConfig::default(),
                fog_enabled: false,
                fog_explorer: true,
                fog_reveals: Vec::new(),
                walls: Vec::new(),
                templates: Vec::new(),
                drawings: Vec::new(),
                weather: "none".to_string(),
                ambient_light: "day".to_string(),
                props: Vec::new(),
                pins: Vec::new(),
                tokens: tokens_map,
            },
            round: 1,
            active_turn_id: None,
        }
    }

    pub fn create_scene(&self, room_id: &str, name: &str) -> LoadedScene {
        let conn = self.conn.lock().unwrap();
        let scene_id = Uuid::new_v4().to_string();
        let clean_name = if name.trim().is_empty() {
            "Nueva Escena"
        } else {
            name.trim()
        };
        let _ = conn.execute(
            "INSERT INTO scenes (id, room_id, name, map_url, fog_enabled, fog_reveals_json, weather) VALUES (?1, ?2, ?3, NULL, 0, '[]', 'none')",
            params![&scene_id, room_id, clean_name],
        );
        let _ = conn.execute(
            "UPDATE rooms SET active_scene_id = ?1 WHERE id = ?2",
            params![&scene_id, room_id],
        );
        LoadedScene {
            id: scene_id,
            map_url: None,
            grid: GridConfig::default(),
            fog_enabled: false,
            fog_explorer: true,
            fog_reveals: Vec::new(),
            walls: Vec::new(),
            templates: Vec::new(),
            drawings: Vec::new(),
            weather: "none".to_string(),
            ambient_light: "day".to_string(),
            props: Vec::new(),
            pins: Vec::new(),
            tokens: HashMap::new(),
        }
    }

    pub fn load_scene(&self, scene_id: &str) -> Option<LoadedScene> {
        let conn = self.conn.lock().unwrap();
        Self::load_scene_inner(&conn, scene_id)
    }

    pub fn list_scenes(&self, room_id: &str) -> Vec<SceneInfo> {
        let conn = self.conn.lock().unwrap();
        Self::list_scenes_inner(&conn, room_id)
    }

    pub fn set_active_scene(&self, room_id: &str, scene_id: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE rooms SET active_scene_id = ?1 WHERE id = ?2",
            params![scene_id, room_id],
        );
    }

    pub fn delete_scene(&self, room_id: &str, scene_id: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        let scenes = Self::list_scenes_inner(&conn, room_id);
        if scenes.len() <= 1 {
            return None;
        }
        let _ = conn.execute("DELETE FROM tokens WHERE scene_id = ?1", params![scene_id]);
        let _ = conn.execute(
            "DELETE FROM scenes WHERE id = ?1 AND room_id = ?2",
            params![scene_id, room_id],
        );
        let remaining = Self::list_scenes_inner(&conn, room_id);
        remaining.first().map(|s| s.id.clone())
    }

    pub fn save_combat(&self, room_id: &str, round: u32, active_turn_id: Option<&str>) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE rooms SET round = ?1, active_turn_id = ?2 WHERE id = ?3",
            params![round, active_turn_id, room_id],
        );
    }

    pub fn save_token(&self, scene_id: &str, token: &Token) {
        let conn = self.conn.lock().unwrap();
        if let Ok(json) = serde_json::to_string(token) {
            let _ = conn.execute(
                "INSERT OR REPLACE INTO tokens (id, scene_id, data_json) VALUES (?1, ?2, ?3)",
                params![&token.id, scene_id, json],
            );
        }
    }

    pub fn delete_token(&self, token_id: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("DELETE FROM tokens WHERE id = ?1", params![token_id]);
    }

    pub fn save_map(&self, scene_id: &str, map_url: Option<&str>) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE scenes SET map_url = ?1 WHERE id = ?2",
            params![map_url, scene_id],
        );
    }

    pub fn save_fog(
        &self,
        scene_id: &str,
        enabled: bool,
        explorer_mode: bool,
        reveals: &[FogReveal],
    ) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(reveals).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET fog_enabled = ?1, fog_explorer = ?2, fog_reveals_json = ?3 WHERE id = ?4",
            params![
                if enabled { 1 } else { 0 },
                if explorer_mode { 1 } else { 0 },
                json,
                scene_id
            ],
        );
    }

    pub fn save_weather(&self, scene_id: &str, weather: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE scenes SET weather = ?1 WHERE id = ?2",
            params![weather, scene_id],
        );
    }

    pub fn save_ambient_light(&self, scene_id: &str, ambient: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE scenes SET ambient_light = ?1 WHERE id = ?2",
            params![ambient, scene_id],
        );
    }

    pub fn save_walls(&self, scene_id: &str, walls: &[Wall]) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(walls).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET walls_json = ?1 WHERE id = ?2",
            params![json, scene_id],
        );
    }

    pub fn save_templates(&self, scene_id: &str, templates: &[PinnedTemplate]) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(templates).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET templates_json = ?1 WHERE id = ?2",
            params![json, scene_id],
        );
    }

    pub fn save_drawings(&self, scene_id: &str, drawings: &[MapDrawing]) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(drawings).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET drawings_json = ?1 WHERE id = ?2",
            params![json, scene_id],
        );
    }

    pub fn save_props(&self, scene_id: &str, props: &[MapProp]) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(props).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET props_json = ?1 WHERE id = ?2",
            params![json, scene_id],
        );
    }

    pub fn save_pins(&self, scene_id: &str, pins: &[MapPin]) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(pins).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET pins_json = ?1 WHERE id = ?2",
            params![json, scene_id],
        );
    }

    pub fn list_assets(&self) -> Vec<AssetItem> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT id, name, category, url, created_at FROM assets ORDER BY created_at DESC, name ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map([], |r| {
            Ok(AssetItem {
                id: r.get(0)?,
                name: r.get(1)?,
                category: r.get(2)?,
                url: r.get(3)?,
                created_at: r.get(4)?,
            })
        });
        match rows {
            Ok(iter) => iter.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn save_asset(&self, asset: &AssetItem) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT OR REPLACE INTO assets (id, name, category, url, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![&asset.id, &asset.name, &asset.category, &asset.url, asset.created_at],
        );
    }

    pub fn delete_asset(&self, id: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("DELETE FROM assets WHERE id = ?1", params![id]);
    }

    pub fn save_grid(&self, scene_id: &str, grid: &GridConfig) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(grid).unwrap_or_else(|_| "{}".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET grid_json = ?1 WHERE id = ?2",
            params![json, scene_id],
        );
    }

    pub fn list_bestiary(&self) -> Vec<MonsterTemplate> {
        let conn = self.conn.lock().unwrap();
        let mut list = Vec::new();
        if let Ok(mut stmt) = conn.prepare("SELECT data_json FROM bestiary") {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                for json in rows.flatten() {
                    if let Ok(m) = serde_json::from_str::<MonsterTemplate>(&json) {
                        list.push(m);
                    }
                }
            }
        }
        list.sort_by(|a, b| a.xp.cmp(&b.xp).then_with(|| a.name.cmp(&b.name)));
        list
    }

    pub fn get_monster(&self, id: &str) -> Option<MonsterTemplate> {
        let conn = self.conn.lock().unwrap();
        let json: Option<String> = conn
            .query_row(
                "SELECT data_json FROM bestiary WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        json.and_then(|j| serde_json::from_str(&j).ok())
    }

    pub fn save_monster(&self, monster: &MonsterTemplate) {
        let conn = self.conn.lock().unwrap();
        if let Ok(json) = serde_json::to_string(monster) {
            let _ = conn.execute(
                "INSERT OR REPLACE INTO bestiary (id, data_json) VALUES (?1, ?2)",
                params![&monster.id, json],
            );
        }
    }

    pub fn delete_monster(&self, id: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("DELETE FROM bestiary WHERE id = ?1", params![id]);
    }

    fn ensure_campaign_inner(conn: &Connection, room_id: &str) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let _ = conn.execute(
            "INSERT OR IGNORE INTO campaigns (id, name, description, gm_secret, created_at) VALUES (?1, ?2, '', '', ?3)",
            params![room_id, room_id, now],
        );
    }

    pub fn list_campaigns(&self) -> Vec<CampaignInfo> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT c.id, c.name, c.description, c.gm_secret, (SELECT COUNT(*) FROM scenes s WHERE s.room_id = c.id)
             FROM campaigns c ORDER BY c.created_at DESC, c.id ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map([], |r| {
            let secret: String = r.get(3)?;
            let count: i64 = r.get(4)?;
            Ok(CampaignInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                has_gm_pin: !secret.trim().is_empty(),
                scene_count: count.max(0) as usize,
            })
        });
        match rows {
            Ok(iter) => iter.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn get_campaign(&self, room_id: &str) -> CampaignInfo {
        let conn = self.conn.lock().unwrap();
        Self::ensure_campaign_inner(&conn, room_id);
        conn.query_row(
            "SELECT c.id, c.name, c.description, c.gm_secret, (SELECT COUNT(*) FROM scenes s WHERE s.room_id = c.id)
             FROM campaigns c WHERE c.id = ?1",
            params![room_id],
            |r| {
                let secret: String = r.get(3)?;
                let count: i64 = r.get(4)?;
                Ok(CampaignInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    has_gm_pin: !secret.trim().is_empty(),
                    scene_count: count.max(0) as usize,
                })
            },
        )
        .unwrap_or(CampaignInfo {
            id: room_id.to_string(),
            name: room_id.to_string(),
            description: String::new(),
            has_gm_pin: false,
            scene_count: 1,
        })
    }

    pub fn create_campaign(&self, id: &str, name: &str, description: &str, gm_secret: &str) -> CampaignInfo {
        let conn = self.conn.lock().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let _ = conn.execute(
            "INSERT OR REPLACE INTO campaigns (id, name, description, gm_secret, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, name, description, gm_secret.trim(), now],
        );
        CampaignInfo {
            id: id.to_string(),
            name: name.to_string(),
            description: description.to_string(),
            has_gm_pin: !gm_secret.trim().is_empty(),
            scene_count: 0,
        }
    }

    pub fn update_campaign(&self, room_id: &str, name: &str, description: &str, gm_secret: Option<&str>) -> CampaignInfo {
        {
            let conn = self.conn.lock().unwrap();
            Self::ensure_campaign_inner(&conn, room_id);
            if let Some(secret) = gm_secret {
                let _ = conn.execute(
                    "UPDATE campaigns SET name = ?1, description = ?2, gm_secret = ?3 WHERE id = ?4",
                    params![name, description, secret.trim(), room_id],
                );
            } else {
                let _ = conn.execute(
                    "UPDATE campaigns SET name = ?1, description = ?2 WHERE id = ?3",
                    params![name, description, room_id],
                );
            }
        }
        self.get_campaign(room_id)
    }

    pub fn delete_campaign(&self, room_id: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "DELETE FROM tokens WHERE scene_id IN (SELECT id FROM scenes WHERE room_id = ?1)",
            params![room_id],
        );
        let _ = conn.execute("DELETE FROM scenes WHERE room_id = ?1", params![room_id]);
        let _ = conn.execute("DELETE FROM handouts WHERE room_id = ?1", params![room_id]);
        let _ = conn.execute("DELETE FROM rooms WHERE id = ?1", params![room_id]);
        let _ = conn.execute("DELETE FROM campaigns WHERE id = ?1", params![room_id]);
    }

    pub fn verify_gm_secret(&self, room_id: &str, provided: Option<&str>) -> bool {
        let conn = self.conn.lock().unwrap();
        let stored: String = conn
            .query_row(
                "SELECT gm_secret FROM campaigns WHERE id = ?1",
                params![room_id],
                |r| r.get(0),
            )
            .unwrap_or_default();
        let expected = stored.trim();
        if expected.is_empty() {
            return true;
        }
        provided.map(|p| p.trim() == expected).unwrap_or(false)
    }

    pub fn list_handouts(&self, room_id: &str) -> Vec<Handout> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT id, folder, title, content, image_url, visible_to_players, updated_at
             FROM handouts WHERE room_id = ?1 ORDER BY folder ASC, updated_at DESC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map(params![room_id], |r| {
            let vis: i32 = r.get(5)?;
            Ok(Handout {
                id: r.get(0)?,
                folder: r.get(1)?,
                title: r.get(2)?,
                content: r.get(3)?,
                image_url: r.get(4)?,
                visible_to_players: vis != 0,
                updated_at: r.get(6)?,
            })
        });
        match rows {
            Ok(iter) => iter.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn upsert_handout(&self, room_id: &str, handout: &Handout) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT OR REPLACE INTO handouts (id, room_id, folder, title, content, image_url, visible_to_players, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                &handout.id,
                room_id,
                &handout.folder,
                &handout.title,
                &handout.content,
                &handout.image_url,
                if handout.visible_to_players { 1 } else { 0 },
                handout.updated_at,
            ],
        );
    }

    pub fn delete_handout(&self, room_id: &str, id: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "DELETE FROM handouts WHERE id = ?1 AND room_id = ?2",
            params![id, room_id],
        );
    }

    pub fn show_handout_to_players(&self, room_id: &str, id: &str) -> Option<Handout> {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE handouts SET visible_to_players = 1 WHERE id = ?1 AND room_id = ?2",
            params![id, room_id],
        );
        conn.query_row(
            "SELECT id, folder, title, content, image_url, visible_to_players, updated_at
             FROM handouts WHERE id = ?1 AND room_id = ?2",
            params![id, room_id],
            |r| {
                let vis: i32 = r.get(5)?;
                Ok(Handout {
                    id: r.get(0)?,
                    folder: r.get(1)?,
                    title: r.get(2)?,
                    content: r.get(3)?,
                    image_url: r.get(4)?,
                    visible_to_players: vis != 0,
                    updated_at: r.get(6)?,
                })
            },
        )
        .optional()
        .unwrap_or(None)
    }

    pub fn list_manuals(&self) -> Vec<ManualInfo> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT m.id, m.title, m.version, m.author, m.description, m.is_builtin, m.enabled,
                    (SELECT COUNT(*) FROM compendium_entries e WHERE e.manual_id = m.id)
             FROM manuals m ORDER BY m.is_builtin DESC, m.title ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map([], |r| {
            let builtin: i32 = r.get(5)?;
            let enabled: i32 = r.get(6)?;
            let count: i64 = r.get(7)?;
            Ok(ManualInfo {
                id: r.get(0)?,
                title: r.get(1)?,
                version: r.get(2)?,
                author: r.get(3)?,
                description: r.get(4)?,
                is_builtin: builtin != 0,
                enabled: enabled != 0,
                entry_count: count.max(0) as usize,
            })
        });
        match rows {
            Ok(iter) => iter.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn toggle_manual(&self, id: &str, enabled: bool) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE manuals SET enabled = ?1 WHERE id = ?2",
            params![if enabled { 1 } else { 0 }, id],
        );
    }

    pub fn delete_manual(&self, id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        let is_builtin: i32 = conn
            .query_row(
                "SELECT is_builtin FROM manuals WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .unwrap_or(1);
        if is_builtin != 0 {
            return false;
        }
        let _ = conn.execute(
            "DELETE FROM compendium_entries WHERE manual_id = ?1",
            params![id],
        );
        let _ = conn.execute("DELETE FROM manuals WHERE id = ?1", params![id]);
        true
    }

    pub fn import_manual(
        &self,
        manual: &ManualInfo,
        entries: &[CompendiumEntry],
        monsters: &[MonsterTemplate],
    ) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT OR REPLACE INTO manuals (id, title, version, author, description, is_builtin, enabled)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
            params![
                &manual.id,
                &manual.title,
                &manual.version,
                &manual.author,
                &manual.description,
                if manual.enabled { 1 } else { 0 }
            ],
        );
        for entry in entries {
            let eid = if entry.id.trim().is_empty() {
                Uuid::new_v4().to_string()
            } else {
                entry.id.clone()
            };
            let _ = conn.execute(
                "INSERT OR REPLACE INTO compendium_entries (id, manual_id, category, name, data_json, mechanics_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    eid,
                    &manual.id,
                    &entry.category,
                    &entry.name,
                    &entry.data_json,
                    &entry.mechanics_json
                ],
            );
        }
        for monster in monsters {
            if let Ok(json) = serde_json::to_string(monster) {
                let _ = conn.execute(
                    "INSERT OR REPLACE INTO bestiary (id, data_json) VALUES (?1, ?2)",
                    params![&monster.id, json],
                );
            }
        }
    }

    pub fn list_compendium(&self, only_enabled: bool) -> Vec<CompendiumEntry> {
        let conn = self.conn.lock().unwrap();
        let sql = if only_enabled {
            "SELECT e.id, e.manual_id, e.category, e.name, e.data_json, e.mechanics_json
             FROM compendium_entries e
             INNER JOIN manuals m ON m.id = e.manual_id
             WHERE m.enabled = 1
             ORDER BY e.category ASC, e.name ASC"
        } else {
            "SELECT id, manual_id, category, name, data_json, mechanics_json
             FROM compendium_entries ORDER BY category ASC, name ASC"
        };
        let mut stmt = match conn.prepare(sql) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map([], |r| {
            Ok(CompendiumEntry {
                id: r.get(0)?,
                manual_id: r.get(1)?,
                category: r.get(2)?,
                name: r.get(3)?,
                data_json: r.get(4)?,
                mechanics_json: r.get(5)?,
            })
        });
        match rows {
            Ok(iter) => iter.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn upsert_compendium_entry(&self, entry: &CompendiumEntry) {
        let conn = self.conn.lock().unwrap();
        // Asegurar que exista un manual destino si es custom
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM manuals WHERE id = ?1",
                params![&entry.manual_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if exists == 0 {
            let _ = conn.execute(
                "INSERT INTO manuals (id, title, version, author, description, is_builtin, enabled)
                 VALUES (?1, 'Manual Personalizado', '1.0', 'Usuario', 'Entradas creadas desde el tablero', 0, 1)",
                params![&entry.manual_id],
            );
        }
        let _ = conn.execute(
            "INSERT OR REPLACE INTO compendium_entries (id, manual_id, category, name, data_json, mechanics_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                &entry.id,
                &entry.manual_id,
                &entry.category,
                &entry.name,
                &entry.data_json,
                &entry.mechanics_json
            ],
        );
    }

    pub fn delete_compendium_entry(&self, id: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("DELETE FROM compendium_entries WHERE id = ?1", params![id]);
    }

    fn list_scenes_inner(conn: &Connection, room_id: &str) -> Vec<SceneInfo> {
        let mut stmt = match conn.prepare("SELECT id, name FROM scenes WHERE room_id = ?1") {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map(params![room_id], |row| {
            Ok(SceneInfo {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        });
        match rows {
            Ok(iter) => iter.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    fn load_scene_inner(conn: &Connection, scene_id: &str) -> Option<LoadedScene> {
        let row: Option<(
            Option<String>,
            i32,
            i32,
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            String,
        )> = conn
            .query_row(
                "SELECT map_url, fog_enabled, fog_explorer, fog_reveals_json, walls_json, templates_json, drawings_json, grid_json, weather, ambient_light, props_json, pins_json FROM scenes WHERE id = ?1",
                params![scene_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                        r.get(10)?,
                        r.get(11)?,
                    ))
                },
            )
            .optional()
            .unwrap_or(None);

        let (
            map_url,
            fog_int,
            fog_exp_int,
            fog_json,
            walls_json,
            templates_json,
            drawings_json,
            grid_json,
            weather,
            ambient_light,
            props_json,
            pins_json,
        ) = row?;
        let fog_reveals: Vec<FogReveal> = serde_json::from_str(&fog_json).unwrap_or_default();
        let walls: Vec<Wall> = serde_json::from_str(&walls_json).unwrap_or_default();
        let templates: Vec<PinnedTemplate> =
            serde_json::from_str(&templates_json).unwrap_or_default();
        let drawings: Vec<MapDrawing> = serde_json::from_str(&drawings_json).unwrap_or_default();
        let grid: GridConfig = serde_json::from_str(&grid_json).unwrap_or_default();
        let props: Vec<MapProp> = serde_json::from_str(&props_json).unwrap_or_default();
        let pins: Vec<MapPin> = serde_json::from_str(&pins_json).unwrap_or_default();

        let mut tokens = HashMap::new();
        if let Ok(mut stmt) = conn.prepare("SELECT data_json FROM tokens WHERE scene_id = ?1") {
            if let Ok(rows) = stmt.query_map(params![scene_id], |r| r.get::<_, String>(0)) {
                for json in rows.flatten() {
                    if let Ok(tok) = serde_json::from_str::<Token>(&json) {
                        tokens.insert(tok.id.clone(), tok);
                    }
                }
            }
        }

        Some(LoadedScene {
            id: scene_id.to_string(),
            map_url,
            grid,
            fog_enabled: fog_int != 0,
            fog_explorer: fog_exp_int != 0,
            fog_reveals,
            walls,
            templates,
            drawings,
            weather,
            ambient_light,
            props,
            pins,
            tokens,
        })
    }
}
