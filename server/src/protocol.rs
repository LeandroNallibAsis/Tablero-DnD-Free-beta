use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::dice::DiceRollResult;

fn default_size() -> u32 {
    1
}

fn default_layer() -> String {
    "tokens".to_string()
}

fn default_team() -> String {
    "players".to_string()
}

fn default_light_color() -> String {
    "#f59e0b".to_string()
}

fn default_display_2d() -> String {
    "circle".to_string()
}

fn default_display_3d() -> String {
    "standee".to_string()
}

fn default_asset_folder() -> String {
    "General".to_string()
}

fn default_asset_visibility() -> String {
    "private".to_string()
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LayerConfig {
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpawnZone {
    pub x: f64,
    pub y: f64,
}

fn default_light_preset() -> String {
    "neutral".to_string()
}
fn default_sun_angle() -> f64 {
    135.0
}
fn default_light_intensity() -> f64 {
    1.0
}
fn default_white() -> String {
    "#ffffff".to_string()
}
fn default_weather_preset() -> String {
    "none".to_string()
}
fn default_sky_preset() -> String {
    "default".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmbientSettings {
    #[serde(default = "default_light_preset")]
    pub light_preset: String,
    #[serde(default = "default_sun_angle")]
    pub sun_angle: f64,
    #[serde(default = "default_light_intensity")]
    pub light_intensity: f64,
    #[serde(default = "default_white")]
    pub light_color: String,
    #[serde(default = "default_weather_preset")]
    pub weather_preset: String,
    #[serde(default)]
    pub rain_pct: f64,
    #[serde(default)]
    pub snow_pct: f64,
    #[serde(default)]
    pub wind_speed: f64,
    #[serde(default)]
    pub fog_density: f64,
    #[serde(default)]
    pub auto_lightning: bool,
    #[serde(default = "default_sky_preset")]
    pub sky_preset: String,
}

impl Default for AmbientSettings {
    fn default() -> Self {
        Self {
            light_preset: default_light_preset(),
            sun_angle: default_sun_angle(),
            light_intensity: default_light_intensity(),
            light_color: default_white(),
            weather_preset: default_weather_preset(),
            rain_pct: 0.0,
            snow_pct: 0.0,
            wind_speed: 0.0,
            fog_density: 0.0,
            auto_lightning: false,
            sky_preset: default_sky_preset(),
        }
    }
}

fn default_hp() -> i32 {
    10
}

fn default_aura_color() -> String {
    "#38bdf8".to_string()
}

fn default_weather() -> String {
    "none".to_string()
}

fn default_stat() -> i32 {
    10
}

fn default_prof() -> i32 {
    2
}

fn default_speed() -> i32 {
    30
}

fn default_vision() -> f64 {
    250.0
}

fn default_true() -> bool {
    true
}

fn default_level() -> u32 {
    1
}

fn default_hit_die() -> u32 {
    8
}

fn default_armor_type() -> String {
    "custom".to_string()
}

fn default_wall_kind() -> String {
    "wall".to_string()
}

fn default_vision_angle() -> f64 {
    360.0
}

fn default_ambient() -> String {
    "day".to_string()
}

fn default_prop_size() -> f64 {
    50.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapProp {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub image_url: Option<String>,
    pub x: f64,
    pub y: f64,
    #[serde(default = "default_prop_size")]
    pub width: f64,
    #[serde(default = "default_prop_size")]
    pub height: f64,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default = "default_layer")]
    pub layer: String,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub light_radius: f64,
    #[serde(default = "default_light_color")]
    pub light_color: String,
    #[serde(default)]
    pub model_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapPin {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub title: String,
    pub color: String,
    #[serde(default)]
    pub handout_id: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub visible_to_players: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub url: String,
    #[serde(default = "default_asset_folder")]
    pub folder: String,
    #[serde(default = "default_asset_visibility")]
    pub visibility: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetFolder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default = "default_asset_visibility")]
    pub visibility: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LootItemInput {
    pub name: String,
    #[serde(default = "default_level")]
    pub quantity: u32,
    #[serde(default)]
    pub weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimedEffect {
    pub id: String,
    pub name: String,
    pub rounds_left: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenMove {
    pub id: String,
    pub x: f64,
    pub y: f64,
}

fn default_diagonal_rule() -> String {
    "free".to_string()
}

fn default_snap_mode() -> String {
    "center".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridConfig {
    pub size: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub alpha: f64,
    #[serde(default)]
    pub map_cols: f64,
    #[serde(default)]
    pub map_rows: f64,
    #[serde(default = "default_diagonal_rule")]
    pub diagonal_rule: String,
    #[serde(default = "default_snap_mode")]
    pub snap_mode: String,
}

impl Default for GridConfig {
    fn default() -> Self {
        Self {
            size: 50.0,
            offset_x: 0.0,
            offset_y: 0.0,
            alpha: 0.45,
            map_cols: 0.0,
            map_rows: 0.0,
            diagonal_rule: default_diagonal_rule(),
            snap_mode: default_snap_mode(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FogReveal {
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FogMemoryShape {
    Polygon { points: Vec<DrawPoint> },
    Circle { x: f64, y: f64, r: f64 },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct FogMemorySnapshot {
    #[serde(default)]
    pub scene_id: String,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub shapes: Vec<FogMemoryShape>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Wall {
    pub id: String,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    #[serde(default = "default_wall_kind")]
    pub kind: String,
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub revealed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedTemplate {
    pub id: String,
    pub kind: String,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub color: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DrawPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapDrawing {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub points: Vec<DrawPoint>,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub text: String,
    pub color: String,
    #[serde(default = "default_layer")]
    pub layer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CampaignInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub has_gm_pin: bool,
    #[serde(default)]
    pub scene_count: usize,
    #[serde(default)]
    pub private_notes: String,
    #[serde(default)]
    pub allow_guest: bool,
    #[serde(default)]
    pub disabled_manuals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomUser {
    pub user_id: String,
    pub user_name: String,
    pub is_gm: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Handout {
    pub id: String,
    #[serde(default)]
    pub folder: String,
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub visible_to_players: bool,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualInfo {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_builtin: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub entry_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompendiumEntry {
    pub id: String,
    pub manual_id: String,
    pub category: String,
    pub name: String,
    #[serde(default)]
    pub data_json: String,
    #[serde(default)]
    pub mechanics_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetAction {
    pub id: String,
    pub name: String,
    pub attack_bonus: i32,
    pub damage_formula: String,
    #[serde(default)]
    pub multiattack_reps: u32,
    #[serde(default)]
    pub recharge: Option<String>,
    #[serde(default = "default_true")]
    pub recharged: bool,
    #[serde(default)]
    pub folder: String,
}

fn default_companion_ac() -> i32 {
    12
}

fn default_companion_color() -> String {
    "#22c55e".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanionEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub creature_type: String,
    #[serde(default = "default_hp")]
    pub hp: i32,
    #[serde(default = "default_hp")]
    pub max_hp: i32,
    #[serde(default = "default_companion_ac")]
    pub ac: i32,
    #[serde(default = "default_size")]
    pub size: u32,
    #[serde(default = "default_companion_color")]
    pub color: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonsterTemplate {
    pub id: String,
    pub name: String,
    pub creature_type: String,
    pub cr: String,
    pub xp: u32,
    #[serde(default = "default_size")]
    pub size: u32,
    pub color: String,
    #[serde(default)]
    pub avatar: Option<String>,
    pub ac: i32,
    pub hp_avg: i32,
    pub hp_formula: String,
    #[serde(default = "default_speed")]
    pub speed: i32,
    #[serde(default)]
    pub darkvision_ft: i32,
    #[serde(default = "default_stat")]
    pub str: i32,
    #[serde(default = "default_stat")]
    pub dex: i32,
    #[serde(default = "default_stat")]
    pub con: i32,
    #[serde(default = "default_stat")]
    pub int: i32,
    #[serde(default = "default_stat")]
    pub wis: i32,
    #[serde(default = "default_stat")]
    pub cha: i32,
    #[serde(default)]
    pub traits: String,
    #[serde(default)]
    pub actions: Vec<SheetAction>,
    #[serde(default)]
    pub is_builtin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpawnEntry {
    pub monster_id: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassResource {
    pub id: String,
    pub name: String,
    pub current: i32,
    pub max: i32,
    #[serde(default)]
    pub reset_on: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpellSlotLevel {
    pub level: u32,
    pub total: u32,
    pub used: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpellEntry {
    pub id: String,
    pub name: String,
    pub level: u32,
    #[serde(default)]
    pub school: String,
    #[serde(default)]
    pub concentration: bool,
    #[serde(default)]
    pub damage_formula: String,
    #[serde(default)]
    pub save_ability: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryItem {
    pub id: String,
    pub name: String,
    #[serde(default = "default_level")]
    pub quantity: u32,
    #[serde(default)]
    pub weight: f64,
    #[serde(default)]
    pub equipped: bool,
    #[serde(default)]
    pub attuned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Currency {
    #[serde(default)]
    pub cp: i32,
    #[serde(default)]
    pub sp: i32,
    #[serde(default)]
    pub ep: i32,
    #[serde(default)]
    pub gp: i32,
    #[serde(default)]
    pub pp: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterSheet {
    #[serde(default)]
    pub race_class: String,
    #[serde(default = "default_level")]
    pub level: u32,
    #[serde(default)]
    pub race: String,
    #[serde(default)]
    pub class_name: String,
    #[serde(default)]
    pub subclass: String,
    #[serde(default)]
    pub background: String,
    #[serde(default = "default_hit_die")]
    pub hit_die: u32,
    #[serde(default)]
    pub hit_dice_used: u32,
    #[serde(default = "default_stat")]
    pub str: i32,
    #[serde(default = "default_stat")]
    pub dex: i32,
    #[serde(default = "default_stat")]
    pub con: i32,
    #[serde(default = "default_stat")]
    pub int: i32,
    #[serde(default = "default_stat")]
    pub wis: i32,
    #[serde(default = "default_stat")]
    pub cha: i32,
    #[serde(default = "default_prof")]
    pub proficiency: i32,
    #[serde(default = "default_speed")]
    pub speed: i32,
    #[serde(default)]
    pub save_proficiencies: Vec<String>,
    #[serde(default)]
    pub skill_proficiencies: HashMap<String, u32>,
    #[serde(default)]
    pub spellcasting_ability: String,
    #[serde(default)]
    pub pact_magic: bool,
    #[serde(default)]
    pub spell_slots: Vec<SpellSlotLevel>,
    #[serde(default)]
    pub spells: Vec<SpellEntry>,
    #[serde(default)]
    pub resources: Vec<ClassResource>,
    #[serde(default)]
    pub inventory: Vec<InventoryItem>,
    #[serde(default)]
    pub currency: Currency,
    #[serde(default = "default_armor_type")]
    pub armor_type: String,
    #[serde(default = "default_hp")]
    pub armor_base_ac: i32,
    #[serde(default)]
    pub shield_equipped: bool,
    #[serde(default)]
    pub death_saves_success: u32,
    #[serde(default)]
    pub death_saves_fail: u32,
    #[serde(default)]
    pub feats: Vec<String>,
    #[serde(default)]
    pub use_spell_points: bool,
    #[serde(default)]
    pub spell_points_current: i32,
    #[serde(default)]
    pub spell_points_max: i32,
    #[serde(default)]
    pub xp: u32,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub actions: Vec<SheetAction>,
    #[serde(default)]
    pub companions: Vec<CompanionEntry>,
}

impl Default for CharacterSheet {
    fn default() -> Self {
        Self {
            race_class: String::new(),
            level: 1,
            race: String::new(),
            class_name: String::new(),
            subclass: String::new(),
            background: String::new(),
            hit_die: 8,
            hit_dice_used: 0,
            str: 10,
            dex: 10,
            con: 10,
            int: 10,
            wis: 10,
            cha: 10,
            proficiency: 2,
            speed: 30,
            save_proficiencies: Vec::new(),
            skill_proficiencies: HashMap::new(),
            spellcasting_ability: String::new(),
            pact_magic: false,
            spell_slots: Vec::new(),
            spells: Vec::new(),
            resources: Vec::new(),
            inventory: Vec::new(),
            currency: Currency::default(),
            armor_type: "custom".to_string(),
            armor_base_ac: 10,
            shield_equipped: false,
            death_saves_success: 0,
            death_saves_fail: 0,
            feats: Vec::new(),
            use_spell_points: false,
            spell_points_current: 0,
            spell_points_max: 0,
            xp: 0,
            notes: String::new(),
            actions: Vec::new(),
            companions: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    pub id: String,
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub color: String,
    #[serde(default = "default_size")]
    pub size: u32,
    #[serde(default = "default_layer")]
    pub layer: String,
    #[serde(default = "default_hp")]
    pub hp: i32,
    #[serde(default = "default_hp")]
    pub max_hp: i32,
    #[serde(default = "default_hp")]
    pub ac: i32,
    #[serde(default)]
    pub initiative: Option<i32>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub aura_radius: u32,
    #[serde(default = "default_aura_color")]
    pub aura_color: String,
    #[serde(default = "default_vision")]
    pub vision_range: f64,
    #[serde(default)]
    pub conditions: Vec<String>,
    #[serde(default)]
    pub patrol_id: Option<String>,
    #[serde(default)]
    pub owner: Option<String>,
    #[serde(default)]
    pub temp_hp: i32,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default = "default_vision_angle")]
    pub vision_angle: f64,
    #[serde(default)]
    pub timed_effects: Vec<TimedEffect>,
    #[serde(default = "default_team")]
    pub team: String,
    #[serde(default)]
    pub hide_name: bool,
    #[serde(default)]
    pub light_radius: f64,
    #[serde(default = "default_light_color")]
    pub light_color: String,
    #[serde(default = "default_display_2d")]
    pub display_2d: String,
    #[serde(default = "default_display_3d")]
    pub display_3d: String,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub last_trail: Vec<DrawPoint>,
    #[serde(default)]
    pub sheet: CharacterSheet,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Ping { timestamp: u64 },
    Join {
        user_name: String,
        #[serde(default)]
        is_gm: bool,
        #[serde(default)]
        gm_secret: Option<String>,
        #[serde(default)]
        session_token: Option<String>,
        #[serde(default)]
        invite_code: Option<String>,
    },
    Authenticate {
        #[serde(default)]
        session_token: Option<String>,
        #[serde(default)]
        host_credential: Option<String>,
        #[serde(default)]
        invite_code: Option<String>,
        #[serde(default)]
        user_name: Option<String>,
    },
    Logout,
    Chat { sender: String, text: String },
    RollDice {
        sender: String,
        formula: String,
        #[serde(default)]
        secret: bool,
    },
    RollInitiative {
        token_id: String,
    },
    RollRecharge {
        token_id: String,
        action_id: String,
    },
    MoveToken { id: String, x: f64, y: f64 },
    MoveTokens { moves: Vec<TokenMove> },
    DuplicateToken { id: String },
    FocusCamera {
        x: f64,
        y: f64,
        #[serde(default)]
        zoom: Option<f64>,
    },
    SetAmbientLight { ambient: String },
    ImportUvtt {
        map_url: String,
        grid: GridConfig,
        walls: Vec<Wall>,
    },
    AwardXp {
        token_ids: Vec<String>,
        xp_each: u32,
        #[serde(default)]
        reason: String,
    },
    AddToken {
        label: String,
        color: String,
        size: u32,
        #[serde(default = "default_layer")]
        layer: String,
        x: f64,
        y: f64,
        #[serde(default = "default_hp")]
        hp: i32,
        #[serde(default = "default_hp")]
        max_hp: i32,
        #[serde(default = "default_hp")]
        ac: i32,
        #[serde(default)]
        avatar: Option<String>,
        #[serde(default)]
        vision_range: Option<f64>,
        #[serde(default)]
        owner: Option<String>,
        #[serde(default)]
        team: Option<String>,
        #[serde(default)]
        hide_name: Option<bool>,
        #[serde(default)]
        light_radius: Option<f64>,
        #[serde(default)]
        light_color: Option<String>,
        #[serde(default)]
        display_2d: Option<String>,
        #[serde(default)]
        display_3d: Option<String>,
        #[serde(default)]
        model_id: Option<String>,
        #[serde(default)]
        sheet: Option<CharacterSheet>,
    },
    UpdateToken {
        id: String,
        label: Option<String>,
        color: Option<String>,
        size: Option<u32>,
        layer: Option<String>,
        hp: Option<i32>,
        max_hp: Option<i32>,
        ac: Option<i32>,
        #[serde(default, deserialize_with = "deserialize_double_option")]
        initiative: Option<Option<i32>>,
        #[serde(default, deserialize_with = "deserialize_double_option")]
        avatar: Option<Option<String>>,
        aura_radius: Option<u32>,
        aura_color: Option<String>,
        vision_range: Option<f64>,
        conditions: Option<Vec<String>>,
        #[serde(default, deserialize_with = "deserialize_double_option")]
        owner: Option<Option<String>>,
        team: Option<String>,
        hide_name: Option<bool>,
        light_radius: Option<f64>,
        light_color: Option<String>,
        display_2d: Option<String>,
        display_3d: Option<String>,
        #[serde(default, deserialize_with = "deserialize_double_option")]
        model_id: Option<Option<String>>,
        temp_hp: Option<i32>,
        rotation: Option<f64>,
        vision_angle: Option<f64>,
        timed_effects: Option<Vec<TimedEffect>>,
        sheet: Option<CharacterSheet>,
    },
    SetLayerState {
        layer: String,
        hidden: bool,
        locked: bool,
    },
    SetCameraLock {
        locked: bool,
    },
    SetSpawnZone {
        spawn_zone: Option<SpawnZone>,
    },
    CloneScene {
        name: String,
    },
    GroupHpAdjust {
        token_ids: Vec<String>,
        delta: i32,
    },
    GroupRest {
        kind: String,
        #[serde(default)]
        token_ids: Vec<String>,
    },
    RemoveToken { id: String },
    NextTurn,
    ResetCombat,
    SetMap { url: Option<String> },
    SetGrid { grid: GridConfig },
    SetFog {
        enabled: bool,
        #[serde(default = "default_true")]
        explorer_mode: bool,
    },
    RevealFog { x: f64, y: f64, r: f64 },
    ResetFog,
    ResetFogMemory {
        #[serde(default)]
        player_id: Option<String>,
        #[serde(default)]
        scene_id: Option<String>,
    },
    RequestFogMemory {
        #[serde(default)]
        scene_id: Option<String>,
        #[serde(default)]
        player_id: Option<String>,
    },
    AddWall {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        #[serde(default = "default_wall_kind")]
        kind: String,
        #[serde(default)]
        locked: bool,
        #[serde(default)]
        secret: bool,
    },
    UpdateWall {
        id: String,
        #[serde(default)]
        x1: Option<f64>,
        #[serde(default)]
        y1: Option<f64>,
        #[serde(default)]
        x2: Option<f64>,
        #[serde(default)]
        y2: Option<f64>,
        #[serde(default)]
        kind: Option<String>,
        #[serde(default)]
        open: Option<bool>,
        #[serde(default)]
        locked: Option<bool>,
        #[serde(default)]
        secret: Option<bool>,
        #[serde(default)]
        revealed: Option<bool>,
    },
    ToggleDoor { id: String },
    RemoveWall { id: String },
    ClearWalls,
    AddTemplate {
        kind: String,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        color: String,
        #[serde(default)]
        label: String,
    },
    RemoveTemplate { id: String },
    ClearTemplates,
    AddDrawing {
        kind: String,
        #[serde(default)]
        points: Vec<DrawPoint>,
        #[serde(default)]
        x: f64,
        #[serde(default)]
        y: f64,
        #[serde(default)]
        text: String,
        color: String,
        #[serde(default = "default_layer")]
        layer: String,
    },
    RemoveDrawing { id: String },
    ClearDrawings,
    SetWeather { weather: String },
    SetAmbience { ambience: AmbientSettings },
    TriggerLightning,
    CreateScene { name: String },
    SwitchScene { scene_id: String },
    DeleteScene { scene_id: String },
    SaveMonster { monster: MonsterTemplate },
    DeleteMonster { id: String },
    SpawnEncounter {
        entries: Vec<SpawnEntry>,
        #[serde(default)]
        roll_hp: bool,
        #[serde(default)]
        patrol_initiative: bool,
        #[serde(default = "default_layer")]
        layer: String,
        origin_x: f64,
        origin_y: f64,
    },
    PingMap {
        sender: String,
        x: f64,
        y: f64,
        color: String,
    },
    UpdateCampaign {
        name: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        gm_secret: Option<String>,
        #[serde(default)]
        private_notes: Option<String>,
        #[serde(default)]
        allow_guest: Option<bool>,
        #[serde(default)]
        disabled_manuals: Option<Vec<String>>,
    },
    UpsertHandout {
        handout: Handout,
    },
    DeleteHandout {
        id: String,
    },
    ShowHandoutToPlayers {
        id: String,
    },
    AddProp {
        prop: MapProp,
    },
    UpdateProp {
        prop: MapProp,
    },
    RemoveProp {
        id: String,
    },
    ClearProps,
    AddPin {
        pin: MapPin,
    },
    RemovePin {
        id: String,
    },
    GrantLoot {
        token_ids: Vec<String>,
        #[serde(default)]
        gp: i32,
        #[serde(default)]
        sp: i32,
        #[serde(default)]
        cp: i32,
        #[serde(default)]
        split_coins: bool,
        #[serde(default)]
        items: Vec<LootItemInput>,
        #[serde(default)]
        source_name: String,
    },
    BuyShopItem {
        token_id: String,
        name: String,
        price_gp: i32,
        #[serde(default)]
        weight: f64,
    },
    SetAudio {
        track: String,
        #[serde(default)]
        custom_url: Option<String>,
        playing: bool,
    },
    PlaySfx {
        sfx: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioState {
    pub track: String,
    #[serde(default)]
    pub custom_url: Option<String>,
    #[serde(default)]
    pub playing: bool,
}

impl Default for AudioState {
    fn default() -> Self {
        Self {
            track: "none".to_string(),
            custom_url: None,
            playing: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Pong { timestamp: u64 },
    Welcome {
        user_id: String,
        room_id: String,
        tokens: Vec<Token>,
        map_url: Option<String>,
        #[serde(default)]
        grid: GridConfig,
        round: u32,
        active_turn_id: Option<String>,
        fog_enabled: bool,
        #[serde(default = "default_true")]
        fog_explorer: bool,
        fog_reveals: Vec<FogReveal>,
        #[serde(default)]
        fog_memory: FogMemorySnapshot,
        walls: Vec<Wall>,
        #[serde(default)]
        templates: Vec<PinnedTemplate>,
        #[serde(default)]
        drawings: Vec<MapDrawing>,
        #[serde(default = "default_weather")]
        weather: String,
        #[serde(default = "default_ambient")]
        ambient_light: String,
        #[serde(default)]
        props: Vec<MapProp>,
        #[serde(default)]
        pins: Vec<MapPin>,
        #[serde(default)]
        layers_state: HashMap<String, LayerConfig>,
        #[serde(default)]
        camera_locked: bool,
        #[serde(default)]
        spawn_zone: Option<SpawnZone>,
        #[serde(default)]
        ambience: AmbientSettings,
        #[serde(default)]
        audio: AudioState,
        scenes: Vec<SceneInfo>,
        active_scene_id: String,
        #[serde(default)]
        bestiary: Vec<MonsterTemplate>,
        campaign: CampaignInfo,
        #[serde(default)]
        users: Vec<RoomUser>,
        #[serde(default)]
        handouts: Vec<Handout>,
    },
    JoinResult {
        is_gm: bool,
        reason: Option<String>,
    },
    AuthResult {
        session_id: String,
        room_id: String,
        player_id: String,
        user_name: String,
        role: String,
        is_gm: bool,
        expires_at: i64,
        #[serde(skip_serializing_if = "Option::is_none")]
        session_token: Option<String>,
    },
    AuthError {
        code: String,
        message: String,
    },
    CampaignUpdated {
        campaign: CampaignInfo,
    },
    UsersUpdated {
        users: Vec<RoomUser>,
    },
    HandoutsUpdated {
        handouts: Vec<Handout>,
    },
    HandoutPresented {
        handout: Handout,
    },
    UserJoined {
        user_id: String,
        user_name: String,
    },
    UserLeft {
        user_id: String,
    },
    Chat {
        sender: String,
        text: String,
    },
    DiceRolled {
        sender: String,
        result: DiceRollResult,
    },
    DiceError {
        message: String,
    },
    TokenMoved {
        id: String,
        x: f64,
        y: f64,
        #[serde(default)]
        last_trail: Vec<DrawPoint>,
    },
    TokensMoved {
        moves: Vec<TokenMove>,
    },
    CameraFocused {
        x: f64,
        y: f64,
        zoom: Option<f64>,
    },
    AmbientLightUpdated {
        ambient: String,
    },
    TokenAdded {
        token: Token,
    },
    TokensAdded {
        tokens: Vec<Token>,
    },
    BestiaryUpdated {
        bestiary: Vec<MonsterTemplate>,
    },
    TokenUpdated {
        token: Token,
    },
    TokenRemoved {
        id: String,
    },
    TurnUpdated {
        round: u32,
        active_turn_id: Option<String>,
    },
    MapUpdated {
        url: Option<String>,
    },
    GridUpdated {
        grid: GridConfig,
    },
    FogUpdated {
        enabled: bool,
        #[serde(default = "default_true")]
        explorer_mode: bool,
        reveals: Vec<FogReveal>,
        #[serde(default)]
        reset_memory: bool,
    },
    FogMemoryUpdated {
        scene_id: String,
        revision: u64,
        #[serde(default)]
        reset: bool,
        #[serde(default)]
        added_shapes: Vec<FogMemoryShape>,
    },
    WallsUpdated {
        walls: Vec<Wall>,
    },
    WallRemoved {
        id: String,
    },
    TemplatesUpdated {
        templates: Vec<PinnedTemplate>,
    },
    DrawingsUpdated {
        drawings: Vec<MapDrawing>,
    },
    WeatherUpdated {
        weather: String,
    },
    ScenesUpdated {
        scenes: Vec<SceneInfo>,
        active_scene_id: String,
    },
    SceneSwitched {
        active_scene_id: String,
        tokens: Vec<Token>,
        map_url: Option<String>,
        #[serde(default)]
        grid: GridConfig,
        fog_enabled: bool,
        #[serde(default = "default_true")]
        fog_explorer: bool,
        fog_reveals: Vec<FogReveal>,
        #[serde(default)]
        fog_memory: FogMemorySnapshot,
        walls: Vec<Wall>,
        #[serde(default)]
        templates: Vec<PinnedTemplate>,
        #[serde(default)]
        drawings: Vec<MapDrawing>,
        weather: String,
        #[serde(default = "default_ambient")]
        ambient_light: String,
        #[serde(default)]
        props: Vec<MapProp>,
        #[serde(default)]
        pins: Vec<MapPin>,
        #[serde(default)]
        layers_state: HashMap<String, LayerConfig>,
        #[serde(default)]
        spawn_zone: Option<SpawnZone>,
        #[serde(default)]
        ambience: AmbientSettings,
    },
    AmbienceUpdated {
        ambience: AmbientSettings,
    },
    LightningTriggered,
    LayerStateUpdated {
        layers_state: HashMap<String, LayerConfig>,
    },
    CameraLockUpdated {
        locked: bool,
    },
    SpawnZoneUpdated {
        spawn_zone: Option<SpawnZone>,
    },
    TokensUpdated {
        tokens: Vec<Token>,
    },
    PropsUpdated {
        props: Vec<MapProp>,
    },
    PinsUpdated {
        pins: Vec<MapPin>,
    },
    AudioUpdated {
        audio: AudioState,
    },
    SfxPlayed {
        sfx: String,
    },
    MapPinged {
        sender: String,
        x: f64,
        y: f64,
        color: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCampaignResponse {
    #[serde(flatten)]
    pub campaign: CampaignInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_credential: Option<String>,
    pub session_token: String,
    pub session_id: String,
    pub player_id: String,
    pub role: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthSessionResponse {
    pub session_id: String,
    pub room_id: String,
    pub player_id: String,
    pub user_name: String,
    pub role: String,
    pub is_gm: bool,
    pub created_at: i64,
    pub expires_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InviteSummary {
    pub id: String,
    pub room_id: String,
    pub created_by_player_id: String,
    pub max_uses: u32,
    pub uses_count: u32,
    pub expires_at: i64,
    pub created_at: i64,
    pub revoked_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateInviteResponse {
    pub invite: InviteSummary,
    pub invite_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub id: String,
    pub room_id: String,
    pub player_id: String,
    pub player_name: String,
    pub role: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub last_seen_at: i64,
    pub revoked_at: Option<i64>,
}
