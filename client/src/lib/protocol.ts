export type TokenLayer =
  | 'floor'
  | 'furniture'
  | 'rivals'
  | 'tokens'
  | 'environment'
  | 'roofs'
  | 'gm';

export interface LayerConfig {
  hidden: boolean;
  locked: boolean;
}

export interface SpawnZone {
  x: number;
  y: number;
}

export interface AmbientSettings {
  light_preset:
    | 'neutral'
    | 'dawn'
    | 'morning'
    | 'noon'
    | 'afternoon'
    | 'dusk'
    | 'night'
    | 'full_moon'
    | 'overcast';
  sun_angle: number;
  light_intensity: number;
  light_color: string;
  weather_preset:
    | 'none'
    | 'drizzle'
    | 'rain'
    | 'storm'
    | 'snow'
    | 'blizzard'
    | 'mist'
    | 'dense_fog'
    | 'autumn_wind'
    | 'dust';
  rain_pct: number;
  snow_pct: number;
  wind_speed: number;
  fog_density: number;
  auto_lightning: boolean;
  sky_preset: 'default' | 'twilight' | 'starry' | 'crimson' | 'cavern';
}

export const DEFAULT_AMBIENCE: AmbientSettings = {
  light_preset: 'neutral',
  sun_angle: 135,
  light_intensity: 1,
  light_color: '#ffffff',
  weather_preset: 'none',
  rain_pct: 0,
  snow_pct: 0,
  wind_speed: 0,
  fog_density: 0,
  auto_lightning: false,
  sky_preset: 'default',
};

export const LAYER_MENU_ORDER: { id: TokenLayer; label: string; icon: string }[] = [
  { id: 'roofs', label: 'Tejados', icon: '🏠' },
  { id: 'environment', label: 'Entorno', icon: '🌲' },
  { id: 'tokens', label: 'Personajes', icon: '👥' },
  { id: 'rivals', label: 'Rivales', icon: '🛡️' },
  { id: 'furniture', label: 'Mobiliario', icon: '🪑' },
  { id: 'floor', label: 'Suelo', icon: '⬜' },
  { id: 'gm', label: 'Oculta', icon: '🥷' },
];

export const LAYER_RENDER_ORDER: TokenLayer[] = [
  'floor',
  'furniture',
  'rivals',
  'tokens',
  'environment',
  'roofs',
  'gm',
];
export type WeatherType = 'none' | 'rain' | 'embers' | 'snow' | 'storm' | 'wind';
export type AmbientLight = 'day' | 'dusk' | 'night' | 'pitch_black';

export interface TimedEffect {
  id: string;
  name: string;
  rounds_left: number;
}

export interface TokenMove {
  id: string;
  x: number;
  y: number;
}

export interface MapProp {
  id: string;
  label: string;
  icon: string;
  image_url: string | null;
  x: number;
  y: number;
  width: number;
  height: number;
  rotation: number;
  layer: TokenLayer;
  locked: boolean;
  light_radius: number;
  light_color?: string;
  model_id?: string | null;
}

export interface MapPin {
  id: string;
  x: number;
  y: number;
  title: string;
  color: string;
  handout_id: string | null;
  notes: string;
  visible_to_players: boolean;
}

export interface AssetItem {
  id: string;
  name: string;
  category: string;
  url: string;
  folder?: string;
  visibility?: 'private' | 'public';
  tags?: string[];
  created_at: number;
}

export interface AssetFolder {
  id: string;
  name: string;
  category: string;
  visibility: 'private' | 'public';
}

export interface LootItemInput {
  name: string;
  quantity: number;
  weight: number;
}

export type DiagonalRule = 'free' | 'dnd5e' | 'euclidean' | 'manhattan';
export type SnapMode = 'center' | 'corners' | 'free';

export interface GridConfig {
  size: number;
  offset_x: number;
  offset_y: number;
  alpha: number;
  map_cols?: number;
  map_rows?: number;
  diagonal_rule?: DiagonalRule;
  snap_mode?: SnapMode;
}

export interface FogReveal {
  x: number;
  y: number;
  r: number;
}

export type FogMemoryShape =
  | { kind: 'polygon'; points: DrawPoint[] }
  | { kind: 'circle'; x: number; y: number; r: number };

export interface FogMemorySnapshot {
  scene_id: string;
  revision: number;
  shapes: FogMemoryShape[];
}

export type WallKind = 'wall' | 'door' | 'window';
export type TemplateKind = 'circle' | 'cone' | 'cube' | 'line_aoe';

