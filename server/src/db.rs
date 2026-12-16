use rusqlite::{params, Connection, OptionalExtension};
use std::{collections::HashMap, sync::Mutex};
use uuid::Uuid;

use crate::{
    auth::{
        hash_host_credential_for_migration, is_valid_host_credential_hash, now_unix_secs,
        sanitize_display_name, verify_host_credential, SessionIdentity, SessionRole,
    },
    bestiary::builtin_srd_monsters,
    compendium::{builtin_compendium_entries, builtin_srd_manual},
    fog_memory::merge_fog_memory_shapes,
    protocol::{
        AmbientSettings, AssetFolder, AssetItem, CampaignInfo, CharacterSheet, CompendiumEntry,
        FogMemoryShape, FogMemorySnapshot, FogReveal, GridConfig, Handout, InviteSummary,
        LayerConfig, ManualInfo, MapDrawing, MapPin, MapProp, MonsterTemplate, PinnedTemplate,
        SceneInfo, SessionSummary, SpawnZone, Token, Wall,
    },
    validation::{validate_fog_memory_shape, MAX_FOG_MEMORY_SHAPES},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbWriteError {
    ProtectedBuiltin,
    NotFound,
    DbError(String),
}

fn db_err(e: impl std::fmt::Display) -> DbWriteError {
    DbWriteError::DbError(e.to_string())
}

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
    pub layers_state: HashMap<String, LayerConfig>,
    pub spawn_zone: Option<SpawnZone>,
    pub ambience: AmbientSettings,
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
        let mut conn = Connection::open(path)?;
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
                pins_json TEXT NOT NULL DEFAULT '[]',
                layers_json TEXT NOT NULL DEFAULT '{}',
                spawn_zone_json TEXT,
                ambience_json TEXT NOT NULL DEFAULT '{}'
            );
            CREATE TABLE IF NOT EXISTS assets (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                category TEXT NOT NULL,
                url TEXT NOT NULL,
                folder TEXT NOT NULL DEFAULT 'General',
                visibility TEXT NOT NULL DEFAULT 'private',
                tags_json TEXT NOT NULL DEFAULT '[]',
                created_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS asset_folders (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                category TEXT NOT NULL DEFAULT 'all',
                visibility TEXT NOT NULL DEFAULT 'private'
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
            CREATE TABLE IF NOT EXISTS room_host_credentials (
                room_id TEXT PRIMARY KEY,
                credential_hash TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                rotated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS room_players (
                id TEXT PRIMARY KEY,
                room_id TEXT NOT NULL,
                display_name TEXT NOT NULL,
                role TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                revoked_at INTEGER
            );
            CREATE INDEX IF NOT EXISTS idx_room_players_room ON room_players(room_id);
            CREATE TABLE IF NOT EXISTS room_invites (
                id TEXT PRIMARY KEY,
                room_id TEXT NOT NULL,
                code_hash TEXT NOT NULL UNIQUE,
                created_by_player_id TEXT NOT NULL,
                max_uses INTEGER NOT NULL DEFAULT 1,
                uses_count INTEGER NOT NULL DEFAULT 0,
                expires_at INTEGER NOT NULL,
                revoked_at INTEGER,
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_room_invites_room ON room_invites(room_id);
            CREATE TABLE IF NOT EXISTS auth_sessions (
                id TEXT PRIMARY KEY,
                room_id TEXT NOT NULL,
                player_id TEXT NOT NULL,
                role TEXT NOT NULL,
                token_hash TEXT NOT NULL UNIQUE,
                created_at INTEGER NOT NULL,
                expires_at INTEGER NOT NULL,
                revoked_at INTEGER,
                last_seen_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_auth_sessions_room ON auth_sessions(room_id);
            CREATE INDEX IF NOT EXISTS idx_auth_sessions_player ON auth_sessions(player_id);
            CREATE TABLE IF NOT EXISTS player_fog_memory (
                room_id TEXT NOT NULL,
                scene_id TEXT NOT NULL,
                player_id TEXT NOT NULL,
                revision INTEGER NOT NULL DEFAULT 0,
                shapes_json TEXT NOT NULL DEFAULT '[]',
                updated_at INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (room_id, scene_id, player_id)
            );
            CREATE INDEX IF NOT EXISTS idx_player_fog_memory_room_scene ON player_fog_memory(room_id, scene_id);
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
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN layers_json TEXT NOT NULL DEFAULT '{}'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN spawn_zone_json TEXT",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE scenes ADD COLUMN ambience_json TEXT NOT NULL DEFAULT '{}'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE assets ADD COLUMN folder TEXT NOT NULL DEFAULT 'General'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE assets ADD COLUMN visibility TEXT NOT NULL DEFAULT 'private'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE assets ADD COLUMN tags_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE campaigns ADD COLUMN private_notes TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE campaigns ADD COLUMN allow_guest INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE campaigns ADD COLUMN disabled_manuals_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );

        // Migración segura S1-A: convertir secretos DM heredados en texto plano a Argon2id de forma atómica
        if let Err(err) = migrate_legacy_host_credentials(&mut conn) {
            eprintln!("[db] Error en migración de credenciales heredadas: {}", err);
            return Err(rusqlite::Error::ToSqlConversionFailure(Box::new(
                std::io::Error::new(std::io::ErrorKind::Other, err),
            )));
        }

        // Migración segura S1-B: resolver propietarios heredados por nombre a player_id estable cuando no hay ambigüedad
        if let Err(err) = migrate_legacy_token_owners(&mut conn) {
            eprintln!("[db] Error en migración de propietarios de tokens: {}", err);
            return Err(rusqlite::Error::ToSqlConversionFailure(Box::new(
                std::io::Error::new(std::io::ErrorKind::Other, err),
            )));
        }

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

    pub fn room_exists(&self, room_id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM rooms WHERE id = ?1) OR EXISTS(SELECT 1 FROM campaigns WHERE id = ?1)",
            params![room_id],
            |r| r.get::<_, bool>(0),
        )
        .unwrap_or(false)
    }

    pub fn load_existing_room(&self, room_id: &str) -> Option<LoadedRoom> {
        let conn = self.conn.lock().unwrap();
        let existing: Option<(String, u32, Option<String>)> = conn
            .query_row(
                "SELECT active_scene_id, round, active_turn_id FROM rooms WHERE id = ?1",
                params![room_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .unwrap_or(None);

        let (active_scene_id, round, active_turn_id) = existing?;
        Self::ensure_campaign_inner(&conn, room_id);
        let scenes = Self::list_scenes_inner(&conn, room_id);
        let active_scene = Self::load_scene_inner_for_room(&conn, room_id, &active_scene_id)?;
        Some(LoadedRoom {
            active_scene_id,
            scenes,
            active_scene,
            round,
            active_turn_id,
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
            if let Some(active_scene) = Self::load_scene_inner_for_room(&conn, room_id, &active_scene_id) {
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
                team: "players".to_string(),
                hide_name: false,
                light_radius: 0.0,
                light_color: "#f59e0b".to_string(),
                display_2d: "circle".to_string(),
                display_3d: "standee".to_string(),
                model_id: None,
                last_trail: Vec::new(),
                sheet: CharacterSheet::default(),
            },
            Token {
                id: format!("{}-goblin", &scene_id[..8]),
                label: "Goblin".to_string(),
                x: 375.0,
                y: 275.0,
                color: "#ef4444".to_string(),
                size: 1,
                layer: "rivals".to_string(),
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
                team: "rivals".to_string(),
                hide_name: false,
                light_radius: 0.0,
                light_color: "#f59e0b".to_string(),
                display_2d: "circle".to_string(),
                display_3d: "standee".to_string(),
                model_id: None,
                last_trail: Vec::new(),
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
                layers_state: HashMap::new(),
                spawn_zone: None,
                ambience: AmbientSettings::default(),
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
            layers_state: HashMap::new(),
            spawn_zone: None,
            ambience: AmbientSettings::default(),
            tokens: HashMap::new(),
        }
    }

    pub fn clone_scene(
        &self,
        room_id: &str,
        source_scene_id: &str,
        new_name: &str,
    ) -> Option<LoadedScene> {
        let mut conn = self.conn.lock().unwrap();
        let src = Self::load_scene_inner_for_room(&conn, room_id, source_scene_id)?;
        let new_id = Uuid::new_v4().to_string();
        let clean_name = if new_name.trim().is_empty() {
            "Escena (Copia)"
        } else {
            new_name.trim()
        };

        let mut new_props = src.props.clone();
        for p in &mut new_props {
            p.id = Uuid::new_v4().to_string();
        }
        let mut new_pins = src.pins.clone();
        for p in &mut new_pins {
            p.id = Uuid::new_v4().to_string();
        }
        let mut new_walls = src.walls.clone();
        for w in &mut new_walls {
            w.id = Uuid::new_v4().to_string();
        }
        let mut new_templates = src.templates.clone();
        for t in &mut new_templates {
            t.id = Uuid::new_v4().to_string();
        }
        let mut new_drawings = src.drawings.clone();
        for d in &mut new_drawings {
            d.id = Uuid::new_v4().to_string();
        }

        let grid_json = serde_json::to_string(&src.grid).unwrap_or_else(|_| "{}".into());
        let fog_json = serde_json::to_string(&src.fog_reveals).unwrap_or_else(|_| "[]".into());
        let walls_json = serde_json::to_string(&new_walls).unwrap_or_else(|_| "[]".into());
        let templates_json = serde_json::to_string(&new_templates).unwrap_or_else(|_| "[]".into());
        let drawings_json = serde_json::to_string(&new_drawings).unwrap_or_else(|_| "[]".into());
        let props_json = serde_json::to_string(&new_props).unwrap_or_else(|_| "[]".into());
        let pins_json = serde_json::to_string(&new_pins).unwrap_or_else(|_| "[]".into());
        let layers_json = serde_json::to_string(&src.layers_state).unwrap_or_else(|_| "{}".into());
        let spawn_zone_json: Option<String> = src
            .spawn_zone
            .as_ref()
            .and_then(|sz| serde_json::to_string(sz).ok());
        let ambience_json = serde_json::to_string(&src.ambience).unwrap_or_else(|_| "{}".into());

        let tx = conn.transaction().ok()?;
        let _ = tx.execute(
            "INSERT INTO scenes (id, room_id, name, map_url, fog_enabled, fog_explorer, fog_reveals_json, walls_json, templates_json, drawings_json, grid_json, weather, ambient_light, props_json, pins_json, layers_json, spawn_zone_json, ambience_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            params![
                &new_id,
                room_id,
                clean_name,
                &src.map_url,
                if src.fog_enabled { 1 } else { 0 },
                if src.fog_explorer { 1 } else { 0 },
                fog_json,
                walls_json,
                templates_json,
                drawings_json,
                grid_json,
                &src.weather,
                &src.ambient_light,
                props_json,
                pins_json,
                layers_json,
                spawn_zone_json,
                ambience_json,
            ],
        );

        let mut new_tokens = HashMap::new();
        for tok in src.tokens.values() {
            let mut cloned_tok = tok.clone();
            cloned_tok.id = Uuid::new_v4().to_string();
            if let Ok(json) = serde_json::to_string(&cloned_tok) {
                let _ = tx.execute(
                    "INSERT INTO tokens (id, scene_id, data_json) VALUES (?1, ?2, ?3)",
                    params![&cloned_tok.id, &new_id, json],
                );
                new_tokens.insert(cloned_tok.id.clone(), cloned_tok);
            }
        }
        let _ = tx.execute(
            "UPDATE rooms SET active_scene_id = ?1 WHERE id = ?2",
            params![&new_id, room_id],
        );
        let _ = tx.commit();

        Some(LoadedScene {
            id: new_id,
            map_url: src.map_url,
            grid: src.grid,
            fog_enabled: src.fog_enabled,
            fog_explorer: src.fog_explorer,
            fog_reveals: src.fog_reveals,
            walls: new_walls,
            templates: new_templates,
            drawings: new_drawings,
            weather: src.weather,
            ambient_light: src.ambient_light,
            props: new_props,
            pins: new_pins,
            layers_state: src.layers_state,
            spawn_zone: src.spawn_zone,
            ambience: src.ambience,
            tokens: new_tokens,
        })
    }

    pub fn load_scene_for_room(&self, room_id: &str, scene_id: &str) -> Option<LoadedScene> {
        let conn = self.conn.lock().unwrap();
        Self::load_scene_inner_for_room(&conn, room_id, scene_id)
    }

    pub fn list_scenes(&self, room_id: &str) -> Vec<SceneInfo> {
        let conn = self.conn.lock().unwrap();
        Self::list_scenes_inner(&conn, room_id)
    }

    pub fn set_active_scene(&self, room_id: &str, scene_id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE rooms
             SET active_scene_id = ?1
             WHERE id = ?2
               AND EXISTS (SELECT 1 FROM scenes WHERE id = ?1 AND room_id = ?2)",
            params![scene_id, room_id],
        )
        .map(|n| n > 0)
        .unwrap_or(false)
    }

    pub fn delete_scene(&self, room_id: &str, scene_id: &str) -> Option<String> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().ok()?;
        let scenes = Self::list_scenes_inner(&tx, room_id);
        if scenes.len() <= 1 || !scenes.iter().any(|s| s.id == scene_id) {
            return None;
        }
        let deleted_scene = tx
            .execute(
                "DELETE FROM scenes WHERE id = ?1 AND room_id = ?2",
                params![scene_id, room_id],
            )
            .ok()?;
        if deleted_scene == 0 {
            return None;
        }
        tx.execute("DELETE FROM tokens WHERE scene_id = ?1", params![scene_id])
            .ok()?;
        tx.execute(
            "DELETE FROM player_fog_memory WHERE room_id = ?1 AND scene_id = ?2",
            params![room_id, scene_id],
        )
        .ok()?;
        let remaining = Self::list_scenes_inner(&tx, room_id);
        let fallback_id = remaining.first().map(|s| s.id.clone())?;
        tx.commit().ok()?;
        Some(fallback_id)
    }

    pub fn save_combat(&self, room_id: &str, round: u32, active_turn_id: Option<&str>) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE rooms SET round = ?1, active_turn_id = ?2 WHERE id = ?3",
            params![round, active_turn_id, room_id],
        );
    }

    pub fn save_token(&self, room_id: &str, scene_id: &str, token: &Token) -> bool {
        let mut conn = self.conn.lock().unwrap();
        let json = match serde_json::to_string(token) {
            Ok(j) => j,
            Err(_) => return false,
        };
        let Ok(tx) = conn.transaction() else {
            return false;
        };
        let scene_in_room: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM scenes WHERE id = ?1 AND room_id = ?2)",
                params![scene_id, room_id],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if !scene_in_room {
            return false;
        }
        let existing_token_room: Option<String> = tx
            .query_row(
                "SELECT s.room_id FROM tokens t JOIN scenes s ON t.scene_id = s.id WHERE t.id = ?1",
                params![&token.id],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        if let Some(existing_room) = existing_token_room {
            if existing_room != room_id {
                return false;
            }
        }
        let updated = tx
            .execute(
                "INSERT OR REPLACE INTO tokens (id, scene_id, data_json) VALUES (?1, ?2, ?3)",
                params![&token.id, scene_id, json],
            )
            .is_ok();
        if !updated {
            return false;
        }
        tx.commit().is_ok()
    }

    /// Persiste atómicamente un lote de tokens verificando que todos pertenecen a la escena y sala activas.
    pub fn save_tokens_in_scene(&self, room_id: &str, scene_id: &str, tokens: &[Token]) -> bool {
        if tokens.is_empty() {
            return true;
        }
        let mut conn = self.conn.lock().unwrap();
        let Ok(tx) = conn.transaction() else {
            return false;
        };
        let scene_in_room: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM scenes WHERE id = ?1 AND room_id = ?2)",
                params![scene_id, room_id],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if !scene_in_room {
            return false;
        }

        for token in tokens {
            let Ok(json) = serde_json::to_string(token) else {
                return false;
            };
            let existing_loc: Option<(String, String)> = tx
                .query_row(
                    "SELECT t.scene_id, s.room_id FROM tokens t JOIN scenes s ON t.scene_id = s.id WHERE t.id = ?1",
                    params![&token.id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .unwrap_or(None);
            if let Some((existing_scene, existing_room)) = existing_loc {
                if existing_room != room_id || existing_scene != scene_id {
                    return false;
                }
            }
            if tx
                .execute(
                    "INSERT OR REPLACE INTO tokens (id, scene_id, data_json) VALUES (?1, ?2, ?3)",
                    params![&token.id, scene_id, json],
                )
                .is_err()
            {
                return false;
            }
        }
        tx.commit().is_ok()
    }

    pub fn delete_token(&self, room_id: &str, token_id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM tokens
             WHERE id = ?1
               AND scene_id IN (SELECT id FROM scenes WHERE room_id = ?2)",
            params![token_id, room_id],
        )
        .map(|n| n > 0)
        .unwrap_or(false)
    }

    pub fn save_map(&self, room_id: &str, scene_id: &str, map_url: Option<&str>) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE scenes SET map_url = ?1 WHERE id = ?2 AND room_id = ?3",
            params![map_url, scene_id, room_id],
        )
        .map(|n| n > 0)
        .unwrap_or(false)
    }

    pub fn save_fog(
        &self,
        room_id: &str,
        scene_id: &str,
        enabled: bool,
        explorer_mode: bool,
        reveals: &[FogReveal],
    ) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(reveals).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET fog_enabled = ?1, fog_explorer = ?2, fog_reveals_json = ?3 WHERE id = ?4 AND room_id = ?5",
            params![
                if enabled { 1 } else { 0 },
                if explorer_mode { 1 } else { 0 },
                json,
                scene_id,
                room_id
            ],
        );
    }

    fn scene_belongs_to_room_inner(conn: &Connection, room_id: &str, scene_id: &str) -> bool {
        if room_id.trim().is_empty() || scene_id.trim().is_empty() {
            return false;
        }
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM scenes WHERE id = ?1 AND room_id = ?2)",
            params![scene_id, room_id],
            |r| r.get::<_, bool>(0),
        )
        .unwrap_or(false)
    }

    fn parse_valid_fog_shapes(raw_json: &str) -> Vec<FogMemoryShape> {
        let parsed: Vec<FogMemoryShape> = serde_json::from_str(raw_json).unwrap_or_default();
        parsed
            .into_iter()
            .filter(|shape| validate_fog_memory_shape(shape).is_ok())
            .take(MAX_FOG_MEMORY_SHAPES)
            .collect()
    }

    pub fn scene_belongs_to_room(&self, room_id: &str, scene_id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        Self::scene_belongs_to_room_inner(&conn, room_id, scene_id)
    }

    pub fn player_belongs_to_room(&self, room_id: &str, player_id: &str) -> bool {
        if room_id.trim().is_empty() || player_id.trim().is_empty() {
            return false;
        }
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM room_players WHERE id = ?1 AND room_id = ?2)",
            params![player_id, room_id],
            |r| r.get::<_, bool>(0),
        )
        .unwrap_or(false)
    }

    pub fn load_player_fog_memory(
        &self,
        room_id: &str,
        scene_id: &str,
        player_id: &str,
    ) -> FogMemorySnapshot {
        if player_id.trim().is_empty() {
            return FogMemorySnapshot {
                scene_id: scene_id.to_string(),
                revision: 0,
                shapes: Vec::new(),
            };
        }
        let conn = self.conn.lock().unwrap();
        if !Self::scene_belongs_to_room_inner(&conn, room_id, scene_id) {
            return FogMemorySnapshot::default();
        }
        let row: Option<(i64, String)> = conn
            .query_row(
                "SELECT revision, shapes_json FROM player_fog_memory WHERE room_id = ?1 AND scene_id = ?2 AND player_id = ?3",
                params![room_id, scene_id, player_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .unwrap_or(None);

        match row {
            Some((rev, json)) => FogMemorySnapshot {
                scene_id: scene_id.to_string(),
                revision: rev.max(0) as u64,
                shapes: Self::parse_valid_fog_shapes(&json),
            },
            None => FogMemorySnapshot {
                scene_id: scene_id.to_string(),
                revision: 0,
                shapes: Vec::new(),
            },
        }
    }

    pub fn list_scene_fog_memory(
        &self,
        room_id: &str,
        scene_id: &str,
    ) -> Vec<(String, FogMemorySnapshot)> {
        let conn = self.conn.lock().unwrap();
        if !Self::scene_belongs_to_room_inner(&conn, room_id, scene_id) {
            return Vec::new();
        }
        let Ok(mut stmt) = conn.prepare(
            "SELECT player_id, revision, shapes_json
             FROM player_fog_memory
             WHERE room_id = ?1 AND scene_id = ?2
             ORDER BY player_id ASC",
        ) else {
            return Vec::new();
        };
        let rows = stmt
            .query_map(params![room_id, scene_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .ok();
        let Some(rows) = rows else {
            return Vec::new();
        };
        rows.filter_map(|res| res.ok())
            .map(|(player_id, rev, json)| {
                let snap = FogMemorySnapshot {
                    scene_id: scene_id.to_string(),
                    revision: rev.max(0) as u64,
                    shapes: Self::parse_valid_fog_shapes(&json),
                };
                (player_id, snap)
            })
            .collect()
    }

    pub fn merge_player_fog_memory(
        &self,
        room_id: &str,
        scene_id: &str,
        player_id: &str,
        new_shapes: &[FogMemoryShape],
    ) -> Option<(u64, Vec<FogMemoryShape>)> {
        if new_shapes.is_empty() || player_id.trim().is_empty() {
            return None;
        }
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().ok()?;
        if !Self::scene_belongs_to_room_inner(&tx, room_id, scene_id) {
            return None;
        }
        let current: Option<(i64, String)> = tx
            .query_row(
                "SELECT revision, shapes_json
                 FROM player_fog_memory
                 WHERE room_id = ?1 AND scene_id = ?2 AND player_id = ?3",
                params![room_id, scene_id, player_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .unwrap_or(None);

        let (current_rev, mut existing) = match current {
            Some((rev, json)) => (rev.max(0) as u64, Self::parse_valid_fog_shapes(&json)),
            None => (0u64, Vec::new()),
        };

        let added = merge_fog_memory_shapes(&mut existing, new_shapes);
        if added.is_empty() {
            return None;
        }

        let next_rev = current_rev.saturating_add(1);
        let next_json = serde_json::to_string(&existing).ok()?;
        let now = now_unix_secs();
        tx.execute(
            "INSERT INTO player_fog_memory (room_id, scene_id, player_id, revision, shapes_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(room_id, scene_id, player_id) DO UPDATE SET
                 revision = excluded.revision,
                 shapes_json = excluded.shapes_json,
                 updated_at = excluded.updated_at",
            params![room_id, scene_id, player_id, next_rev as i64, next_json, now],
        )
        .ok()?;
        tx.commit().ok()?;
        Some((next_rev, added))
    }

    pub fn reset_fog_memory(
        &self,
        room_id: &str,
        scene_id: &str,
        target_player_id: Option<&str>,
    ) -> Option<Vec<(String, u64)>> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().ok()?;
        if !Self::scene_belongs_to_room_inner(&tx, room_id, scene_id) {
            return None;
        }
        let now = now_unix_secs();
        if let Some(pid) = target_player_id {
            let trimmed = pid.trim();
            if trimmed.is_empty() {
                return None;
            }
            let current_rev: u64 = tx
                .query_row(
                    "SELECT revision FROM player_fog_memory WHERE room_id = ?1 AND scene_id = ?2 AND player_id = ?3",
                    params![room_id, scene_id, trimmed],
                    |r| r.get::<_, i64>(0),
                )
                .optional()
                .unwrap_or(None)
                .map(|v| v.max(0) as u64)
                .unwrap_or(0);
            let next_rev = current_rev.saturating_add(1);
            tx.execute(
                "INSERT INTO player_fog_memory (room_id, scene_id, player_id, revision, shapes_json, updated_at)
                 VALUES (?1, ?2, ?3, ?4, '[]', ?5)
                 ON CONFLICT(room_id, scene_id, player_id) DO UPDATE SET
                     revision = excluded.revision,
                     shapes_json = '[]',
                     updated_at = excluded.updated_at",
                params![room_id, scene_id, trimmed, next_rev as i64, now],
            )
            .ok()?;
            tx.commit().ok()?;
            return Some(vec![(trimmed.to_string(), next_rev)]);
        }

        let players: Vec<(String, u64)> = {
            let mut stmt = tx
                .prepare(
                    "SELECT player_id, revision FROM player_fog_memory WHERE room_id = ?1 AND scene_id = ?2",
                )
                .ok()?;
            let rows = stmt
                .query_map(params![room_id, scene_id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                })
                .ok()?;
            rows.filter_map(|res| res.ok())
                .map(|(pid, rev)| (pid, rev.max(0) as u64))
                .collect()
        };
        tx.execute(
            "UPDATE player_fog_memory
             SET revision = revision + 1, shapes_json = '[]', updated_at = ?1
             WHERE room_id = ?2 AND scene_id = ?3",
            params![now, room_id, scene_id],
        )
        .ok()?;
        tx.commit().ok()?;
        Some(
            players
                .into_iter()
                .map(|(pid, rev)| (pid, rev.saturating_add(1)))
                .collect(),
        )
    }

    pub fn save_weather(&self, room_id: &str, scene_id: &str, weather: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE scenes SET weather = ?1 WHERE id = ?2 AND room_id = ?3",
            params![weather, scene_id, room_id],
        );
    }

    pub fn save_ambient_light(&self, room_id: &str, scene_id: &str, ambient: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE scenes SET ambient_light = ?1 WHERE id = ?2 AND room_id = ?3",
            params![ambient, scene_id, room_id],
        );
    }

    pub fn save_walls(&self, room_id: &str, scene_id: &str, walls: &[Wall]) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(walls).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET walls_json = ?1 WHERE id = ?2 AND room_id = ?3",
            params![json, scene_id, room_id],
        );
    }

    pub fn save_templates(&self, room_id: &str, scene_id: &str, templates: &[PinnedTemplate]) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(templates).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET templates_json = ?1 WHERE id = ?2 AND room_id = ?3",
            params![json, scene_id, room_id],
        );
    }

    pub fn save_drawings(&self, room_id: &str, scene_id: &str, drawings: &[MapDrawing]) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(drawings).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET drawings_json = ?1 WHERE id = ?2 AND room_id = ?3",
            params![json, scene_id, room_id],
        );
    }

    pub fn save_props(&self, room_id: &str, scene_id: &str, props: &[MapProp]) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(props).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET props_json = ?1 WHERE id = ?2 AND room_id = ?3",
            params![json, scene_id, room_id],
        );
    }

    pub fn save_pins(&self, room_id: &str, scene_id: &str, pins: &[MapPin]) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(pins).unwrap_or_else(|_| "[]".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET pins_json = ?1 WHERE id = ?2 AND room_id = ?3",
            params![json, scene_id, room_id],
        );
    }

    pub fn save_layers_state(
        &self,
        room_id: &str,
        scene_id: &str,
        layers: &HashMap<String, LayerConfig>,
    ) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(layers).unwrap_or_else(|_| "{}".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET layers_json = ?1 WHERE id = ?2 AND room_id = ?3",
            params![json, scene_id, room_id],
        );
    }

    pub fn save_spawn_zone(&self, room_id: &str, scene_id: &str, spawn_zone: Option<&SpawnZone>) {
        let conn = self.conn.lock().unwrap();
        let json: Option<String> = spawn_zone.and_then(|sz| serde_json::to_string(sz).ok());
        let _ = conn.execute(
            "UPDATE scenes SET spawn_zone_json = ?1 WHERE id = ?2 AND room_id = ?3",
            params![json, scene_id, room_id],
        );
    }

    pub fn save_ambience(&self, room_id: &str, scene_id: &str, ambience: &AmbientSettings) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(ambience).unwrap_or_else(|_| "{}".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET ambience_json = ?1 WHERE id = ?2 AND room_id = ?3",
            params![json, scene_id, room_id],
        );
    }

    pub fn list_assets(&self) -> Vec<AssetItem> {
        self.list_assets_filtered(false)
    }

    pub fn list_public_assets(&self) -> Vec<AssetItem> {
        self.list_assets_filtered(true)
    }

    fn list_assets_filtered(&self, public_only: bool) -> Vec<AssetItem> {
        let conn = self.conn.lock().unwrap();
        let sql = if public_only {
            "SELECT id, name, category, url, folder, visibility, tags_json, created_at
             FROM assets
             WHERE visibility = 'public'
               AND folder NOT IN (SELECT name FROM asset_folders WHERE visibility = 'private')
             ORDER BY created_at DESC, name ASC"
        } else {
            "SELECT id, name, category, url, folder, visibility, tags_json, created_at FROM assets ORDER BY created_at DESC, name ASC"
        };
        let mut stmt = match conn.prepare(sql) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map([], |r| {
            let tags_raw: String = r.get(6)?;
            let tags: Vec<String> = serde_json::from_str(&tags_raw).unwrap_or_default();
            Ok(AssetItem {
                id: r.get(0)?,
                name: r.get(1)?,
                category: r.get(2)?,
                url: r.get(3)?,
                folder: r.get(4)?,
                visibility: r.get(5)?,
                tags,
                created_at: r.get(7)?,
            })
        });
        match rows {
            Ok(iter) => iter.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn save_asset(&self, asset: &AssetItem) {
        let conn = self.conn.lock().unwrap();
        let tags_json = serde_json::to_string(&asset.tags).unwrap_or_else(|_| "[]".to_string());
        let folder = if asset.folder.trim().is_empty() {
            "General"
        } else {
            asset.folder.trim()
        };
        let visibility = if asset.visibility == "public" {
            "public"
        } else {
            "private"
        };
        let _ = conn.execute(
            "INSERT OR REPLACE INTO assets (id, name, category, url, folder, visibility, tags_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                &asset.id,
                &asset.name,
                &asset.category,
                &asset.url,
                folder,
                visibility,
                tags_json,
                asset.created_at
            ],
        );
    }

    pub fn delete_asset(&self, id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM assets WHERE id = ?1", params![id])
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    pub fn list_asset_folders(&self) -> Vec<AssetFolder> {
        self.list_asset_folders_filtered(false)
    }

    pub fn list_public_asset_folders(&self) -> Vec<AssetFolder> {
        self.list_asset_folders_filtered(true)
    }

    fn list_asset_folders_filtered(&self, public_only: bool) -> Vec<AssetFolder> {
        let conn = self.conn.lock().unwrap();
        let sql = if public_only {
            "SELECT id, name, category, visibility FROM asset_folders WHERE visibility = 'public' ORDER BY name ASC"
        } else {
            "SELECT id, name, category, visibility FROM asset_folders ORDER BY name ASC"
        };
        let mut stmt = match conn.prepare(sql) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map([], |r| {
            Ok(AssetFolder {
                id: r.get(0)?,
                name: r.get(1)?,
                category: r.get(2)?,
                visibility: r.get(3)?,
            })
        });
        match rows {
            Ok(iter) => iter.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn save_asset_folder(&self, folder: &AssetFolder) {
        let conn = self.conn.lock().unwrap();
        let prev_name: Option<String> = conn
            .query_row(
                "SELECT name FROM asset_folders WHERE id = ?1",
                params![&folder.id],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        let vis = if folder.visibility == "public" {
            "public"
        } else {
            "private"
        };
        let cat = if folder.category.trim().is_empty() {
            "all"
        } else {
            folder.category.trim()
        };
        let _ = conn.execute(
            "INSERT OR REPLACE INTO asset_folders (id, name, category, visibility) VALUES (?1, ?2, ?3, ?4)",
            params![&folder.id, folder.name.trim(), cat, vis],
        );
        if let Some(old_name) = prev_name {
            if old_name != folder.name.trim() {
                let _ = conn.execute(
                    "UPDATE assets SET folder = ?1 WHERE folder = ?2",
                    params![folder.name.trim(), old_name],
                );
            }
        }
    }

    pub fn delete_asset_folder(&self, id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        let name: Option<String> = conn
            .query_row(
                "SELECT name FROM asset_folders WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        if let Some(fname) = name {
            let _ = conn.execute(
                "UPDATE assets SET folder = 'General' WHERE folder = ?1",
                params![fname],
            );
        }
        conn.execute("DELETE FROM asset_folders WHERE id = ?1", params![id])
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    pub fn save_grid(&self, room_id: &str, scene_id: &str, grid: &GridConfig) {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(grid).unwrap_or_else(|_| "{}".to_string());
        let _ = conn.execute(
            "UPDATE scenes SET grid_json = ?1 WHERE id = ?2 AND room_id = ?3",
            params![json, scene_id, room_id],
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
            "SELECT c.id, c.name, c.description,
                    EXISTS(SELECT 1 FROM room_host_credentials h WHERE h.room_id = c.id),
                    (SELECT COUNT(*) FROM scenes s WHERE s.room_id = c.id),
                    c.allow_guest,
                    c.disabled_manuals_json
             FROM campaigns c ORDER BY c.created_at DESC, c.id ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map([], |r| {
            let has_pin: bool = r.get(3)?;
            let count: i64 = r.get(4)?;
            let allow_guest_int: i64 = r.get(5).unwrap_or(0);
            let disabled_json: String = r.get(6).unwrap_or_else(|_| "[]".to_string());
            let disabled_manuals: Vec<String> = serde_json::from_str(&disabled_json).unwrap_or_default();
            Ok(CampaignInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                has_gm_pin: has_pin,
                scene_count: count.max(0) as usize,
                // Nunca exponer notas privadas ni secretos en listado público
                private_notes: String::new(),
                allow_guest: allow_guest_int != 0,
                disabled_manuals,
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
            "SELECT c.id, c.name, c.description,
                    EXISTS(SELECT 1 FROM room_host_credentials h WHERE h.room_id = c.id),
                    (SELECT COUNT(*) FROM scenes s WHERE s.room_id = c.id),
                    c.private_notes,
                    c.allow_guest,
                    c.disabled_manuals_json
             FROM campaigns c WHERE c.id = ?1",
            params![room_id],
            |r| {
                let has_pin: bool = r.get(3)?;
                let count: i64 = r.get(4)?;
                let private_notes: String = r.get(5).unwrap_or_default();
                let allow_guest_int: i64 = r.get(6).unwrap_or(0);
                let disabled_json: String = r.get(7).unwrap_or_else(|_| "[]".to_string());
                let disabled_manuals: Vec<String> = serde_json::from_str(&disabled_json).unwrap_or_default();
                Ok(CampaignInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    has_gm_pin: has_pin,
                    scene_count: count.max(0) as usize,
                    private_notes,
                    allow_guest: allow_guest_int != 0,
                    disabled_manuals,
                })
            },
        )
        .unwrap_or(CampaignInfo {
            id: room_id.to_string(),
            name: room_id.to_string(),
            description: String::new(),
            has_gm_pin: false,
            scene_count: 1,
            private_notes: String::new(),
            allow_guest: false,
            disabled_manuals: Vec::new(),
        })
    }

    pub fn create_campaign(
        &self,
        id: &str,
        name: &str,
        description: &str,
        credential_hash: &str,
    ) -> Result<CampaignInfo, String> {
        let mut conn = self.conn.lock().unwrap();
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM campaigns WHERE id = ?1) OR EXISTS(SELECT 1 FROM rooms WHERE id = ?1)",
                params![id],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if exists {
            return Err("Ya existe una sala o campaña con ese identificador.".to_string());
        }
        let now = now_unix_secs();
        let tx = conn
            .transaction()
            .map_err(|e| format!("Error iniciando transacción: {}", e))?;
        tx.execute(
            "INSERT INTO campaigns (id, name, description, gm_secret, created_at) VALUES (?1, ?2, ?3, '', ?4)",
            params![id, name, description, now],
        )
        .map_err(|e| format!("Error creando campaña: {}", e))?;
        tx.execute(
            "INSERT INTO room_host_credentials (room_id, credential_hash, created_at, rotated_at)
             VALUES (?1, ?2, ?3, ?3)",
            params![id, credential_hash, now],
        )
        .map_err(|e| format!("Error guardando credencial de anfitrión: {}", e))?;
        tx.commit()
            .map_err(|e| format!("Error confirmando creación de campaña: {}", e))?;

        Ok(CampaignInfo {
            id: id.to_string(),
            name: name.to_string(),
            description: description.to_string(),
            has_gm_pin: true,
            scene_count: 1,
            private_notes: String::new(),
            allow_guest: false,
            disabled_manuals: Vec::new(),
        })
    }

    pub fn update_campaign(
        &self,
        room_id: &str,
        name: &str,
        description: &str,
        credential_hash: Option<&str>,
        private_notes: Option<&str>,
        allow_guest: Option<bool>,
        disabled_manuals: Option<&[String]>,
    ) -> CampaignInfo {
        {
            let conn = self.conn.lock().unwrap();
            Self::ensure_campaign_inner(&conn, room_id);
            let _ = conn.execute(
                "UPDATE campaigns SET name = ?1, description = ?2, gm_secret = '' WHERE id = ?3",
                params![name, description, room_id],
            );
            if let Some(new_hash) = credential_hash {
                let now = now_unix_secs();
                let _ = conn.execute(
                    "INSERT INTO room_host_credentials (room_id, credential_hash, created_at, rotated_at)
                     VALUES (?1, ?2, ?3, ?3)
                     ON CONFLICT(room_id) DO UPDATE SET credential_hash = excluded.credential_hash, rotated_at = excluded.rotated_at",
                    params![room_id, new_hash, now],
                );
            }
            if let Some(pnotes) = private_notes {
                let _ = conn.execute(
                    "UPDATE campaigns SET private_notes = ?1 WHERE id = ?2",
                    params![pnotes, room_id],
                );
            }
            if let Some(guest) = allow_guest {
                let _ = conn.execute(
                    "UPDATE campaigns SET allow_guest = ?1 WHERE id = ?2",
                    params![if guest { 1 } else { 0 }, room_id],
                );
            }
            if let Some(disabled) = disabled_manuals {
                let json = serde_json::to_string(disabled).unwrap_or_else(|_| "[]".to_string());
                let _ = conn.execute(
                    "UPDATE campaigns SET disabled_manuals_json = ?1 WHERE id = ?2",
                    params![json, room_id],
                );
            }
        }
        self.get_campaign(room_id)
    }

    pub fn delete_campaign(&self, room_id: &str) {
        let mut conn = self.conn.lock().unwrap();
        if let Ok(tx) = conn.transaction() {
            let _ = tx.execute("DELETE FROM tokens WHERE scene_id IN (SELECT id FROM scenes WHERE room_id = ?1)", params![room_id]);
            let _ = tx.execute("DELETE FROM player_fog_memory WHERE room_id = ?1", params![room_id]);
            let _ = tx.execute("DELETE FROM scenes WHERE room_id = ?1", params![room_id]);
            let _ = tx.execute("DELETE FROM handouts WHERE room_id = ?1", params![room_id]);
            let _ = tx.execute("DELETE FROM auth_sessions WHERE room_id = ?1", params![room_id]);
            let _ = tx.execute("DELETE FROM room_invites WHERE room_id = ?1", params![room_id]);
            let _ = tx.execute("DELETE FROM room_players WHERE room_id = ?1", params![room_id]);
            let _ = tx.execute(
                "DELETE FROM room_host_credentials WHERE room_id = ?1",
                params![room_id],
            );
            let _ = tx.execute("DELETE FROM rooms WHERE id = ?1", params![room_id]);
            let _ = tx.execute("DELETE FROM campaigns WHERE id = ?1", params![room_id]);
            let _ = tx.commit();
        }
    }

    pub fn verify_host_credential(&self, room_id: &str, provided: Option<&str>) -> bool {
        let Some(candidate) = provided.map(str::trim).filter(|s| !s.is_empty()) else {
            return false;
        };
        let stored_hash: Option<String> = {
            let conn = self.conn.lock().unwrap();
            conn.query_row(
                "SELECT credential_hash FROM room_host_credentials WHERE room_id = ?1",
                params![room_id],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None)
        };
        let Some(hash) = stored_hash else {
            return false;
        };
        verify_host_credential(candidate, &hash)
    }

    pub fn create_player_and_session(
        &self,
        room_id: &str,
        display_name: &str,
        role: SessionRole,
        token_hash: &str,
        ttl_secs: i64,
    ) -> Result<SessionIdentity, String> {
        let mut conn = self.conn.lock().unwrap();
        let now = now_unix_secs();
        let expires_at = now + ttl_secs.max(60);
        let player_id = Uuid::new_v4().to_string();
        let session_id = Uuid::new_v4().to_string();
        let fallback = if role.is_dm() { "DM" } else { "Aventurero" };
        let clean_name = sanitize_display_name(Some(display_name), fallback);

        let tx = conn
            .transaction()
            .map_err(|e| format!("Error iniciando transacción de sesión: {}", e))?;
        tx.execute(
            "INSERT INTO room_players (id, room_id, display_name, role, created_at, revoked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL)",
            params![&player_id, room_id, &clean_name, role.as_str(), now],
        )
        .map_err(|e| format!("Error registrando jugador: {}", e))?;
        tx.execute(
            "INSERT INTO auth_sessions (id, room_id, player_id, role, token_hash, created_at, expires_at, revoked_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?6)",
            params![
                &session_id,
                room_id,
                &player_id,
                role.as_str(),
                token_hash,
                now,
                expires_at
            ],
        )
        .map_err(|e| format!("Error registrando sesión: {}", e))?;
        tx.commit()
            .map_err(|e| format!("Error confirmando sesión: {}", e))?;

        Ok(SessionIdentity {
            session_id,
            room_id: room_id.to_string(),
            player_id,
            player_name: clean_name,
            role,
            authenticated: true,
            created_at: now,
            expires_at,
        })
    }

    pub fn validate_session_token(
        &self,
        token_hash: &str,
        expected_room_id: Option<&str>,
    ) -> Option<SessionIdentity> {
        let conn = self.conn.lock().unwrap();
        let now = now_unix_secs();
        let row = conn
            .query_row(
                "SELECT s.id, s.room_id, s.player_id, p.display_name, s.role, s.created_at, s.expires_at,
                        s.revoked_at, p.revoked_at
                 FROM auth_sessions s
                 INNER JOIN room_players p ON p.id = s.player_id AND p.room_id = s.room_id
                 WHERE s.token_hash = ?1",
                params![token_hash],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(5)?,
                        r.get::<_, i64>(6)?,
                        r.get::<_, Option<i64>>(7)?,
                        r.get::<_, Option<i64>>(8)?,
                    ))
                },
            )
            .optional()
            .unwrap_or(None)?;

        let (
            session_id,
            room_id,
            player_id,
            player_name,
            role_str,
            created_at,
            expires_at,
            session_revoked,
            player_revoked,
        ) = row;

        if session_revoked.is_some() || player_revoked.is_some() || expires_at <= now {
            return None;
        }
        if let Some(expected) = expected_room_id {
            if room_id != expected {
                return None;
            }
        }
        let role = SessionRole::from_db_str(&role_str)?;
        let _ = conn.execute(
            "UPDATE auth_sessions SET last_seen_at = ?1 WHERE id = ?2",
            params![now, &session_id],
        );

        Some(SessionIdentity {
            session_id,
            room_id,
            player_id,
            player_name,
            role,
            authenticated: true,
            created_at,
            expires_at,
        })
    }

    pub fn is_session_active(&self, session_id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        let now = now_unix_secs();
        conn.query_row(
            "SELECT EXISTS(
                SELECT 1
                FROM auth_sessions s
                INNER JOIN room_players p ON p.id = s.player_id AND p.room_id = s.room_id
                WHERE s.id = ?1
                  AND s.revoked_at IS NULL
                  AND p.revoked_at IS NULL
                  AND s.expires_at > ?2
            )",
            params![session_id, now],
            |r| r.get::<_, bool>(0),
        )
        .unwrap_or(false)
    }

    pub fn revoke_session_by_id(&self, room_id: &str, session_id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        let now = now_unix_secs();
        conn.execute(
            "UPDATE auth_sessions SET revoked_at = ?1 WHERE id = ?2 AND room_id = ?3 AND revoked_at IS NULL",
            params![now, session_id, room_id],
        )
        .map(|rows| rows > 0)
        .unwrap_or(false)
    }

    pub fn revoke_session_by_token_hash(&self, token_hash: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        let now = now_unix_secs();
        let session_id: Option<String> = conn
            .query_row(
                "SELECT id FROM auth_sessions WHERE token_hash = ?1 AND revoked_at IS NULL",
                params![token_hash],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        if let Some(ref sid) = session_id {
            let _ = conn.execute(
                "UPDATE auth_sessions SET revoked_at = ?1 WHERE id = ?2",
                params![now, sid],
            );
        }
        session_id
    }

    pub fn list_room_sessions(&self, room_id: &str) -> Vec<SessionSummary> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT s.id, s.room_id, s.player_id, p.display_name, s.role, s.created_at, s.expires_at, s.last_seen_at, s.revoked_at
             FROM auth_sessions s
             INNER JOIN room_players p ON p.id = s.player_id
             WHERE s.room_id = ?1
             ORDER BY s.created_at DESC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map(params![room_id], |r| {
            let max_uses_role: String = r.get(4)?;
            Ok(SessionSummary {
                id: r.get(0)?,
                room_id: r.get(1)?,
                player_id: r.get(2)?,
                player_name: r.get(3)?,
                role: max_uses_role,
                created_at: r.get(5)?,
                expires_at: r.get(6)?,
                last_seen_at: r.get(7)?,
                revoked_at: r.get(8)?,
            })
        });
        match rows {
            Ok(iter) => iter.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn create_invite(
        &self,
        room_id: &str,
        created_by_player_id: &str,
        code_hash: &str,
        max_uses: u32,
        ttl_secs: i64,
    ) -> Result<InviteSummary, String> {
        let conn = self.conn.lock().unwrap();
        let now = now_unix_secs();
        let expires_at = now + ttl_secs.max(60);
        let id = Uuid::new_v4().to_string();
        let safe_max_uses = max_uses.clamp(1, 50);
        conn.execute(
            "INSERT INTO room_invites (id, room_id, code_hash, created_by_player_id, max_uses, uses_count, expires_at, revoked_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, NULL, ?7)",
            params![
                &id,
                room_id,
                code_hash,
                created_by_player_id,
                safe_max_uses as i64,
                expires_at,
                now
            ],
        )
        .map_err(|e| format!("Error creando invitación: {}", e))?;

        Ok(InviteSummary {
            id,
            room_id: room_id.to_string(),
            created_by_player_id: created_by_player_id.to_string(),
            max_uses: safe_max_uses,
            uses_count: 0,
            expires_at,
            created_at: now,
            revoked_at: None,
        })
    }

    pub fn consume_invite_and_create_session(
        &self,
        room_id: &str,
        code_hash: &str,
        display_name: &str,
        token_hash: &str,
        session_ttl_secs: i64,
    ) -> Result<SessionIdentity, String> {
        let mut conn = self.conn.lock().unwrap();
        let now = now_unix_secs();
        let expires_at = now + session_ttl_secs.max(60);
        let tx = conn
            .transaction()
            .map_err(|e| format!("Error iniciando transacción de invitación: {}", e))?;

        let invite_row = tx
            .query_row(
                "SELECT id, room_id, max_uses, uses_count, expires_at, revoked_at
                 FROM room_invites
                 WHERE code_hash = ?1",
                params![code_hash],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                    ))
                },
            )
            .optional()
            .map_err(|_| "Invitación inválida.".to_string())?;

        let Some((invite_id, invite_room_id, max_uses, uses_count, invite_exp, revoked_at)) =
            invite_row
        else {
            return Err("Invitación inválida o expirada.".to_string());
        };

        if invite_room_id != room_id
            || revoked_at.is_some()
            || invite_exp <= now
            || uses_count >= max_uses
        {
            return Err("Invitación inválida o expirada.".to_string());
        }

        let updated = tx
            .execute(
                "UPDATE room_invites
                 SET uses_count = uses_count + 1
                 WHERE id = ?1 AND revoked_at IS NULL AND uses_count < max_uses",
                params![&invite_id],
            )
            .unwrap_or(0);
        if updated == 0 {
            return Err("Invitación inválida o expirada.".to_string());
        }

        let player_id = Uuid::new_v4().to_string();
        let session_id = Uuid::new_v4().to_string();
        let clean_name = sanitize_display_name(Some(display_name), "Aventurero");

        tx.execute(
            "INSERT INTO room_players (id, room_id, display_name, role, created_at, revoked_at)
             VALUES (?1, ?2, ?3, 'player', ?4, NULL)",
            params![&player_id, room_id, &clean_name, now],
        )
        .map_err(|e| format!("Error registrando jugador invitado: {}", e))?;

        tx.execute(
            "INSERT INTO auth_sessions (id, room_id, player_id, role, token_hash, created_at, expires_at, revoked_at, last_seen_at)
             VALUES (?1, ?2, ?3, 'player', ?4, ?5, ?6, NULL, ?5)",
            params![&session_id, room_id, &player_id, token_hash, now, expires_at],
        )
        .map_err(|e| format!("Error registrando sesión de jugador: {}", e))?;

        tx.commit()
            .map_err(|e| format!("Error confirmando invitación: {}", e))?;

        Ok(SessionIdentity {
            session_id,
            room_id: room_id.to_string(),
            player_id,
            player_name: clean_name,
            role: SessionRole::Player,
            authenticated: true,
            created_at: now,
            expires_at,
        })
    }

    pub fn list_room_invites(&self, room_id: &str) -> Vec<InviteSummary> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT id, room_id, created_by_player_id, max_uses, uses_count, expires_at, created_at, revoked_at
             FROM room_invites
             WHERE room_id = ?1
             ORDER BY created_at DESC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map(params![room_id], |r| {
            Ok(InviteSummary {
                id: r.get(0)?,
                room_id: r.get(1)?,
                created_by_player_id: r.get(2)?,
                max_uses: r.get::<_, i64>(3)?.max(1) as u32,
                uses_count: r.get::<_, i64>(4)?.max(0) as u32,
                expires_at: r.get(5)?,
                created_at: r.get(6)?,
                revoked_at: r.get(7)?,
            })
        });
        match rows {
            Ok(iter) => iter.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn revoke_invite(&self, room_id: &str, invite_id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        let now = now_unix_secs();
        conn.execute(
            "UPDATE room_invites SET revoked_at = ?1 WHERE id = ?2 AND room_id = ?3 AND revoked_at IS NULL",
            params![now, invite_id, room_id],
        )
        .map(|rows| rows > 0)
        .unwrap_or(false)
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

    pub fn upsert_handout(&self, room_id: &str, handout: &Handout) -> bool {
        let mut conn = self.conn.lock().unwrap();
        let Ok(tx) = conn.transaction() else {
            return false;
        };
        let existing_room: Option<String> = tx
            .query_row(
                "SELECT room_id FROM handouts WHERE id = ?1",
                params![&handout.id],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        if let Some(existing_room_id) = existing_room {
            if existing_room_id != room_id {
                return false;
            }
        }
        let ok = tx
            .execute(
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
            )
            .is_ok();
        if !ok {
            return false;
        }
        tx.commit().is_ok()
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

    pub fn toggle_manual(&self, id: &str, enabled: bool) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE manuals SET enabled = ?1 WHERE id = ?2",
            params![if enabled { 1 } else { 0 }, id],
        )
        .map(|n| n > 0)
        .unwrap_or(false)
    }

    pub fn delete_manual(&self, id: &str) -> Result<(), DbWriteError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(db_err)?;
        let is_builtin: Option<i32> = tx
            .query_row(
                "SELECT is_builtin FROM manuals WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        match is_builtin {
            None => return Err(DbWriteError::NotFound),
            Some(b) if b != 0 => return Err(DbWriteError::ProtectedBuiltin),
            Some(_) => {}
        }
        tx.execute(
            "DELETE FROM compendium_entries WHERE manual_id = ?1",
            params![id],
        )
        .map_err(db_err)?;
        let affected = tx
            .execute("DELETE FROM manuals WHERE id = ?1", params![id])
            .map_err(db_err)?;
        if affected == 0 {
            return Err(DbWriteError::NotFound);
        }
        tx.commit().map_err(db_err)?;
        Ok(())
    }

    pub fn import_manual(
        &self,
        manual: &ManualInfo,
        entries: &[CompendiumEntry],
        monsters: &[MonsterTemplate],
    ) -> Result<(), DbWriteError> {
        self.import_manual_with_hook(manual, entries, monsters, |_| Ok(()))
    }

    fn import_manual_with_hook<F>(
        &self,
        manual: &ManualInfo,
        entries: &[CompendiumEntry],
        monsters: &[MonsterTemplate],
        mut before_commit: F,
    ) -> Result<(), DbWriteError>
    where
        F: FnMut(&rusqlite::Transaction<'_>) -> Result<(), DbWriteError>,
    {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(db_err)?;
        let manual_is_builtin: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM manuals WHERE id = ?1 AND is_builtin != 0)",
                params![&manual.id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if manual_is_builtin {
            return Err(DbWriteError::ProtectedBuiltin);
        }
        for entry in entries {
            let trimmed_id = entry.id.trim();
            if !trimmed_id.is_empty() {
                let entry_is_builtin: bool = tx
                    .query_row(
                        "SELECT EXISTS(
                            SELECT 1 FROM compendium_entries e
                            INNER JOIN manuals m ON m.id = e.manual_id
                            WHERE e.id = ?1 AND m.is_builtin != 0
                        )",
                        params![trimmed_id],
                        |r| r.get(0),
                    )
                    .map_err(db_err)?;
                if entry_is_builtin {
                    return Err(DbWriteError::ProtectedBuiltin);
                }
            }
        }
        tx.execute(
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
        )
        .map_err(db_err)?;
        for entry in entries {
            let eid = if entry.id.trim().is_empty() {
                Uuid::new_v4().to_string()
            } else {
                entry.id.clone()
            };
            tx.execute(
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
            )
            .map_err(db_err)?;
        }
        for monster in monsters {
            let json = serde_json::to_string(monster).map_err(db_err)?;
            tx.execute(
                "INSERT OR REPLACE INTO bestiary (id, data_json) VALUES (?1, ?2)",
                params![&monster.id, json],
            )
            .map_err(db_err)?;
        }
        before_commit(&tx)?;
        tx.commit().map_err(db_err)?;
        Ok(())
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

    pub fn upsert_compendium_entry(&self, entry: &CompendiumEntry) -> Result<(), DbWriteError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(db_err)?;
        let target_manual_builtin: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM manuals WHERE id = ?1 AND is_builtin != 0)",
                params![&entry.manual_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if target_manual_builtin {
            return Err(DbWriteError::ProtectedBuiltin);
        }
        let existing_entry_builtin: bool = tx
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM compendium_entries e
                    INNER JOIN manuals m ON m.id = e.manual_id
                    WHERE e.id = ?1 AND m.is_builtin != 0
                )",
                params![&entry.id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if existing_entry_builtin {
            return Err(DbWriteError::ProtectedBuiltin);
        }
        // Asegurar que exista un manual destino si es custom
        let exists: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM manuals WHERE id = ?1",
                params![&entry.manual_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if exists == 0 {
            tx.execute(
                "INSERT INTO manuals (id, title, version, author, description, is_builtin, enabled)
                 VALUES (?1, 'Manual Personalizado', '1.0', 'Usuario', 'Entradas creadas desde el tablero', 0, 1)",
                params![&entry.manual_id],
            )
            .map_err(db_err)?;
        }
        tx.execute(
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
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
        Ok(())
    }

    pub fn delete_compendium_entry(&self, id: &str) -> Result<(), DbWriteError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(db_err)?;
        let info: Option<Option<i32>> = tx
            .query_row(
                "SELECT m.is_builtin FROM compendium_entries e
                 LEFT JOIN manuals m ON m.id = e.manual_id
                 WHERE e.id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        match info {
            None => return Err(DbWriteError::NotFound),
            Some(Some(b)) if b != 0 => return Err(DbWriteError::ProtectedBuiltin),
            Some(_) => {}
        }
        let affected = tx
            .execute("DELETE FROM compendium_entries WHERE id = ?1", params![id])
            .map_err(db_err)?;
        if affected == 0 {
            return Err(DbWriteError::NotFound);
        }
        tx.commit().map_err(db_err)?;
        Ok(())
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

    fn load_scene_inner_for_room(
        conn: &Connection,
        room_id: &str,
        scene_id: &str,
    ) -> Option<LoadedScene> {
        struct RawSceneRow {
            map_url: Option<String>,
            fog_int: i32,
            fog_exp_int: i32,
            fog_json: String,
            walls_json: String,
            templates_json: String,
            drawings_json: String,
            grid_json: String,
            weather: String,
            ambient_light: String,
            props_json: String,
            pins_json: String,
            layers_json: String,
            spawn_zone_json: Option<String>,
            ambience_json: String,
        }

        let row: RawSceneRow = conn
            .query_row(
                "SELECT map_url, fog_enabled, fog_explorer, fog_reveals_json, walls_json, templates_json, drawings_json, grid_json, weather, ambient_light, props_json, pins_json, layers_json, spawn_zone_json, ambience_json FROM scenes WHERE id = ?1 AND room_id = ?2",
                params![scene_id, room_id],
                |r| {
                    Ok(RawSceneRow {
                        map_url: r.get(0)?,
                        fog_int: r.get(1)?,
                        fog_exp_int: r.get(2)?,
                        fog_json: r.get(3)?,
                        walls_json: r.get(4)?,
                        templates_json: r.get(5)?,
                        drawings_json: r.get(6)?,
                        grid_json: r.get(7)?,
                        weather: r.get(8)?,
                        ambient_light: r.get(9)?,
                        props_json: r.get(10)?,
                        pins_json: r.get(11)?,
                        layers_json: r.get(12)?,
                        spawn_zone_json: r.get(13)?,
                        ambience_json: r.get(14)?,
                    })
                },
            )
            .optional()
            .unwrap_or(None)?;

        let fog_reveals: Vec<FogReveal> = serde_json::from_str(&row.fog_json).unwrap_or_default();
        let mut walls: Vec<Wall> = serde_json::from_str(&row.walls_json).unwrap_or_default();
        for w in &mut walls {
            crate::validation::normalize_wall_state(w);
        }
        let templates: Vec<PinnedTemplate> =
            serde_json::from_str(&row.templates_json).unwrap_or_default();
        let drawings: Vec<MapDrawing> = serde_json::from_str(&row.drawings_json).unwrap_or_default();
        let grid: GridConfig = serde_json::from_str(&row.grid_json).unwrap_or_default();
        let props: Vec<MapProp> = serde_json::from_str(&row.props_json).unwrap_or_default();
        let pins: Vec<MapPin> = serde_json::from_str(&row.pins_json).unwrap_or_default();
        let layers_state: HashMap<String, LayerConfig> =
            serde_json::from_str(&row.layers_json).unwrap_or_default();
        let spawn_zone: Option<SpawnZone> = row
            .spawn_zone_json
            .as_deref()
            .and_then(|j| serde_json::from_str(j).ok());
        let ambience: AmbientSettings = serde_json::from_str(&row.ambience_json).unwrap_or_default();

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
            map_url: row.map_url,
            grid,
            fog_enabled: row.fog_int != 0,
            fog_explorer: row.fog_exp_int != 0,
            fog_reveals,
            walls,
            templates,
            drawings,
            weather: row.weather,
            ambient_light: row.ambient_light,
            props,
            pins,
            layers_state,
            spawn_zone,
            ambience,
            tokens,
        })
    }
}

/// Migra de forma atómica e idempotente secretos DM heredados (`campaigns.gm_secret`) a `room_host_credentials`.
pub fn migrate_legacy_host_credentials(conn: &mut Connection) -> Result<usize, String> {
    migrate_legacy_host_credentials_with(conn, hash_host_credential_for_migration)
}

/// Implementación inyectable para migrar secretos heredados garantizando que nunca se borre `gm_secret`
/// si no existe un hash Argon2id válido persistido para esa campaña.
pub fn migrate_legacy_host_credentials_with<F>(
    conn: &mut Connection,
    mut hash_fn: F,
) -> Result<usize, String>
where
    F: FnMut(&str) -> Result<String, String>,
{
    let legacy_rows: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare("SELECT id, gm_secret FROM campaigns WHERE TRIM(gm_secret) != ''")
            .map_err(|e| format!("Error preparando consulta de secretos heredados: {}", e))?;
        let iter = stmt
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| format!("Error leyendo secretos heredados: {}", e))?;
        let mut rows = Vec::new();
        for item in iter {
            rows.push(item.map_err(|e| format!("Error decodificando fila heredada: {}", e))?);
        }
        rows
    };

    let mut migrated_count = 0usize;
    let now = now_unix_secs();

    for (cid, raw_secret) in legacy_rows {
        let tx = conn
            .transaction()
            .map_err(|e| format!("Error iniciando transacción para {}: {}", cid, e))?;

        let existing_hash: Option<String> = tx
            .query_row(
                "SELECT credential_hash FROM room_host_credentials WHERE room_id = ?1",
                params![&cid],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| {
                format!(
                    "Error verificando credencial existente para {}: {}",
                    cid, e
                )
            })?;

        match existing_hash {
            Some(ref stored) => {
                if !is_valid_host_credential_hash(stored) {
                    return Err(format!(
                        "Credencial existente inválida para {}; se conserva gm_secret sin borrar.",
                        cid
                    ));
                }
            }
            None => {
                let cred_hash = hash_fn(&raw_secret).map_err(|e| {
                    format!(
                        "Error generando hash Argon2id para {}; se conserva gm_secret: {}",
                        cid, e
                    )
                })?;
                if !is_valid_host_credential_hash(&cred_hash) {
                    return Err(format!(
                        "Hash Argon2id inválido para {}; se conserva gm_secret.",
                        cid
                    ));
                }
                tx.execute(
                    "INSERT INTO room_host_credentials (room_id, credential_hash, created_at, rotated_at)
                     VALUES (?1, ?2, ?3, ?3)",
                    params![&cid, cred_hash, now],
                )
                .map_err(|e| {
                    format!(
                        "Error insertando credencial migrada para {}; se conserva gm_secret: {}",
                        cid, e
                    )
                })?;
            }
        }

        tx.execute(
            "UPDATE campaigns SET gm_secret = '' WHERE id = ?1",
            params![&cid],
        )
        .map_err(|e| format!("Error limpiando gm_secret para {}: {}", cid, e))?;

        tx.commit()
            .map_err(|e| format!("Error confirmando transacción de migración para {}: {}", cid, e))?;
        migrated_count += 1;
    }

    Ok(migrated_count)
}

/// Migra de forma segura e idempotente `token.owner` heredado (nombre visible) al `player_id` estable
/// cuando existe exactamente un jugador inequívoco en la sala. Si es ambiguo o no existe, se conserva sin asignar.
pub fn migrate_legacy_token_owners(conn: &mut Connection) -> Result<usize, String> {
    let rows: Vec<(String, String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT t.id, s.room_id, t.data_json
                 FROM tokens t
                 INNER JOIN scenes s ON s.id = t.scene_id",
            )
            .map_err(|e| format!("Error consultando tokens para migración de propietarios: {}", e))?;
        let iter = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| format!("Error leyendo tokens para migración de propietarios: {}", e))?;
        let mut out = Vec::new();
        for item in iter {
            out.push(item.map_err(|e| format!("Error decodificando token heredado: {}", e))?);
        }
        out
    };

    let tx = conn
        .transaction()
        .map_err(|e| format!("Error iniciando transacción de propietarios de tokens: {}", e))?;
    let mut updated_count = 0usize;

    for (token_id, room_id, data_json) in rows {
        let Ok(mut tok) = serde_json::from_str::<Token>(&data_json) else {
            continue;
        };
        let Some(raw_owner) = tok
            .owner
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "__GM__")
        else {
            continue;
        };

        // Si ya es un player_id válido en esta sala, no modificar.
        let already_player_id: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM room_players WHERE id = ?1 AND room_id = ?2)",
                params![raw_owner, &room_id],
                |r| r.get(0),
            )
            .map_err(|e| format!("Error verificando player_id de token {}: {}", token_id, e))?;
        if already_player_id {
            continue;
        }

        // Buscar coincidencias por nombre visible dentro de la misma sala.
        let matched_ids: Vec<String> = {
            let mut stmt = tx
                .prepare(
                    "SELECT id FROM room_players
                     WHERE room_id = ?1 AND LOWER(TRIM(display_name)) = LOWER(TRIM(?2))",
                )
                .map_err(|e| {
                    format!(
                        "Error consultando jugadores por nombre para token {}: {}",
                        token_id, e
                    )
                })?;
            let iter = stmt
                .query_map(params![&room_id, raw_owner], |r| r.get::<_, String>(0))
                .map_err(|e| format!("Error leyendo coincidencias de propietario: {}", e))?;
            let mut ids = Vec::new();
            for item in iter {
                ids.push(item.map_err(|e| format!("Error leyendo id de jugador: {}", e))?);
            }
            ids
        };

        // Solo migrar cuando la resolución es 100% inequívoca (exactamente 1 jugador en la sala).
        if matched_ids.len() == 1 {
            tok.owner = Some(matched_ids[0].clone());
            let new_json = serde_json::to_string(&tok)
                .map_err(|e| format!("Error serializando token migrado {}: {}", token_id, e))?;
            tx.execute(
                "UPDATE tokens SET data_json = ?1 WHERE id = ?2",
                params![new_json, &token_id],
            )
            .map_err(|e| format!("Error actualizando propietario migrado {}: {}", token_id, e))?;
            updated_count += 1;
        }
    }

    tx.commit()
        .map_err(|e| format!("Error confirmando migración de propietarios de tokens: {}", e))?;
    Ok(updated_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_manual_rolls_back_when_commit_or_hook_fails() {
        let mut p = std::env::temp_dir();
        p.push(format!("s1b_db_commit_fail_{}.db", Uuid::new_v4()));
        let path_str = p.to_str().unwrap();
        let db = Db::open(path_str).unwrap();

        let manual = ManualInfo {
            id: "manual-commit-fail".to_string(),
            title: "Manual Fallido".to_string(),
            version: "1.0".to_string(),
            author: "Test".to_string(),
            description: "No debe persistir".to_string(),
            is_builtin: false,
            enabled: true,
            entry_count: 1,
        };
        let entry = CompendiumEntry {
            id: "entry-commit-fail".to_string(),
            manual_id: "manual-commit-fail".to_string(),
            category: "feat".to_string(),
            name: "Dote Efímera".to_string(),
            data_json: "{}".to_string(),
            mechanics_json: "{}".to_string(),
        };

        let err = db
            .import_manual_with_hook(&manual, &[entry], &[], |_| {
                Err(DbWriteError::DbError("fallo simulado antes de commit".to_string()))
            })
            .unwrap_err();
        assert!(matches!(err, DbWriteError::DbError(_)));
        assert!(!db.list_manuals().iter().any(|m| m.id == "manual-commit-fail"));
        assert!(!db
            .list_compendium(false)
            .iter()
            .any(|e| e.id == "entry-commit-fail"));

        drop(db);
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("db-shm"));
        let _ = std::fs::remove_file(p.with_extension("db-wal"));
    }
}
