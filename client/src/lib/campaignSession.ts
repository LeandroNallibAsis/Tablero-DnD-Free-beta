import type {
  AmbientLight,
  AmbientSettings,
  AudioState,
  CampaignInfo,
  DiceRollResult,
  FogReveal,
  GridConfig,
  Handout,
  LayerConfig,
  MapDrawing,
  MapPin,
  MapPing,
  MapProp,
  MonsterTemplate,
  PinnedTemplate,
  RoomUser,
  SceneInfo,
  SpawnZone,
  Token,
  TokenLayer,
  Wall,
  WeatherType,
} from './protocol';
import type { ConnectionStatus } from './ws';
import type { ClientFogMemoryState } from './fogMemory';

export interface SessionChatEntry {
  sender: string;
  text?: string;
  roll?: DiceRollResult;
  system?: boolean;
}

export const DEFAULT_CLEAN_AMBIENCE: AmbientSettings = {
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

export const DEFAULT_GRID_CONFIG: GridConfig = {
  size: 50,
  offset_x: 0,
  offset_y: 0,
  alpha: 0.45,
  map_cols: 0,
  map_rows: 0,
  diagonal_rule: 'free',
  snap_mode: 'center',
};

export const DEFAULT_AUDIO_STATE: AudioState = {
  track: 'none',
  custom_url: null,
  playing: false,
};

export function createDefaultCampaignInfo(roomId: string): CampaignInfo {
  const safeId = roomId.trim() || 'mesa-1';
  return {
    id: safeId,
    name: safeId,
    description: '',
    has_gm_pin: false,
    scene_count: 1,
  };
}

export function createInitialSystemMessages(): SessionChatEntry[] {
  return [
    {
      sender: 'Sistema',
      text: 'Conéctate a una sala. Usa /r 1d20+5 o /gmroll 1d20 para tirar dados.',
      system: true,
    },
  ];
}

/**
 * Returns true while a connection is connecting or open and has not yet
 * processed the initial `welcome` snapshot for the active campaign.
 * Returns false on `disconnected` (close/error/reject) or once `campaignReady` is true.
 */
export function isCampaignLoading(status: ConnectionStatus, campaignReady: boolean): boolean {
  return !campaignReady && (status === 'connecting' || status === 'connected');
}

/**
 * State reset when leaving or switching a campaign:
 * - Group A (Campaign / Room state): tokens, map, grid, scenes, handouts, pins, walls, fog,
 *   combat, chat, audioState, roomUsers, privileges (`isGm`, `gmSecret`, `viewAsPlayer`, `campaignReady`).
 * - Group C (Ephemeral UI state): active tool, selections, drafts/forms (`newToken*`, `newMacro*`,
 *   `awardXp*`, `pin*`), open drawers/menus and dialogs (`showHelp`, `showBestiary`, etc.).
 * - Group B (Global user preferences — preserved outside this object): `userName`, `lightTheme`,
 *   `graphicsQuality`, `audioVolume`, `audioMuted`, `macros`, `sidebarCollapsed`, `compendium`,
 *   `view3D`, `tiltDeg`, `yawDeg`, `standees3D`.
 */
export interface CleanCampaignSessionState {
  // Group A: Privileges, connection & campaign/room data
  isGm: boolean;
  gmSecret: string;
  sessionToken: string | null;
  sessionId: string | null;
  playerId: string | null;
  inviteCode: string;
  authError: string | null;
  viewAsPlayer: boolean;
  secretRoll: boolean;
  campaignReady: boolean;
  latencyMs: number | null;
  tokens: Token[];
  mapUrl: string | null;
  mapInput: string;
  grid: GridConfig;
  scenes: SceneInfo[];
  activeSceneId: string;
  newSceneName: string;
  cloneSceneName: string;
  bestiary: MonsterTemplate[];
  campaign: CampaignInfo;
  roomUsers: RoomUser[];
  handouts: Handout[];
  presentedHandout: Handout | null;
  props: MapProp[];
  pins: MapPin[];
  drawings: MapDrawing[];
  walls: Wall[];
  templates: PinnedTemplate[];
  fogEnabled: boolean;
  fogExplorer: boolean;
  fogReveals: FogReveal[];
  fogMemory: ClientFogMemoryState;
  layersState: Record<string, LayerConfig>;
  activeLayer: TokenLayer;
  cameraLocked: boolean;
  spawnZone: SpawnZone | null;
  cameraFocus: { id: number; x: number; y: number; zoom?: number } | null;
  latestPing: MapPing | null;
  weather: WeatherType;
  ambientLight: AmbientLight;
  ambience: AmbientSettings;
  showMovementTrail: boolean;
  round: number;
  activeTurnId: string | null;
  turnTimerLimit: number;
  turnTimerLeft: number;
  turnTimerPaused: boolean;
  lastTimerTurnKey: string;
  chatInput: string;
  messages: SessionChatEntry[];
  audioState: AudioState;
  // Group C: Ephemeral UI tools, selections, forms & modals
  tool: 'select';
  pinTemplates: boolean;
  drawLayer: TokenLayer;
  selectedTokenId: string | null;
  selectedTokenIds: string[];
  openSheetTokenId: string | null;
  editingTokenId: string | null;
  miniatureTargetTokenId: string | null;
  pendingTextPos: { x: number; y: number } | null;
  pendingTextInput: string;
  pendingPinPos: { x: number; y: number } | null;
  pinTitleInput: string;
  pinNotesInput: string;
  pinHandoutId: string;
  pinVisiblePlayers: boolean;
  activePinPopup: MapPin | null;
  mapSizeDialog: { url: string; w: number; h: number; isNew: boolean } | null;
  awardXpAmount: number;
  awardXpReason: string;
  newMacroName: string;
  newMacroCmd: string;
  newTokenLabel: string;
  newTokenColor: string;
  newTokenSize: number;
  newTokenLayer: TokenLayer;
  newTokenHp: number;
  newTokenAc: number;
  newTokenAvatar: string | null;
  openMenu: null;
  showHelp: boolean;
  showBestiary: boolean;
  showCharCreator: boolean;
  showJournal: boolean;
  showCampaigns: boolean;
  showCompendium: boolean;
  showMiniaturesGallery: boolean;
  showSceneryGallery: boolean;
  showAmbiencePanel: boolean;
  showAssetsProps: boolean;
  showLoot: boolean;
  showJukebox: boolean;
  sessionModalMode: null;
  showMacroForm: boolean;
}

export function createCleanCampaignSessionState(roomId: string): CleanCampaignSessionState {
  return {
    isGm: false,
    gmSecret: '',
    sessionToken: null,
    sessionId: null,
    playerId: null,
    inviteCode: '',
    authError: null,
    viewAsPlayer: false,
    secretRoll: false,
    campaignReady: false,
    latencyMs: null,
    tokens: [],
    mapUrl: null,
    mapInput: '',
    grid: { ...DEFAULT_GRID_CONFIG },
    scenes: [],
    activeSceneId: '',
    newSceneName: '',
    cloneSceneName: '',
    bestiary: [],
    campaign: createDefaultCampaignInfo(roomId),
    roomUsers: [],
    handouts: [],
    presentedHandout: null,
    props: [],
    pins: [],
    drawings: [],
    walls: [],
    templates: [],
    fogEnabled: false,
    fogExplorer: true,
    fogReveals: [],
    fogMemory: { sceneId: '', revision: 0, shapes: [] },
    layersState: {},
    activeLayer: 'tokens',
    cameraLocked: false,
    spawnZone: null,
    cameraFocus: null,
    latestPing: null,
    weather: 'none',
    ambientLight: 'day',
    ambience: { ...DEFAULT_CLEAN_AMBIENCE },
    showMovementTrail: false,
    round: 1,
    activeTurnId: null,
    turnTimerLimit: 0,
    turnTimerLeft: 0,
    turnTimerPaused: false,
    lastTimerTurnKey: '',
    chatInput: '',
    messages: createInitialSystemMessages(),
    audioState: { ...DEFAULT_AUDIO_STATE },
    tool: 'select',
    pinTemplates: false,
    drawLayer: 'tokens',
    selectedTokenId: null,
    selectedTokenIds: [],
    openSheetTokenId: null,
    editingTokenId: null,
    miniatureTargetTokenId: null,
    pendingTextPos: null,
    pendingTextInput: '',
    pendingPinPos: null,
    pinTitleInput: '',
    pinNotesInput: '',
    pinHandoutId: '',
    pinVisiblePlayers: true,
    activePinPopup: null,
    mapSizeDialog: null,
    awardXpAmount: 100,
    awardXpReason: '',
    newMacroName: '',
    newMacroCmd: '',
    newTokenLabel: 'Orco',
    newTokenColor: '#22c55e',
    newTokenSize: 1,
    newTokenLayer: 'tokens',
    newTokenHp: 15,
    newTokenAc: 13,
    newTokenAvatar: null,
    openMenu: null,
    showHelp: false,
    showBestiary: false,
    showCharCreator: false,
    showJournal: false,
    showCampaigns: false,
    showCompendium: false,
    showMiniaturesGallery: false,
    showSceneryGallery: false,
    showAmbiencePanel: false,
    showAssetsProps: false,
    showLoot: false,
    showJukebox: false,
    sessionModalMode: null,
    showMacroForm: false,
  };
}

const SESSION_STORAGE_PREFIX = 'vtt_session_token_v1:';

export function saveRoomSessionToken(roomId: string, token: string): void {
  const cleanRoom = roomId.trim();
  const cleanTok = token.trim();
  if (!cleanRoom || !cleanTok || typeof sessionStorage === 'undefined') return;
  try {
    sessionStorage.setItem(`${SESSION_STORAGE_PREFIX}${cleanRoom}`, cleanTok);
  } catch {
    // ignore storage errors
  }
}

export function loadRoomSessionToken(roomId: string): string | null {
  const cleanRoom = roomId.trim();
  if (!cleanRoom || typeof sessionStorage === 'undefined') return null;
  try {
    return sessionStorage.getItem(`${SESSION_STORAGE_PREFIX}${cleanRoom}`) || null;
  } catch {
    return null;
  }
}

export function clearRoomSessionToken(roomId: string): void {
  const cleanRoom = roomId.trim();
  if (!cleanRoom || typeof sessionStorage === 'undefined') return;
  try {
    sessionStorage.removeItem(`${SESSION_STORAGE_PREFIX}${cleanRoom}`);
  } catch {
    // ignore storage errors
  }
}

export function buildAuthHeaders(
  token: string | null | undefined,
  extra: Record<string, string> = {}
): Record<string, string> {
  const clean = token?.trim();
  if (!clean) {
    return { ...extra };
  }
  return {
    ...extra,
    Authorization: `Bearer ${clean}`,
  };
}

export async function readApiErrorMessage(res: Response, fallback: string): Promise<string> {
  try {
    const body = (await res.json()) as { message?: string };
    if (body?.message && body.message.trim()) {
      return body.message.trim();
    }
  } catch {
    // ignore non-JSON bodies
  }
  return fallback;
}