export interface Wall {
  id: string;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  kind?: WallKind;
  open?: boolean;
  locked?: boolean;
  secret?: boolean;
  revealed?: boolean;
}

export interface PinnedTemplate {
  id: string;
  kind: TemplateKind;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  color: string;
  label: string;
}

export interface DrawPoint {
  x: number;
  y: number;
}

export interface MapDrawing {
  id: string;
  kind: 'freehand' | 'text';
  points: DrawPoint[];
  x: number;
  y: number;
  text: string;
  color: string;
  layer: TokenLayer;
}

export interface SceneInfo {
  id: string;
  name: string;
}

export interface SheetAction {
  id: string;
  name: string;
  attack_bonus: number;
  damage_formula: string;
  multiattack_reps?: number;
  recharge?: string | null;
  recharged?: boolean;
  folder?: string;
}

export interface CompanionEntry {
  id: string;
  name: string;
  creature_type?: string;
  hp: number;
  max_hp: number;
  ac: number;
  size: number;
  color: string;
  avatar?: string | null;
  notes?: string;
}

export interface MonsterTemplate {
  id: string;
  name: string;
  creature_type: string;
  cr: string;
  xp: number;
  size: number;
  color: string;
  avatar: string | null;
  ac: number;
  hp_avg: number;
  hp_formula: string;
  speed: number;
  darkvision_ft: number;
  str: number;
  dex: number;
  con: number;
  int: number;
  wis: number;
  cha: number;
  traits: string;
  actions: SheetAction[];
  is_builtin: boolean;
}

export interface SpawnEntry {
  monster_id: string;
  count: number;
}

export interface ClassResource {
  id: string;
  name: string;
  current: number;
  max: number;
  reset_on: string;
}

export interface SpellSlotLevel {
  level: number;
  total: number;
  used: number;
}

export interface SpellEntry {
  id: string;
  name: string;
  level: number;
  school: string;
  concentration: boolean;
  damage_formula: string;
  save_ability: string;
  description: string;
}

export interface InventoryItem {
  id: string;
  name: string;
  quantity: number;
  weight: number;
  equipped: boolean;
  attuned: boolean;
}

export interface Currency {
  cp: number;
  sp: number;
  ep: number;
  gp: number;
  pp: number;
}

export interface CharacterSheet {
  race_class: string;
  level?: number;
  race?: string;
  class_name?: string;
  subclass?: string;
  background?: string;
  hit_die?: number;
  hit_dice_used?: number;
  str: number;
  dex: number;
  con: number;
  int: number;
  wis: number;
  cha: number;
  proficiency: number;
  speed: number;
  save_proficiencies?: string[];
  skill_proficiencies?: Record<string, number>;
  spellcasting_ability?: string;
  pact_magic?: boolean;
  spell_slots?: SpellSlotLevel[];
  spells?: SpellEntry[];
  resources?: ClassResource[];
  inventory?: InventoryItem[];
  currency?: Currency;
  armor_type?: string;
  armor_base_ac?: number;
  shield_equipped?: boolean;
  death_saves_success?: number;
  death_saves_fail?: number;
  feats?: string[];
  use_spell_points?: boolean;
  spell_points_current?: number;
  spell_points_max?: number;
  xp?: number;
  notes: string;
  actions: SheetAction[];
  companions?: CompanionEntry[];
}

export interface ManualInfo {
  id: string;
  title: string;
  version: string;
  author: string;
  description: string;
  is_builtin: boolean;
  enabled: boolean;
  entry_count: number;
}

export interface CompendiumEntry {
  id: string;
  manual_id: string;
  category: string;
  name: string;
  data_json: string;
  mechanics_json: string;
}

export interface Token {
  id: string;
  label: string;
  x: number;
  y: number;
  color: string;
  size: number;
  layer: TokenLayer;
  hp: number;
  max_hp: number;
  ac: number;
  initiative: number | null;
  avatar: string | null;
  aura_radius: number;
  aura_color: string;
  vision_range: number;
  conditions: string[];
  patrol_id?: string | null;
  owner?: string | null;
  temp_hp?: number;
  rotation?: number;
  vision_angle?: number;
  timed_effects?: TimedEffect[];
  team?: string;
  hide_name?: boolean;
  light_radius?: number;
  light_color?: string;
  display_2d?: 'circle' | 'image';
  display_3d?: 'standee' | 'flat' | 'model3d';
  model_id?: string | null;
  last_trail?: DrawPoint[];
  sheet: CharacterSheet;
}

export interface CampaignInfo {
  id: string;
  name: string;
  description: string;
  has_gm_pin: boolean;
  scene_count: number;
  private_notes?: string;
  allow_guest?: boolean;
  disabled_manuals?: string[];
}

export interface RoomUser {
  user_id: string;
  user_name: string;
  is_gm: boolean;
}

export interface Handout {
  id: string;
  folder: string;
  title: string;
  content: string;
  image_url: string | null;
  visible_to_players: boolean;
  updated_at: number;
}

export interface DieValue {
  value: number;
  kept: boolean;
  sides: number;
  is_fate: boolean;
}

export interface DiceGroupResult {
  notation: string;
  sign: number;
  rolls: DieValue[];
}

export interface DiceRollResult {
  formula: string;
  groups: DiceGroupResult[];
  modifier: number;
  total: number;
  secret: boolean;
}

export interface MapPing {
  id: number;
  sender: string;
  x: number;
  y: number;
  color: string;
}

export interface CreateCampaignResponse extends CampaignInfo {
  host_credential?: string;
  session_token: string;
  session_id: string;
  player_id: string;
  role: string;
  expires_at: number;
}

export interface AuthSessionResponse {
  session_id: string;
  room_id: string;
  player_id: string;
  user_name: string;
  role: string;
  is_gm: boolean;
  created_at: number;
  expires_at: number;
  session_token?: string;
}

export interface InviteSummary {
  id: string;
  room_id: string;
  created_by_player_id: string;
  max_uses: number;
  uses_count: number;
  expires_at: number;
  created_at: number;
  revoked_at: number | null;
}

export interface CreateInviteResponse {
  invite: InviteSummary;
  invite_code: string;
}

export type ClientMessage =
  | { type: 'ping'; timestamp: number }
  | {
      type: 'join';
      user_name: string;
      is_gm?: boolean;
      gm_secret?: string;
      session_token?: string;
      invite_code?: string;
    }
  | {
      type: 'authenticate';
      session_token?: string;
      host_credential?: string;
      invite_code?: string;
      user_name?: string;
    }
  | { type: 'logout' }
  | { type: 'chat'; sender: string; text: string }
  | { type: 'roll_dice'; sender: string; formula: string; secret?: boolean }
  | { type: 'roll_initiative'; token_id: string }
  | { type: 'roll_recharge'; token_id: string; action_id: string }
  | { type: 'move_token'; id: string; x: number; y: number }
  | { type: 'move_tokens'; moves: TokenMove[] }
  | { type: 'duplicate_token'; id: string }
  | { type: 'focus_camera'; x: number; y: number; zoom?: number }
  | { type: 'set_ambient_light'; ambient: AmbientLight }
  | { type: 'import_uvtt'; map_url: string; grid: GridConfig; walls: Wall[] }
  | { type: 'award_xp'; token_ids: string[]; xp_each: number; reason?: string }
  | {
      type: 'add_token';
      label: string;
      color: string;
      size: number;
      layer: TokenLayer;
      x: number;
      y: number;
      hp?: number;
      max_hp?: number;
      ac?: number;
      vision_range?: number;
      avatar?: string | null;
      owner?: string | null;
      team?: string;
      hide_name?: boolean;
      light_radius?: number;
      light_color?: string;
      display_2d?: 'circle' | 'image';
      display_3d?: 'standee' | 'flat' | 'model3d';
      model_id?: string | null;
      sheet?: CharacterSheet;
    }
  | {
      type: 'update_token';
      id: string;
      label?: string;
      color?: string;
      size?: number;
      layer?: TokenLayer;
      hp?: number;
      max_hp?: number;
      ac?: number;
      initiative?: number | null;
      avatar?: string | null;
      aura_radius?: number;
      aura_color?: string;
      vision_range?: number;
      conditions?: string[];
      owner?: string | null;
      team?: string;
      hide_name?: boolean;
      light_radius?: number;
      light_color?: string;
      display_2d?: 'circle' | 'image';
      display_3d?: 'standee' | 'flat' | 'model3d';
      model_id?: string | null;
      temp_hp?: number;
      rotation?: number;
      vision_angle?: number;
      timed_effects?: TimedEffect[];
      sheet?: CharacterSheet;
    }
  | { type: 'set_layer_state'; layer: TokenLayer; hidden: boolean; locked: boolean }
  | { type: 'set_camera_lock'; locked: boolean }
  | { type: 'set_spawn_zone'; spawn_zone: SpawnZone | null }
  | { type: 'clone_scene'; name: string }
  | { type: 'group_hp_adjust'; token_ids: string[]; delta: number }
  | { type: 'group_rest'; kind: 'short' | 'long'; token_ids: string[] }
  | { type: 'remove_token'; id: string }
  | { type: 'next_turn' }
  | { type: 'reset_combat' }
  | { type: 'set_map'; url: string | null }
  | { type: 'set_grid'; grid: GridConfig }
  | { type: 'set_fog'; enabled: boolean; explorer_mode: boolean }
  | { type: 'reveal_fog'; x: number; y: number; r: number }
  | { type: 'reset_fog' }
  | { type: 'reset_fog_memory'; player_id?: string | null; scene_id?: string | null }
  | { type: 'request_fog_memory'; scene_id?: string | null; player_id?: string | null }
  | {
      type: 'add_wall';
      x1: number;
      y1: number;
      x2: number;
      y2: number;
      kind: WallKind;
      locked?: boolean;
      secret?: boolean;
    }
  | {
      type: 'update_wall';
      id: string;
      x1?: number;
      y1?: number;
      x2?: number;
      y2?: number;
      kind?: WallKind;
      open?: boolean;
      locked?: boolean;
      secret?: boolean;
      revealed?: boolean;
    }
  | { type: 'toggle_door'; id: string }
  | { type: 'remove_wall'; id: string }
  | { type: 'clear_walls' }
  | {
      type: 'add_template';
      kind: TemplateKind;
      x1: number;
      y1: number;
      x2: number;
      y2: number;
      color: string;
      label: string;
    }
  | { type: 'remove_template'; id: string }
  | { type: 'clear_templates' }
  | {
      type: 'add_drawing';
      kind: 'freehand' | 'text';
      points: DrawPoint[];
      x: number;
      y: number;
      text: string;
      color: string;
      layer: TokenLayer;
    }
  | { type: 'remove_drawing'; id: string }
  | { type: 'clear_drawings' }
  | { type: 'set_weather'; weather: WeatherType }
  | { type: 'set_ambience'; ambience: AmbientSettings }
  | { type: 'trigger_lightning' }
  | { type: 'create_scene'; name: string }
  | { type: 'switch_scene'; scene_id: string }
  | { type: 'delete_scene'; scene_id: string }
  | { type: 'save_monster'; monster: MonsterTemplate }
  | { type: 'delete_monster'; id: string }
  | {
      type: 'spawn_encounter';
      entries: SpawnEntry[];
      roll_hp: boolean;
      patrol_initiative: boolean;
      layer: TokenLayer;
      origin_x: number;
      origin_y: number;
    }
  | { type: 'ping_map'; sender: string; x: number; y: number; color: string }
  | {
      type: 'update_campaign';
      name: string;
      description: string;
      gm_secret?: string;
      private_notes?: string;
      allow_guest?: boolean;
      disabled_manuals?: string[];
    }
  | { type: 'upsert_handout'; handout: Handout }
  | { type: 'delete_handout'; id: string }
  | { type: 'show_handout_to_players'; id: string }
  | { type: 'add_prop'; prop: MapProp }
  | { type: 'update_prop'; prop: MapProp }
  | { type: 'remove_prop'; id: string }
  | { type: 'clear_props' }
  | { type: 'add_pin'; pin: MapPin }
  | { type: 'remove_pin'; id: string }
  | {
      type: 'grant_loot';
      token_ids: string[];
      gp: number;
      sp: number;
      cp: number;
      split_coins: boolean;
      items: LootItemInput[];
      source_name: string;
    }
  | { type: 'buy_shop_item'; token_id: string; name: string; price_gp: number; weight: number }
  | { type: 'set_audio'; track: string; custom_url?: string | null; playing: boolean }
  | { type: 'play_sfx'; sfx: string };

export interface AudioState {
  track: string;
  custom_url?: string | null;
  playing: boolean;
}

export type ServerMessage =
  | { type: 'pong'; timestamp: number }
  | {
      type: 'welcome';
      user_id: string;
      room_id: string;
      tokens: Token[];
      map_url: string | null;
      grid: GridConfig;
      round: number;
      active_turn_id: string | null;
      fog_enabled: boolean;
      fog_explorer: boolean;
      fog_reveals: FogReveal[];
      fog_memory?: FogMemorySnapshot;
      walls: Wall[];
      templates: PinnedTemplate[];
      drawings: MapDrawing[];
      weather: WeatherType;
      ambient_light?: AmbientLight;
      props?: MapProp[];
      pins?: MapPin[];
      layers_state?: Record<string, LayerConfig>;
      camera_locked?: boolean;
      spawn_zone?: SpawnZone | null;
      ambience?: AmbientSettings;
      audio?: AudioState;
      scenes: SceneInfo[];
      active_scene_id: string;
      bestiary: MonsterTemplate[];
      campaign: CampaignInfo;
      users: RoomUser[];
      handouts: Handout[];
    }
  | { type: 'join_result'; is_gm: boolean; reason: string | null }
  | {
      type: 'auth_result';
      session_id: string;
      room_id: string;
      player_id: string;
      user_name: string;
      role: string;
      is_gm: boolean;
      expires_at: number;
      session_token?: string;
    }
  | { type: 'auth_error'; code: string; message: string }
  | { type: 'campaign_updated'; campaign: CampaignInfo }
  | { type: 'users_updated'; users: RoomUser[] }
  | { type: 'handouts_updated'; handouts: Handout[] }
  | { type: 'handout_presented'; handout: Handout }
  | { type: 'user_joined'; user_id: string; user_name: string }
  | { type: 'user_left'; user_id: string }
  | { type: 'chat'; sender: string; text: string }
  | { type: 'dice_rolled'; sender: string; result: DiceRollResult }
  | { type: 'dice_error'; message: string }
  | { type: 'token_moved'; id: string; x: number; y: number; last_trail?: DrawPoint[] }
  | { type: 'tokens_moved'; moves: TokenMove[] }
  | { type: 'camera_focused'; x: number; y: number; zoom?: number }
  | { type: 'ambient_light_updated'; ambient: AmbientLight }
  | { type: 'token_added'; token: Token }
  | { type: 'tokens_added'; tokens: Token[] }
  | { type: 'bestiary_updated'; bestiary: MonsterTemplate[] }
  | { type: 'token_updated'; token: Token }
  | { type: 'token_removed'; id: string }
  | { type: 'turn_updated'; round: number; active_turn_id: string | null }
  | { type: 'map_updated'; url: string | null }
  | { type: 'grid_updated'; grid: GridConfig }
  | {
      type: 'fog_updated';
      enabled: boolean;
      explorer_mode: boolean;
      reveals: FogReveal[];
      reset_memory?: boolean;
    }
  | {
      type: 'fog_memory_updated';
      scene_id: string;
      revision: number;
      reset?: boolean;
      added_shapes?: FogMemoryShape[];
    }
  | { type: 'walls_updated'; walls: Wall[] }
  | { type: 'wall_removed'; id: string }
  | { type: 'templates_updated'; templates: PinnedTemplate[] }
  | { type: 'drawings_updated'; drawings: MapDrawing[] }
  | { type: 'weather_updated'; weather: WeatherType }
  | { type: 'scenes_updated'; scenes: SceneInfo[]; active_scene_id: string }
  | {
      type: 'scene_switched';
      active_scene_id: string;
      tokens: Token[];
      map_url: string | null;
      grid: GridConfig;
      fog_enabled: boolean;
      fog_explorer: boolean;
      fog_reveals: FogReveal[];
      fog_memory?: FogMemorySnapshot;
      walls: Wall[];
      templates: PinnedTemplate[];
      drawings: MapDrawing[];
      weather: WeatherType;
      ambient_light?: AmbientLight;
      props?: MapProp[];
      pins?: MapPin[];
      layers_state?: Record<string, LayerConfig>;
      spawn_zone?: SpawnZone | null;
      ambience?: AmbientSettings;
    }
  | { type: 'ambience_updated'; ambience: AmbientSettings }
  | { type: 'lightning_triggered' }
  | { type: 'layer_state_updated'; layers_state: Record<string, LayerConfig> }
  | { type: 'camera_lock_updated'; locked: boolean }
  | { type: 'spawn_zone_updated'; spawn_zone: SpawnZone | null }
  | { type: 'tokens_updated'; tokens: Token[] }
  | { type: 'props_updated'; props: MapProp[] }
  | { type: 'pins_updated'; pins: MapPin[] }
  | { type: 'audio_updated'; audio: AudioState }
  | { type: 'sfx_played'; sfx: string }
  | { type: 'map_pinged'; sender: string; x: number; y: number; color: string };
