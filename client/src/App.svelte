<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import VttBoard, { type BoardTool } from './board/VttBoard.svelte';
  import VttBoard3D from './board/VttBoard3D.svelte';
  import AmbiencePanel from './components/AmbiencePanel.svelte';
  import AssetsPropsModal from './components/AssetsPropsModal.svelte';
  import BestiaryModal from './components/BestiaryModal.svelte';
  import CampaignHub from './components/CampaignHub.svelte';
  import CampaignsModal from './components/CampaignsModal.svelte';
  import CharacterCreatorModal from './components/CharacterCreatorModal.svelte';
  import CharacterSheetModal from './components/CharacterSheetModal.svelte';
  import CharactersSidebarPanel from './components/CharactersSidebarPanel.svelte';
  import CompendiumModal from './components/CompendiumModal.svelte';
  import HelpModal from './components/HelpModal.svelte';
  import JournalModal from './components/JournalModal.svelte';
  import JukeboxModal from './components/JukeboxModal.svelte';
  import LootModal from './components/LootModal.svelte';
  import MapSizeModal from './components/MapSizeModal.svelte';
  import MiniaturesGalleryModal from './components/MiniaturesGalleryModal.svelte';
  import SceneryGalleryModal from './components/SceneryGalleryModal.svelte';
  import SessionActionModal from './components/SessionActionModal.svelte';
  import TokenActionBar from './components/TokenActionBar.svelte';
  import TokenEditorModal from './components/TokenEditorModal.svelte';
  import { VttAudioEngine } from './lib/audio';
  import {
    getDeletableTokenIds,
    isEditableElement,
    shouldHandleDeleteShortcut,
  } from './lib/board2d';
  import {
    DEFAULT_AUDIO_STATE,
    DEFAULT_GRID_CONFIG,
    clearRoomSessionToken,
    createCleanCampaignSessionState,
    createDefaultCampaignInfo,
    createInitialSystemMessages,
    isCampaignLoading,
    loadRoomSessionToken,
    saveRoomSessionToken,
  } from './lib/campaignSession';
  import {
    applyFogMemoryDelta,
    applyFogMemorySnapshot,
    createEmptyFogMemoryState,
    type ClientFogMemoryState,
  } from './lib/fogMemory';
  import type { MiniatureSpec } from './lib/models3d/miniaturesCatalog';
  import { sanitizeMediaUrl } from './lib/security';
  import { VttSocket, getApiBase, type ConnectionStatus } from './lib/ws';
  import {
    DEFAULT_AMBIENCE,
    LAYER_MENU_ORDER,
    type AmbientLight,
    type AmbientSettings,
    type AudioState,
    type CampaignInfo,
    type CharacterSheet,
    type CompendiumEntry,
    type CreateCampaignResponse,
    type CreateInviteResponse,
    type DiagonalRule,
    type DiceRollResult,
    type DrawPoint,
    type FogReveal,
    type GridConfig,
    type Handout,
    type LayerConfig,
    type LootItemInput,
    type MapDrawing,
    type MapPin,
    type MapPing,
    type MapProp,
    type MonsterTemplate,
    type PinnedTemplate,
    type RoomUser,
    type SceneInfo,
    type ServerMessage,
    type SheetAction,
    type SnapMode,
    type SpawnEntry,
    type SpawnZone,
    type SpellEntry,
    type TemplateKind,
    type TimedEffect,
    type Token,
    type TokenLayer,
    type TokenMove,
    type Wall,
    type WallKind,
    type WeatherType,
  } from './lib/protocol';

  interface ChatEntry {
    sender: string;
    text?: string;
    roll?: DiceRollResult;
    system?: boolean;
  }

  type MenuId =
    | 'tools'
    | 'layers'
    | 'map'
    | 'vision'
    | 'scenes'
    | 'tokens'
    | 'session'
    | 'dice'
    | 'campaign'
    | 'settings'
    | null;
  type SidebarTab = 'chat' | 'combat' | 'characters';

  let activeView = $state<'hub' | 'board'>('hub');
  let activeLayer = $state<TokenLayer>('tokens');
  let layersState = $state<Record<string, LayerConfig>>({});
  let showMovementTrail = $state(false);
  let cameraLocked = $state(false);
  let spawnZone = $state<SpawnZone | null>(null);
  let cloneSceneName = $state('');
  let sessionModalMode = $state<'hp' | 'rest' | 'xp' | null>(null);

  interface QuickMacro {
    id: string;
    name: string;
    command: string;
  }

  const DEFAULT_MACROS: QuickMacro[] = [
    { id: 'm-init', name: 'Iniciativa', command: '1d20+2' },
    { id: 'm-perc', name: 'Percepción', command: '1d20+3' },
    { id: 'm-adv', name: 'Ventaja', command: '2d20kh1' },
    { id: 'm-heal', name: 'Curación', command: '2d4+2' },
  ];

  function readSavedVolume(): number {
    if (typeof localStorage === 'undefined') return 0.45;
    try {
      const raw = localStorage.getItem('vtt_audio_vol');
      const v = raw !== null ? parseFloat(raw) : 0.45;
      return Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : 0.45;
    } catch {
      return 0.45;
    }
  }

  function readSavedMuted(): boolean {
    if (typeof localStorage === 'undefined') return false;
    try {
      return localStorage.getItem('vtt_audio_muted') === '1';
    } catch {
      return false;
    }
  }

  function loadMacros(): QuickMacro[] {
    if (typeof localStorage === 'undefined') return DEFAULT_MACROS;
    try {
      const raw = localStorage.getItem('vtt_macros_v1');
      if (!raw) return DEFAULT_MACROS;
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed)) return parsed;
    } catch {
      // ignore invalid JSON
    }
    return DEFAULT_MACROS;
  }

  let roomId = $state('mesa-1');
  let lastConnectedRoomId = $state<string | null>(null);
  let userName = $state('Aventurero');
  let isGm = $state(false);
  let gmSecret = $state('');
  let sessionToken = $state<string | null>(null);
  let sessionId = $state<string | null>(null);
  let playerId = $state<string | null>(null);
  let inviteCode = $state('');
  let authError = $state<string | null>(null);
  let createdHostCredentialBanner = $state<{ roomId: string; credential: string } | null>(null);
  let campaignReady = $state(false);
  let status = $state<ConnectionStatus>('disconnected');
  let latencyMs = $state<number | null>(null);
  let tokens = $state<Token[]>([]);
  let mapUrl = $state<string | null>(null);
  let mapInput = $state('');
  let grid = $state<GridConfig>({ ...DEFAULT_GRID_CONFIG });

  let round = $state(1);
  let activeTurnId = $state<string | null>(null);
  let turnTimerLimit = $state(0);
  let turnTimerLeft = $state(0);
  let turnTimerPaused = $state(false);
  let lastTimerTurnKey = '';

  $effect(() => {
    const key = `${round}:${activeTurnId ?? ''}:${turnTimerLimit}`;
    if (key !== lastTimerTurnKey) {
      lastTimerTurnKey = key;
      turnTimerLeft = turnTimerLimit;
    }
  });

  $effect(() => {
    if (turnTimerLimit <= 0 || turnTimerPaused || activeView !== 'board') return;
    const id = setInterval(() => {
      if (turnTimerLeft > 0) turnTimerLeft -= 1;
    }, 1000);
    return () => clearInterval(id);
  });

  function formatTimer(sec: number): string {
    const s = Math.max(0, Math.floor(sec));
    const m = Math.floor(s / 60);
    const r = s % 60;
    return `${m}:${r.toString().padStart(2, '0')}`;
  }

  let fogEnabled = $state(false);
  let fogExplorer = $state(true);
  let fogResetSeq = $state(0);
  let fogReveals = $state<FogReveal[]>([]);
  let fogMemory = $state<ClientFogMemoryState>(createEmptyFogMemoryState());
  let walls = $state<Wall[]>([]);
  let selectedWallId = $state<string | null>(null);
  let wallEditCoords = $state<{ x1: string; y1: string; x2: string; y2: string } | null>(null);
  let templates = $state<PinnedTemplate[]>([]);
  let drawings = $state<MapDrawing[]>([]);
  let weather = $state<WeatherType>('none');

  let pinTemplates = $state(false);
  let drawColor = $state('#38bdf8');
  let drawLayer = $state<TokenLayer>('tokens');
  let pendingTextPos = $state<{ x: number; y: number } | null>(null);
  let pendingTextInput = $state('');

  let scenes = $state<SceneInfo[]>([]);
  let activeSceneId = $state('');
  let newSceneName = $state('');
  let bestiary = $state<MonsterTemplate[]>([]);
  let campaign = $state<CampaignInfo>(createDefaultCampaignInfo('mesa-1'));
  let roomUsers = $state<RoomUser[]>([]);
  let handouts = $state<Handout[]>([]);
  let compendium = $state<CompendiumEntry[]>([]);
  let presentedHandout = $state<Handout | null>(null);
  let showBestiary = $state(false);
  let showCharCreator = $state(false);
  let showJournal = $state(false);
  let showCampaigns = $state(false);
  let showCompendium = $state(false);

  async function fetchCompendium() {
    try {
      const res = await fetch(`${getApiBase()}/api/compendium`);
      if (res.ok) {
        compendium = (await res.json()) as CompendiumEntry[];
      }
    } catch {
      // Silencioso si el servidor aún no está disponible
    }
  }

  onMount(() => {
    fetchCompendium();
    if (typeof window !== 'undefined') {
      const params = new URLSearchParams(window.location.search);
      const urlRoom = params.get('room')?.trim();
      const urlInvite = params.get('invite')?.trim();
      if (urlRoom) {
        roomId = urlRoom;
        campaign = createDefaultCampaignInfo(urlRoom);
        messages = [
          ...messages,
          {
            sender: 'Invitación',
            text: `Sala "${urlRoom}" preseleccionada desde enlace de invitación.`,
            system: true,
          },
        ];
      }
      if (urlInvite) {
        inviteCode = urlInvite;
        params.delete('invite');
        const qs = params.toString();
        const cleanUrl = `${window.location.pathname}${qs ? `?${qs}` : ''}${window.location.hash}`;
        window.history.replaceState({}, '', cleanUrl);
      } else {
        const savedToken = loadRoomSessionToken(roomId);
        if (savedToken) {
          sessionToken = savedToken;
          lastConnectedRoomId = roomId;
          socket.connect(roomId, userName.trim() || 'Aventurero', false, '', {
            sessionToken: savedToken,
          });
        }
      }
    }
  });

  let tool = $state<BoardTool>('select');
  let selectedTokenId = $state<string | null>(null);
  let selectedTokenIds = $state<string[]>([]);
  let openSheetTokenId = $state<string | null>(null);
  let editingTokenId = $state<string | null>(null);
  let showMiniaturesGallery = $state(false);
  let showSceneryGallery = $state(false);
  let miniatureTargetTokenId = $state<string | null>(null);
  let showHelp = $state(false);
  let openMenu = $state<MenuId>(null);
  let sidebarTab = $state<SidebarTab>('chat');
  let latestPing = $state<MapPing | null>(null);
  let pingSeq = 0;

  let viewAsPlayer = $state(false);
  let lightTheme = $state(false);
  let view3D = $state(false);
  let tiltDeg = $state(48);
  let yawDeg = $state(0);
  let standees3D = $state(true);
  let graphicsQuality = $state<'low' | 'medium' | 'high'>(
    (typeof localStorage !== 'undefined' &&
      (localStorage.getItem('vtt_graphics_quality') as 'low' | 'medium' | 'high')) ||
      'high'
  );
  let ambientLight = $state<AmbientLight>('day');
  let ambience = $state<AmbientSettings>({ ...DEFAULT_AMBIENCE });
  let lightningSeq = $state(0);
  let showAmbiencePanel = $state(false);
  let cameraFocusSeq = 0;
  let cameraFocus = $state<{ id: number; x: number; y: number; zoom?: number } | null>(null);
  let viewportCenter = $state<{ x: number; y: number; zoom: number }>({ x: 400, y: 300, zoom: 1 });
  let awardXpAmount = $state(100);
  let awardXpReason = $state('');
  let uvttFileInputEl = $state<HTMLInputElement | null>(null);
  let mapSizeDialog = $state<{ url: string; w: number; h: number; isNew: boolean } | null>(null);

  let props = $state<MapProp[]>([]);
  let pins = $state<MapPin[]>([]);
  let showAssetsProps = $state(false);
  let showLoot = $state(false);
  let showJukebox = $state(false);
  let audioState = $state<AudioState>({ ...DEFAULT_AUDIO_STATE });
  const initialAudioVolume = readSavedVolume();
  const initialAudioMuted = readSavedMuted();
  let audioVolume = $state(initialAudioVolume);
  let audioMuted = $state(initialAudioMuted);
  const audioEngine = new VttAudioEngine();
  audioEngine.setVolume(initialAudioVolume);
  audioEngine.setMuted(initialAudioMuted);

  let sidebarCollapsed = $state(false);
  let macros = $state<QuickMacro[]>(loadMacros());
  let showMacroForm = $state(false);
  let newMacroName = $state('');
  let newMacroCmd = $state('');
  let pendingPinPos = $state<{ x: number; y: number } | null>(null);
  let pinTitleInput = $state('');
  let pinNotesInput = $state('');
  let pinHandoutId = $state('');
  let pinVisiblePlayers = $state(true);
  let activePinPopup = $state<MapPin | null>(null);

  let newTokenLabel = $state('Orco');
  let newTokenColor = $state('#22c55e');
  let newTokenSize = $state(1);
  let newTokenLayer = $state<TokenLayer>('tokens');
  let newTokenHp = $state(15);
  let newTokenAc = $state(13);
  let newTokenAvatar = $state<string | null>(null);

  let chatInput = $state('');
  let secretRoll = $state(false);
  let messages = $state<ChatEntry[]>(createInitialSystemMessages());

  let fileInputEl = $state<HTMLInputElement | null>(null);
  let newTokenAvatarInputEl = $state<HTMLInputElement | null>(null);
  let topbarEl = $state<HTMLElement | null>(null);
  let board2dRef = $state<{ cancelActiveInteraction: () => boolean } | null>(null);

  const toolLabels: Record<BoardTool, string> = {
    select: 'Mover',
    ruler: 'Regla lineal',
    circle: 'Área circular',
    cone: 'Cono (5e)',
    cube: 'Cubo (5e)',
    line_aoe: 'Línea (5ft)',
    ping: 'Ping (Alt+Clic)',
    fog_reveal: 'Revelar Niebla',
    wall: 'Muro sólido',
    door: 'Puerta interactiva',
    secret_door: 'Puerta secreta',
    window: 'Ventana',
    draw_free: 'Pincel libre',
    draw_text: 'Texto en mapa',
    pin: 'Pin en mapa',
    spawn_zone: 'Zona reaparición',
  };

  const quickRolls = [
    { label: 'd20', formula: '1d20' },
    { label: 'Vent.', formula: '2d20kh1' },
    { label: 'Desv.', formula: '2d20kl1' },
    { label: 'd12', formula: '1d12' },
    { label: 'd10', formula: '1d10' },
    { label: 'd8', formula: '1d8' },
    { label: 'd6', formula: '1d6' },
    { label: 'd4', formula: '1d4' },
    { label: '4dF', formula: '4dF' },
  ];

  const campaignCompendium = $derived(
    compendium.filter((e) => !(campaign.disabled_manuals ?? []).includes(e.manual_id))
  );

  const selectedToken = $derived(tokens.find((t) => t.id === selectedTokenId) ?? null);
  const sheetToken = $derived(tokens.find((t) => t.id === openSheetTokenId) ?? null);
  const editingToken = $derived(tokens.find((t) => t.id === editingTokenId) ?? null);
  const miniatureTargetToken = $derived(tokens.find((t) => t.id === miniatureTargetTokenId) ?? null);
  const selectedHasMultiattack = $derived(
    (selectedToken?.sheet?.actions ?? []).reduce(
      (acc, a) => acc + (a.multiattack_reps ?? 0),
      0
    ) >= 2
  );

  const effectiveIsGm = $derived(isGm && !viewAsPlayer);
  const showCampaignLoading = $derived(isCampaignLoading(status, campaignReady));

  const activeLayerMeta = $derived(
    LAYER_MENU_ORDER.find((l) => l.id === activeLayer) ?? LAYER_MENU_ORDER[2]
  );
  const activeLayerConfig = $derived(
    layersState[activeLayer] ?? { hidden: false, locked: false }
  );

  const visibleTokens = $derived(
    tokens.filter(
      (t) =>
        effectiveIsGm || (t.layer !== 'gm' && !(layersState[t.layer]?.hidden ?? false))
    )
  );

  const CHARACTER_LAYERS = new Set<TokenLayer>(['tokens', 'rivals', 'gm']);
  const characterTokens = $derived(
    visibleTokens.filter((t) => CHARACTER_LAYERS.has(t.layer))
  );

  const sortedCombatTokens = $derived(
    [...visibleTokens].sort((a, b) => {
      if (a.initiative === null && b.initiative === null) {
        return a.label.localeCompare(b.label);
      }
      if (a.initiative === null) return 1;
      if (b.initiative === null) return -1;
      return b.initiative - a.initiative || a.label.localeCompare(b.label);
    })
  );

  const socket = new VttSocket({
    onStatusChange: (nextStatus) => {
      status = nextStatus;
      if (nextStatus === 'disconnected') {
        latencyMs = null;
        campaignReady = false;
      }
    },
    onLatency: (ms) => {
      latencyMs = ms;
    },
    onMessage: (msg: ServerMessage) => {
      switch (msg.type) {
        case 'welcome':
          tokens = msg.tokens;
          mapUrl = sanitizeMediaUrl(msg.map_url);
          mapInput = mapUrl ?? '';
          grid = msg.grid ?? { size: 50, offset_x: 0, offset_y: 0, alpha: 0.45 };
          round = msg.round;
          activeTurnId = msg.active_turn_id;
          fogEnabled = msg.fog_enabled;
          fogExplorer = msg.fog_explorer ?? true;
          fogReveals = msg.fog_reveals;
          fogMemory = applyFogMemorySnapshot(msg.fog_memory, msg.active_scene_id);
          fogResetSeq += 1;
          walls = msg.walls ?? [];
          templates = msg.templates ?? [];
          drawings = msg.drawings ?? [];
          weather = msg.weather ?? 'none';
          ambientLight = msg.ambient_light ?? 'day';
          props = msg.props ?? [];
          pins = msg.pins ?? [];
          layersState = msg.layers_state ?? {};
          cameraLocked = msg.camera_locked ?? false;
          spawnZone = msg.spawn_zone ?? null;
          ambience = msg.ambience ?? { ...DEFAULT_AMBIENCE };
          scenes = msg.scenes;
          activeSceneId = msg.active_scene_id;
          bestiary = msg.bestiary ?? [];
          if (msg.campaign) campaign = msg.campaign;
          roomUsers = msg.users ?? [];
          handouts = msg.handouts ?? [];
          if (msg.audio) {
            audioState = msg.audio;
            audioEngine.applyState(msg.audio);
          }
          campaignReady = true;
          messages = [
            ...messages,
            { sender: 'Sistema', text: `Conectado a campaña "${msg.campaign?.name ?? msg.room_id}"`, system: true },
          ];
          break;
        case 'auth_result':
          isGm = msg.is_gm;
          if (!msg.is_gm) {
            viewAsPlayer = false;
          }
          if (msg.user_name) {
            userName = msg.user_name;
          }
          sessionId = msg.session_id;
          playerId = msg.player_id;
          authError = null;
          if (msg.session_token) {
            sessionToken = msg.session_token;
            saveRoomSessionToken(msg.room_id, msg.session_token);
          }
          gmSecret = '';
          inviteCode = '';
          break;
        case 'auth_error':
          authError = msg.message;
          messages = [...messages, { sender: 'Autenticación', text: msg.message, system: true }];
          if (
            msg.code === 'invalid_session' ||
            msg.code === 'session_expired' ||
            msg.code === 'session_revoked' ||
            msg.code === 'logged_out'
          ) {
            clearRoomSessionToken(roomId);
            sessionToken = null;
            sessionId = null;
            playerId = null;
            isGm = false;
            viewAsPlayer = false;
            campaignReady = false;
            walls = [];
            selectedWallId = null;
            wallEditCoords = null;
          }
          if (
            !campaignReady ||
            msg.code === 'session_expired' ||
            msg.code === 'session_revoked' ||
            msg.code === 'session_replaced' ||
            msg.code === 'logged_out'
          ) {
            isGm = false;
            viewAsPlayer = false;
            lastConnectedRoomId = null;
            socket.disconnect();
          }
          break;
        case 'join_result':
          isGm = msg.is_gm;
          if (!msg.is_gm) {
            viewAsPlayer = false;
          }
          if (msg.reason) {
            messages = [...messages, { sender: 'Permisos', text: msg.reason, system: true }];
          }
          break;
        case 'campaign_updated':
          campaign = msg.campaign;
          break;
        case 'users_updated':
          roomUsers = msg.users;
          break;
        case 'handouts_updated':
          handouts = msg.handouts;
          break;
        case 'handout_presented':
          presentedHandout = msg.handout;
          messages = [
            ...messages,
            { sender: 'Diario', text: `📜 El DM mostró "${msg.handout.title}" a la mesa.`, system: true },
          ];
          break;
        case 'user_joined':
          messages = [
            ...messages,
            { sender: 'Sistema', text: `${msg.user_name} se unió a la mesa.`, system: true },
          ];
          break;
        case 'user_left':
          messages = [
            ...messages,
            { sender: 'Sistema', text: `Un jugador salió de la mesa.`, system: true },
          ];
          break;
        case 'chat':
          messages = [...messages, { sender: msg.sender, text: msg.text }];
          break;
        case 'dice_rolled':
          messages = [...messages, { sender: msg.sender, roll: msg.result }];
          audioEngine.playSfx('dice');
          break;
        case 'dice_error':
          messages = [...messages, { sender: 'Error de dados', text: msg.message, system: true }];
          break;
        case 'token_moved':
          tokens = tokens.map((t) =>
            t.id === msg.id
              ? { ...t, x: msg.x, y: msg.y, last_trail: msg.last_trail ?? t.last_trail }
              : t
          );
          break;
        case 'tokens_moved': {
          const mapMoves = new Map(msg.moves.map((m) => [m.id, m]));
          tokens = tokens.map((t) => {
            const mv = mapMoves.get(t.id);
            return mv ? { ...t, x: mv.x, y: mv.y } : t;
          });
          break;
        }
        case 'camera_focused':
          cameraFocusSeq += 1;
          cameraFocus = { id: cameraFocusSeq, x: msg.x, y: msg.y, zoom: msg.zoom };
          break;
        case 'ambient_light_updated':
          ambientLight = msg.ambient;
          break;
        case 'ambience_updated':
          ambience = msg.ambience;
          break;
        case 'lightning_triggered':
          lightningSeq += 1;
          audioEngine.playSfx('spell');
          break;
        case 'audio_updated':
          audioState = msg.audio;
          audioEngine.applyState(msg.audio);
          break;
        case 'sfx_played':
          audioEngine.playSfx(msg.sfx);
          break;
        case 'props_updated':
          props = msg.props;
          break;
        case 'pins_updated':
          pins = msg.pins;
          break;
        case 'token_added':
          if (!tokens.some((t) => t.id === msg.token.id)) {
            tokens = [...tokens, msg.token];
          }
          break;
        case 'tokens_added': {
          const existing = new Set(tokens.map((t) => t.id));
          const fresh = msg.tokens.filter((t) => !existing.has(t.id));
          if (fresh.length > 0) {
            tokens = [...tokens, ...fresh];
          }
          break;
        }
        case 'bestiary_updated':
          bestiary = msg.bestiary;
          break;
        case 'token_updated':
          tokens = tokens.map((t) => (t.id === msg.token.id ? msg.token : t));
          break;
        case 'tokens_updated': {
          const updatedMap = new Map(msg.tokens.map((t) => [t.id, t]));
          tokens = tokens.map((t) => updatedMap.get(t.id) ?? t);
          break;
        }
        case 'token_removed':
          tokens = tokens.filter((t) => t.id !== msg.id);
          if (selectedTokenIds.includes(msg.id)) {
            selectedTokenIds = selectedTokenIds.filter((id) => id !== msg.id);
          }
          if (selectedTokenId === msg.id) {
            selectedTokenId = selectedTokenIds[0] ?? null;
          }
          break;
        case 'turn_updated':
          round = msg.round;
          activeTurnId = msg.active_turn_id;
          break;
        case 'map_updated':
          mapUrl = sanitizeMediaUrl(msg.url);
          mapInput = mapUrl ?? '';
          break;
        case 'grid_updated':
          grid = msg.grid;
          break;
        case 'fog_updated':
          fogEnabled = msg.enabled;
          fogExplorer = msg.explorer_mode ?? true;
          fogReveals = msg.reveals;
          if (msg.reset_memory) {
            fogMemory = createEmptyFogMemoryState(activeSceneId);
            fogResetSeq += 1;
          }
          break;
        case 'fog_memory_updated': {
          const delta = applyFogMemoryDelta(fogMemory, msg, activeSceneId);
          fogMemory = delta.state;
          if (delta.fullRebuild) {
            fogResetSeq += 1;
          }
          if (delta.needsResync && status === 'connected' && !effectiveIsGm) {
            socket.send({ type: 'request_fog_memory', scene_id: activeSceneId });
          }
          break;
        }
        case 'walls_updated':
          walls = msg.walls;
          if (selectedWallId && !walls.some((w) => w.id === selectedWallId)) {
            selectedWallId = null;
            wallEditCoords = null;
          }
          break;
        case 'wall_removed':
          walls = walls.filter((w) => w.id !== msg.id);
          if (selectedWallId === msg.id) {
            selectedWallId = null;
            wallEditCoords = null;
          }
          break;
        case 'templates_updated':
          templates = msg.templates;
          break;
        case 'drawings_updated':
          drawings = msg.drawings;
          break;
        case 'weather_updated':
          weather = msg.weather;
          break;
        case 'scenes_updated':
          scenes = msg.scenes;
          activeSceneId = msg.active_scene_id;
          break;
        case 'scene_switched':
          activeSceneId = msg.active_scene_id;
          tokens = msg.tokens;
          mapUrl = sanitizeMediaUrl(msg.map_url);
          mapInput = mapUrl ?? '';
          grid = msg.grid ?? { size: 50, offset_x: 0, offset_y: 0, alpha: 0.45 };
          fogEnabled = msg.fog_enabled;
          fogExplorer = msg.fog_explorer ?? true;
          fogReveals = msg.fog_reveals;
          fogMemory = applyFogMemorySnapshot(msg.fog_memory, msg.active_scene_id);
          fogResetSeq += 1;
          walls = msg.walls ?? [];
          templates = msg.templates ?? [];
          drawings = msg.drawings ?? [];
          weather = msg.weather ?? 'none';
          ambientLight = msg.ambient_light ?? 'day';
          props = msg.props ?? [];
          pins = msg.pins ?? [];
          layersState = msg.layers_state ?? {};
          spawnZone = msg.spawn_zone ?? null;
          ambience = msg.ambience ?? { ...DEFAULT_AMBIENCE };
          selectedTokenId = null;
          selectedTokenIds = [];
          selectedWallId = null;
          wallEditCoords = null;
          break;
        case 'layer_state_updated':
          layersState = msg.layers_state ?? {};
          break;
        case 'camera_lock_updated':
          cameraLocked = msg.locked;
          break;
        case 'spawn_zone_updated':
          spawnZone = msg.spawn_zone ?? null;
          break;
        case 'map_pinged':
          pingSeq += 1;
          latestPing = {
            id: pingSeq,
            sender: msg.sender,
            x: msg.x,
            y: msg.y,
            color: msg.color,
          };
          break;
      }
    },
  });

  function toggleMenu(menu: MenuId) {
    openMenu = openMenu === menu ? null : menu;
  }

  function selectTool(nextTool: BoardTool) {
    tool = nextTool;
    openMenu = null;
  }

  function selectActiveLayer(layer: TokenLayer) {
    if (layer === 'gm' && !isGm) return;
    activeLayer = layer;
    newTokenLayer = layer;
    drawLayer = layer === 'gm' ? 'gm' : 'tokens';
  }

  function toggleLayerFlag(layer: TokenLayer, field: 'hidden' | 'locked') {
    if (!effectiveIsGm || status !== 'connected') return;
    const curr = layersState[layer] ?? { hidden: false, locked: false };
    const nextHidden = field === 'hidden' ? !curr.hidden : curr.hidden;
    const nextLocked = field === 'locked' ? !curr.locked : curr.locked;
    layersState = { ...layersState, [layer]: { hidden: nextHidden, locked: nextLocked } };
    socket.send({
      type: 'set_layer_state',
      layer,
      hidden: nextHidden,
      locked: nextLocked,
    });
  }

  function resetCampaignSessionState(targetRoomId = roomId) {
    const clean = createCleanCampaignSessionState(targetRoomId);
    // Privilegios y metadatos de sesión
    gmSecret = clean.gmSecret;
    sessionToken = clean.sessionToken;
    sessionId = clean.sessionId;
    playerId = clean.playerId;
    inviteCode = clean.inviteCode;
    authError = clean.authError;
    isGm = clean.isGm;
    viewAsPlayer = clean.viewAsPlayer;
    secretRoll = clean.secretRoll;
    campaignReady = clean.campaignReady;
    latencyMs = clean.latencyMs;
    // Estado del tablero y escena
    tokens = clean.tokens;
    mapUrl = clean.mapUrl;
    mapInput = clean.mapInput;
    grid = clean.grid;
    scenes = clean.scenes;
    activeSceneId = clean.activeSceneId;
    newSceneName = clean.newSceneName;
    cloneSceneName = clean.cloneSceneName;
    bestiary = clean.bestiary;
    campaign = clean.campaign;
    roomUsers = clean.roomUsers;
    handouts = clean.handouts;
    presentedHandout = clean.presentedHandout;
    props = clean.props;
    pins = clean.pins;
    drawings = clean.drawings;
    walls = clean.walls;
    selectedWallId = null;
    wallEditCoords = null;
    templates = clean.templates;
    fogEnabled = clean.fogEnabled;
    fogExplorer = clean.fogExplorer;
    fogReveals = clean.fogReveals;
    fogMemory = clean.fogMemory;
    fogResetSeq += 1;
    layersState = clean.layersState;
    activeLayer = clean.activeLayer;
    cameraLocked = clean.cameraLocked;
    spawnZone = clean.spawnZone;
    cameraFocus = clean.cameraFocus;
    latestPing = clean.latestPing;
    weather = clean.weather;
    ambientLight = clean.ambientLight;
    ambience = clean.ambience;
    showMovementTrail = clean.showMovementTrail;
    // Combate y temporizador
    round = clean.round;
    activeTurnId = clean.activeTurnId;
    turnTimerLimit = clean.turnTimerLimit;
    turnTimerLeft = clean.turnTimerLeft;
    turnTimerPaused = clean.turnTimerPaused;
    lastTimerTurnKey = clean.lastTimerTurnKey;
    // Chat y audio de campaña
    chatInput = clean.chatInput;
    messages = clean.messages;
    audioState = clean.audioState;
    audioEngine.applyState(clean.audioState);
    // Herramientas, selecciones, formularios efímeros y modales
    tool = clean.tool;
    pinTemplates = clean.pinTemplates;
    drawLayer = clean.drawLayer;
    selectedTokenId = clean.selectedTokenId;
    selectedTokenIds = clean.selectedTokenIds;
    openSheetTokenId = clean.openSheetTokenId;
    editingTokenId = clean.editingTokenId;
    miniatureTargetTokenId = clean.miniatureTargetTokenId;
    pendingTextPos = clean.pendingTextPos;
    pendingTextInput = clean.pendingTextInput;
    pendingPinPos = clean.pendingPinPos;
    pinTitleInput = clean.pinTitleInput;
    pinNotesInput = clean.pinNotesInput;
    pinHandoutId = clean.pinHandoutId;
    pinVisiblePlayers = clean.pinVisiblePlayers;
    activePinPopup = clean.activePinPopup;
    mapSizeDialog = clean.mapSizeDialog;
    awardXpAmount = clean.awardXpAmount;
    awardXpReason = clean.awardXpReason;
    newMacroName = clean.newMacroName;
    newMacroCmd = clean.newMacroCmd;
    newTokenLabel = clean.newTokenLabel;
    newTokenColor = clean.newTokenColor;
    newTokenSize = clean.newTokenSize;
    newTokenLayer = clean.newTokenLayer;
    newTokenHp = clean.newTokenHp;
    newTokenAc = clean.newTokenAc;
    newTokenAvatar = clean.newTokenAvatar;
    openMenu = clean.openMenu;
    showHelp = clean.showHelp;
    showBestiary = clean.showBestiary;
    showCharCreator = clean.showCharCreator;
    showJournal = clean.showJournal;
    showCampaigns = clean.showCampaigns;
    showCompendium = clean.showCompendium;
    showMiniaturesGallery = clean.showMiniaturesGallery;
    showSceneryGallery = clean.showSceneryGallery;
    showAmbiencePanel = clean.showAmbiencePanel;
    showAssetsProps = clean.showAssetsProps;
    showLoot = clean.showLoot;
    showJukebox = clean.showJukebox;
    sessionModalMode = clean.sessionModalMode;
    showMacroForm = clean.showMacroForm;
  }

  function handleRoomIdChange(nextRoomId: string) {
    if (nextRoomId === roomId) return;
    if (lastConnectedRoomId !== null && nextRoomId.trim() !== lastConnectedRoomId) {
      resetCampaignSessionState(nextRoomId);
      lastConnectedRoomId = null;
    } else if (isGm || gmSecret || viewAsPlayer) {
      isGm = false;
      gmSecret = '';
      viewAsPlayer = false;
    }
    roomId = nextRoomId;
  }

  function handleConnect() {
    const targetRoom = roomId.trim();
    if (!targetRoom || !userName.trim()) return;
    if (lastConnectedRoomId !== null && lastConnectedRoomId !== targetRoom) {
      resetCampaignSessionState(targetRoom);
    }
    const cleanSecret = gmSecret.trim();
    const cleanInvite = inviteCode.trim();
    const savedTok = !cleanSecret && !cleanInvite ? sessionToken || loadRoomSessionToken(targetRoom) : null;
    if (!cleanSecret && !cleanInvite && !savedTok) {
      authError = 'Ingresa tu credencial de anfitrión (DM) o un código de invitación para conectarte.';
      messages = [...messages, { sender: 'Autenticación', text: authError, system: true }];
      return;
    }
    authError = null;
    campaignReady = false;
    lastConnectedRoomId = targetRoom;
    socket.connect(targetRoom, userName.trim(), false, cleanSecret, {
      sessionToken: savedTok ?? undefined,
      inviteCode: cleanInvite || undefined,
    });
    openMenu = null;
  }

  function handleEnterBoard() {
    if (status !== 'connected') {
      handleConnect();
    }
    activeView = 'board';
    openMenu = null;
  }

  function handleHttpAuthError(httpStatus: number, message?: string) {
    if (httpStatus === 401) {
      clearRoomSessionToken(roomId);
      sessionToken = null;
      sessionId = null;
      playerId = null;
      isGm = false;
      viewAsPlayer = false;
      campaignReady = false;
      lastConnectedRoomId = null;
      authError = message || 'Tu sesión expiró o fue revocada. Vuelve a autenticarte.';
      socket.disconnect();
      return;
    }
    if (httpStatus === 403) {
      const msg = message || 'No tenés permiso de Director de Juego para esa operación.';
      authError = msg;
      messages = [...messages, { sender: 'Permisos', text: msg, system: true }];
    }
  }

  function handleSelectCampaign(nextRoomId: string) {
    socket.disconnect();
    resetCampaignSessionState(nextRoomId);
    roomId = nextRoomId;
    const savedTok = loadRoomSessionToken(nextRoomId);
    if (savedTok && userName.trim()) {
      sessionToken = savedTok;
      lastConnectedRoomId = nextRoomId;
      socket.connect(nextRoomId, userName.trim(), false, '', { sessionToken: savedTok });
    } else {
      lastConnectedRoomId = null;
    }
  }

  function handleCampaignCreated(created: CreateCampaignResponse) {
    saveRoomSessionToken(created.id, created.session_token);
    if (created.host_credential) {
      createdHostCredentialBanner = {
        roomId: created.id,
        credential: created.host_credential,
      };
    } else {
      createdHostCredentialBanner = null;
    }
    socket.disconnect();
    resetCampaignSessionState(created.id);
    roomId = created.id;
    sessionToken = created.session_token;
    sessionId = created.session_id;
    playerId = created.player_id;
    lastConnectedRoomId = created.id;
    socket.connect(created.id, userName.trim() || 'DM', false, '', {
      sessionToken: created.session_token,
    });
  }

  function handleUpdateCampaign(
    name: string,
    description: string,
    newSecret?: string,
    privateNotes?: string,
    allowGuest?: boolean,
    disabledManuals?: string[]
  ) {
    if (status !== 'connected') return;
    socket.send({
      type: 'update_campaign',
      name,
      description,
      gm_secret: newSecret,
      private_notes: privateNotes,
      allow_guest: allowGuest,
      disabled_manuals: disabledManuals,
    });
  }

  function handleUpsertHandout(handout: Handout) {
    if (status !== 'connected') return;
    socket.send({ type: 'upsert_handout', handout });
  }

  function handleDeleteHandout(id: string) {
    if (status !== 'connected') return;
    socket.send({ type: 'delete_handout', id });
  }

  function handleShowHandoutToPlayers(id: string) {
    if (status !== 'connected') return;
    socket.send({ type: 'show_handout_to_players', id });
  }

  function handleUnauthorizedDrag(label: string) {
    messages = [
      ...messages,
      {
        sender: 'Permisos',
        text: `No tenés permiso para mover "${label}" (pertenece a otro jugador o al DM).`,
        system: true,
      },
    ];
  }

  function handleDisconnect() {
    socket.disconnect();
    lastConnectedRoomId = null;
    const preservedToken = sessionToken;
    resetCampaignSessionState(roomId);
    sessionToken = preservedToken;
  }

  async function handleLogout() {
    const tok = sessionToken || loadRoomSessionToken(roomId);
    if (tok) {
      try {
        await fetch(`${getApiBase()}/api/auth/logout`, {
          method: 'POST',
          headers: { Authorization: `Bearer ${tok}` },
        });
      } catch {
        // ignore network errors on logout
      }
    }
    clearRoomSessionToken(roomId);
    socket.disconnect();
    lastConnectedRoomId = null;
    resetCampaignSessionState(roomId);
  }

  function handleSendChat(e: Event) {
    e.preventDefault();
    const text = chatInput.trim();
    if (!text || status !== 'connected') return;
    socket.send({ type: 'chat', sender: userName.trim(), text });
    chatInput = '';
  }

  function handleQuickRoll(formula: string) {
    if (status !== 'connected') return;
    sidebarTab = 'chat';
    sidebarCollapsed = false;
    socket.send({
      type: 'roll_dice',
      sender: userName.trim(),
      formula,
      secret: secretRoll,
    });
  }

  function saveMacrosList(list: QuickMacro[]) {
    macros = list;
    if (typeof localStorage !== 'undefined') {
      try {
        localStorage.setItem('vtt_macros_v1', JSON.stringify(list));
      } catch {
        // ignore storage quota errors
      }
    }
  }

  function runMacro(macro: QuickMacro) {
    if (status !== 'connected') return;
    const cmd = macro.command.trim();
    if (!cmd) return;
    sidebarTab = 'chat';
    sidebarCollapsed = false;
    if (/^\/r(?:oll)?\s+/i.test(cmd)) {
      const formula = cmd.replace(/^\/r(?:oll)?\s+/i, '').trim();
      if (formula) handleQuickRoll(formula);
      return;
    }
    if (cmd.startsWith('/')) {
      socket.send({ type: 'chat', sender: userName.trim(), text: cmd });
      return;
    }
    if (/^(\d*d\d+|\d+\s*[+-])/i.test(cmd)) {
      handleQuickRoll(cmd);
      return;
    }
    socket.send({ type: 'chat', sender: userName.trim(), text: cmd });
  }

  function addMacro(e: Event) {
    e.preventDefault();
    const name = newMacroName.trim();
    const command = newMacroCmd.trim();
    if (!name || !command) return;
    saveMacrosList([...macros, { id: `m-${Date.now()}`, name, command }]);
    newMacroName = '';
    newMacroCmd = '';
    showMacroForm = false;
  }

  function removeMacro(id: string) {
    saveMacrosList(macros.filter((m) => m.id !== id));
  }

  function handleAudioVolumeChange(v: number) {
    audioVolume = Math.max(0, Math.min(1, v));
    audioEngine.setVolume(audioVolume);
    if (typeof localStorage !== 'undefined') {
      try {
        localStorage.setItem('vtt_audio_vol', String(audioVolume));
      } catch {
        // ignore
      }
    }
  }

  function handleAudioToggleMute() {
    audioMuted = !audioMuted;
    audioEngine.setMuted(audioMuted);
    if (typeof localStorage !== 'undefined') {
      try {
        localStorage.setItem('vtt_audio_muted', audioMuted ? '1' : '0');
      } catch {
        // ignore
      }
    }
  }

  function handleMoveToken(id: string, x: number, y: number) {
    tokens = tokens.map((t) => (t.id === id ? { ...t, x, y } : t));
    socket.send({ type: 'move_token', id, x, y });
  }

  function handlePingMap(x: number, y: number) {
    if (status !== 'connected') return;
    socket.send({
      type: 'ping_map',
      sender: userName.trim(),
      x,
      y,
      color: isGm ? '#a855f7' : '#facc15',
    });
  }

  function handleAddToken() {
    if (status !== 'connected' || !newTokenLabel.trim()) return;
    const size = Number(newTokenSize) || 1;
    const hp = Math.max(1, Number(newTokenHp) || 10);
    const ac = Number(newTokenAc) || 10;
    const gs = Math.max(20, grid.size || 50);
    const halfSpan = (size * gs) / 2;
    const targetLayer = isGm ? newTokenLayer : 'tokens';
    const base = targetLayer === 'tokens' && spawnZone ? spawnZone : viewportCenter;
    const sx = Math.round((base.x - grid.offset_x - halfSpan) / gs) * gs + halfSpan + grid.offset_x;
    const sy = Math.round((base.y - grid.offset_y - halfSpan) / gs) * gs + halfSpan + grid.offset_y;
    socket.send({
      type: 'add_token',
      label: newTokenLabel.trim(),
      color: newTokenColor,
      size,
      layer: targetLayer,
      x: sx,
      y: sy,
      hp,
      max_hp: hp,
      ac,
      avatar: newTokenAvatar,
    });
    newTokenAvatar = null;
    openMenu = null;
  }

  function compressAvatarFile(file: File, onReady: (dataUrl: string) => void) {
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== 'string') return;
      const img = new Image();
      img.onload = () => {
        const MAX_DIM = 256;
        let { width, height } = img;
        if (width > MAX_DIM || height > MAX_DIM) {
          const ratio = Math.min(MAX_DIM / width, MAX_DIM / height);
          width = Math.round(width * ratio);
          height = Math.round(height * ratio);
        }
        const canvas = document.createElement('canvas');
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext('2d');
        if (ctx) {
          ctx.drawImage(img, 0, 0, width, height);
          onReady(canvas.toDataURL('image/webp', 0.85));
        }
      };
      img.src = reader.result;
    };
    reader.readAsDataURL(file);
  }

  function handleNewTokenAvatarChange(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    compressAvatarFile(file, (dataUrl) => {
      newTokenAvatar = dataUrl;
    });
    input.value = '';
  }

  function adjustTokenHp(token: Token, delta: number) {
    if (status !== 'connected') return;
    const prevHp = token.hp;
    let nextTemp = token.temp_hp ?? 0;
    let nextHp = prevHp;

    if (delta < 0) {
      let dmg = Math.abs(delta);
      if (nextTemp > 0) {
        const absorbed = Math.min(nextTemp, dmg);
        nextTemp -= absorbed;
        dmg -= absorbed;
      }
      nextHp = Math.max(0, prevHp - dmg);
    } else {
      nextHp = Math.min(token.max_hp, prevHp + delta);
    }

    socket.send({ type: 'update_token', id: token.id, hp: nextHp, temp_hp: nextTemp });

    // Chequeo automático de Concentración si recibe daño real en PG
    const damageTaken = prevHp - nextHp;
    if (damageTaken > 0 && (token.conditions ?? []).includes('Concentración')) {
      const dc = Math.max(10, Math.floor(damageTaken / 2));
      const conScore = token.sheet?.con ?? 10;
      const conMod = Math.floor((conScore - 10) / 2);
      const isProf = (token.sheet?.save_proficiencies ?? []).includes('CON');
      const bonus = conMod + (isProf ? (token.sheet?.proficiency ?? 2) : 0);
      const sign = bonus >= 0 ? `+${bonus}` : `${bonus}`;
      socket.send({
        type: 'chat',
        sender: 'Concentración',
        text: `⚠️ ${token.label} recibió ${damageTaken} de daño mientras mantiene Concentración (Salvación CON CD ${dc}):`,
      });
      handleRollFormula(`1d20${sign}`, `${token.label} · Salvación CON (CD ${dc})`);
    }
  }

  function setTokenInitiative(token: Token, value: string) {
    if (status !== 'connected') return;
    const parsed = value.trim() === '' ? null : Number(value);
    if (parsed !== null && Number.isNaN(parsed)) return;
    socket.send({ type: 'update_token', id: token.id, initiative: parsed });
  }

  function rollTokenInitiative(token: Token) {
    if (status !== 'connected') return;
    socket.send({ type: 'roll_initiative', token_id: token.id });
  }

  function handleUploadAvatarFile(file: File) {
    if (!selectedToken || status !== 'connected') return;
    const tokenId = selectedToken.id;
    compressAvatarFile(file, (dataUrl) => {
      socket.send({ type: 'update_token', id: tokenId, avatar: dataUrl });
    });
  }

  function selectWallForEdit(id: string | null) {
    if (!effectiveIsGm || !id) {
      selectedWallId = null;
      wallEditCoords = null;
      return;
    }
    const target = walls.find((w) => w.id === id);
    if (!target) {
      selectedWallId = null;
      wallEditCoords = null;
      return;
    }
    selectedWallId = id;
    wallEditCoords = {
      x1: String(Math.round(target.x1)),
      y1: String(Math.round(target.y1)),
      x2: String(Math.round(target.x2)),
      y2: String(Math.round(target.y2)),
    };
  }

  function handleAddWall(
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    kind: WallKind,
    options?: { locked?: boolean; secret?: boolean }
  ) {
    if (status !== 'connected' || !effectiveIsGm) return;
    socket.send({
      type: 'add_wall',
      x1,
      y1,
      x2,
      y2,
      kind,
      ...(options?.locked ? { locked: true } : {}),
      ...(options?.secret ? { secret: true } : {}),
    });
  }

  function handleUpdateWall(
    id: string,
    patch: {
      x1?: number;
      y1?: number;
      x2?: number;
      y2?: number;
      open?: boolean;
      locked?: boolean;
      secret?: boolean;
      revealed?: boolean;
    }
  ) {
    if (status !== 'connected' || !effectiveIsGm) return;
    socket.send({ type: 'update_wall', id, ...patch });
  }

  function handleSaveWallGeometry(id: string) {
    if (!wallEditCoords) return;
    const x1 = Number(wallEditCoords.x1);
    const y1 = Number(wallEditCoords.y1);
    const x2 = Number(wallEditCoords.x2);
    const y2 = Number(wallEditCoords.y2);
    if (![x1, y1, x2, y2].every((v) => Number.isFinite(v))) return;
    handleUpdateWall(id, { x1, y1, x2, y2 });
  }

  function handleRemoveWall(id: string) {
    if (status !== 'connected' || !effectiveIsGm) return;
    socket.send({ type: 'remove_wall', id });
  }

  function handleToggleDoor(id: string) {
    if (status !== 'connected') return;
    socket.send({ type: 'toggle_door', id });
  }

  function handleBlockedMove() {
    messages = [
      ...messages,
      {
        sender: 'Tablero',
        text: 'Movimiento bloqueado por un muro, ventana o puerta cerrada.',
        system: true,
      },
    ];
  }

  function handleAddTemplate(tpl: {
    kind: TemplateKind;
    x1: number;
    y1: number;
    x2: number;
    y2: number;
    color: string;
    label: string;
  }) {
    if (status !== 'connected') return;
    socket.send({ type: 'add_template', ...tpl });
  }

  function handleClearTemplates() {
    if (status !== 'connected') return;
    socket.send({ type: 'clear_templates' });
    openMenu = null;
  }

  function handleAddDrawing(drw: {
    kind: 'freehand' | 'text';
    points: DrawPoint[];
    x: number;
    y: number;
    text: string;
    color: string;
    layer: TokenLayer;
  }) {
    if (status !== 'connected') return;
    socket.send({ type: 'add_drawing', ...drw });
  }

  function handleSubmitTextDrawing(e: Event) {
    e.preventDefault();
    if (!pendingTextPos || !pendingTextInput.trim() || status !== 'connected') {
      pendingTextPos = null;
      return;
    }
    socket.send({
      type: 'add_drawing',
      kind: 'text',
      points: [],
      x: pendingTextPos.x,
      y: pendingTextPos.y,
      text: pendingTextInput.trim(),
      color: drawColor,
      layer: isGm ? drawLayer : 'tokens',
    });
    pendingTextInput = '';
    pendingTextPos = null;
  }

  function handleClearDrawings() {
    if (status !== 'connected') return;
    socket.send({ type: 'clear_drawings' });
    openMenu = null;
  }

  function handleSubmitPin(e: Event) {
    e.preventDefault();
    if (!pendingPinPos || !pinTitleInput.trim() || status !== 'connected') {
      pendingPinPos = null;
      return;
    }
    socket.send({
      type: 'add_pin',
      pin: {
        id: '',
        x: pendingPinPos.x,
        y: pendingPinPos.y,
        title: pinTitleInput.trim(),
        color: '#0ea5e9',
        handout_id: pinHandoutId ? pinHandoutId : null,
        notes: pinNotesInput.trim(),
        visible_to_players: pinVisiblePlayers,
      },
    });
    pendingPinPos = null;
    pinTitleInput = '';
    pinNotesInput = '';
    pinHandoutId = '';
  }

  function handleClickPin(pin: MapPin) {
    if (pin.handout_id) {
      const h = handouts.find((x) => x.id === pin.handout_id);
      if (h) {
        presentedHandout = h;
        return;
      }
    }
    activePinPopup = pin;
  }

  function handleClearWalls() {
    if (status !== 'connected' || !effectiveIsGm) return;
    socket.send({ type: 'clear_walls' });
    selectedWallId = null;
    wallEditCoords = null;
    openMenu = null;
  }

  function handleSaveSheet(
    tokenId: string,
    updates: {
      label: string;
      hp: number;
      max_hp: number;
      temp_hp: number;
      ac: number;
      vision_range: number;
      avatar: string | null;
      conditions: string[];
      sheet: CharacterSheet;
    }
  ) {
    if (status !== 'connected') return;
    socket.send({
      type: 'update_token',
      id: tokenId,
      ...updates,
    });
  }

  function handleMoveTokens(moves: TokenMove[]) {
    if (status !== 'connected' || moves.length === 0) return;
    const mapMoves = new Map(moves.map((m) => [m.id, m]));
    tokens = tokens.map((t) => {
      const mv = mapMoves.get(t.id);
      return mv ? { ...t, x: mv.x, y: mv.y } : t;
    });
    socket.send({ type: 'move_tokens', moves });
  }

  function handleDuplicateSelected() {
    if (status !== 'connected' || !selectedToken) return;
    socket.send({ type: 'duplicate_token', id: selectedToken.id });
  }

  function rotateSelectedToken(deltaDeg: number) {
    if (status !== 'connected' || !selectedToken) return;
    const nextRot = (((selectedToken.rotation ?? 0) + deltaDeg) % 360 + 360) % 360;
    socket.send({ type: 'update_token', id: selectedToken.id, rotation: nextRot });
  }

  function setSelectedVisionAngle(angle: number) {
    if (status !== 'connected' || !selectedToken) return;
    socket.send({ type: 'update_token', id: selectedToken.id, vision_angle: angle });
  }

  function addSelectedTempHp(delta: number) {
    if (status !== 'connected' || !selectedToken) return;
    const next = Math.max(0, (selectedToken.temp_hp ?? 0) + delta);
    socket.send({ type: 'update_token', id: selectedToken.id, temp_hp: next });
  }

  function handleAddTimedEffectQuick(token: Token, name: string, rounds: number) {
    const clean = name.trim();
    if (status !== 'connected' || !clean) return;
    const safeRounds = Math.max(1, Number(rounds) || 1);
    const next: TimedEffect[] = [
      ...(token.timed_effects ?? []),
      { id: crypto.randomUUID(), name: clean, rounds_left: safeRounds },
    ];
    socket.send({ type: 'update_token', id: token.id, timed_effects: next });
  }

  function handleCastSpellQuick(token: Token, spell: SpellEntry, consumeSlot: boolean) {
    if (status !== 'connected') return;
    const lvlLabel = spell.level === 0 ? 'Truco' : `Nv ${spell.level}`;
    socket.send({
      type: 'chat',
      sender: token.label,
      text: `✨ Lanza ${spell.name} (${lvlLabel})${spell.concentration ? ' · [Concentración]' : ''}${spell.save_ability ? ` · Salv ${spell.save_ability}` : ''}`,
    });
    if (spell.damage_formula.trim()) {
      handleRollFormula(spell.damage_formula.trim(), `${token.label} · ${spell.name}`);
    }
    if (consumeSlot && spell.level > 0 && token.sheet?.spell_slots) {
      let consumed = false;
      const nextSlots = token.sheet.spell_slots.map((s) => {
        if (!consumed && s.level === spell.level && s.used < s.total) {
          consumed = true;
          return { ...s, used: s.used + 1 };
        }
        return s;
      });
      if (consumed) {
        socket.send({
          type: 'update_token',
          id: token.id,
          sheet: { ...token.sheet, spell_slots: nextSlots },
        });
      }
    }
  }

  function handleToggleSpellSlotQuick(token: Token, level: number, delta: number) {
    if (status !== 'connected' || !token.sheet?.spell_slots) return;
    const nextSlots = token.sheet.spell_slots.map((s) => {
      if (s.level !== level) return s;
      const nextUsed = Math.max(0, Math.min(s.total, s.used + delta));
      return { ...s, used: nextUsed };
    });
    socket.send({
      type: 'update_token',
      id: token.id,
      sheet: { ...token.sheet, spell_slots: nextSlots },
    });
  }

  function handleRemoveTimedEffect(token: Token, effId: string) {
    if (status !== 'connected') return;
    const next = (token.timed_effects ?? []).filter((ef) => ef.id !== effId);
    socket.send({ type: 'update_token', id: token.id, timed_effects: next });
  }

  function handleFocusCameraAll() {
    if (status !== 'connected') return;
    socket.send({
      type: 'focus_camera',
      x: viewportCenter.x,
      y: viewportCenter.y,
      zoom: viewportCenter.zoom,
    });
    openMenu = null;
  }

  function handleAwardXp() {
    if (status !== 'connected' || awardXpAmount <= 0) return;
    const targets = visibleTokens.filter((t) => t.layer === 'tokens' && (t.owner || !t.patrol_id));
    const ids = (targets.length > 0 ? targets : visibleTokens).map((t) => t.id);
    if (ids.length === 0) return;
    socket.send({
      type: 'award_xp',
      token_ids: ids,
      xp_each: Math.max(1, Number(awardXpAmount) || 0),
      reason: awardXpReason.trim(),
    });
    awardXpReason = '';
  }

  async function handleUvttFileChange(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file || status !== 'connected') return;
    input.value = '';
    try {
      const text = await file.text();
      const raw = JSON.parse(text) as {
        resolution?: { pixels_per_grid?: number };
        image?: string;
        line_of_sight?: { x: number; y: number }[][];
        portals?: { bounds?: { x: number; y: number }[]; closed?: boolean }[];
      };
      const ppg = Math.max(20, Number(raw.resolution?.pixels_per_grid) || 70);
      const rawImg = raw.image ? `data:image/png;base64,${raw.image}` : '';
      if (!rawImg) {
        messages = [...messages, { sender: 'UVTT', text: 'El archivo UVTT no contiene imagen.', system: true }];
        return;
      }

      // Redimensionar si supera 2400px para mantener el paquete ligero por WebSocket
      const { dataUrl, scale } = await new Promise<{ dataUrl: string; scale: number }>((resolve) => {
        const img = new Image();
        img.onload = () => {
          const MAX = 2400;
          let w = img.width;
          let h = img.height;
          let s = 1;
          if (w > MAX || h > MAX) {
            s = Math.min(MAX / w, MAX / h);
            w = Math.round(w * s);
            h = Math.round(h * s);
          }
          const canvas = document.createElement('canvas');
          canvas.width = w;
          canvas.height = h;
          const ctx = canvas.getContext('2d');
          if (ctx) {
            ctx.drawImage(img, 0, 0, w, h);
            resolve({ dataUrl: canvas.toDataURL('image/webp', 0.88), scale: s });
          } else {
            resolve({ dataUrl: rawImg, scale: 1 });
          }
        };
        img.src = rawImg;
      });

      const gridPx = Math.round(ppg * scale);
      const wallsOut: Wall[] = [];
      for (const poly of raw.line_of_sight ?? []) {
        for (let i = 0; i < poly.length - 1; i++) {
          wallsOut.push({
            id: crypto.randomUUID(),
            x1: poly[i].x * ppg * scale,
            y1: poly[i].y * ppg * scale,
            x2: poly[i + 1].x * ppg * scale,
            y2: poly[i + 1].y * ppg * scale,
            kind: 'wall',
            open: false,
          });
        }
      }
      for (const p of raw.portals ?? []) {
        if (p.bounds && p.bounds.length >= 2) {
          wallsOut.push({
            id: crypto.randomUUID(),
            x1: p.bounds[0].x * ppg * scale,
            y1: p.bounds[0].y * ppg * scale,
            x2: p.bounds[1].x * ppg * scale,
            y2: p.bounds[1].y * ppg * scale,
            kind: 'door',
            open: p.closed === false,
          });
        }
      }

      socket.send({
        type: 'import_uvtt',
        map_url: dataUrl,
        grid: { size: gridPx, offset_x: 0, offset_y: 0, alpha: 0.45, map_cols: 0, map_rows: 0 },
        walls: wallsOut,
      });
      messages = [
        ...messages,
        {
          sender: 'UVTT',
          text: `🗺️ Mapa UVTT importado (${wallsOut.length} muros/puertas, rejilla ${gridPx}px).`,
          system: true,
        },
      ];
      openMenu = null;
    } catch {
      messages = [...messages, { sender: 'UVTT', text: 'No se pudo leer el archivo .dd2vtt/.uvtt.', system: true }];
    }
  }

  function handleChatNotice(sender: string, text: string) {
    if (status !== 'connected') return;
    socket.send({ type: 'chat', sender, text });
  }

  function handleCreateCharacterWizard(payload: {
    label: string;
    color: string;
    size: number;
    layer: TokenLayer;
    hp: number;
    max_hp: number;
    ac: number;
    vision_range: number;
    avatar: string | null;
    sheet: CharacterSheet;
  }) {
    if (status !== 'connected') return;
    const gs = Math.max(20, grid.size || 50);
    const halfSpan = (payload.size * gs) / 2;
    const base = spawnZone ?? viewportCenter;
    const sx = Math.round((base.x - grid.offset_x - halfSpan) / gs) * gs + halfSpan + grid.offset_x;
    const sy = Math.round((base.y - grid.offset_y - halfSpan) / gs) * gs + halfSpan + grid.offset_y;
    socket.send({
      type: 'add_token',
      ...payload,
      owner: isGm ? undefined : playerId ?? undefined,
      x: sx,
      y: sy,
    });
  }

  function handleRollFormula(formula: string, contextLabel: string) {
    if (status !== 'connected') return;
    socket.send({
      type: 'roll_dice',
      sender: contextLabel,
      formula,
      secret: secretRoll,
    });
  }

  function handleRollSheetInitiative(token: Token) {
    rollTokenInitiative(token);
  }

  function rollActionQuick(token: Token, act: SheetAction) {
    if (status !== 'connected') return;

    // Si es una habilidad con recarga que está agotada, solicitar tirada 1d6 autoritativa al servidor
    if (act.recharge && act.recharged === false) {
      socket.send({
        type: 'roll_recharge',
        token_id: token.id,
        action_id: act.id,
      });
      return;
    }

    if (act.attack_bonus !== 0 || !act.recharge) {
      const atkFormula =
        act.attack_bonus >= 0 ? `1d20+${act.attack_bonus}` : `1d20${act.attack_bonus}`;
      handleRollFormula(atkFormula, `${token.label} · ${act.name} (Ataque)`);
    }
    if (act.damage_formula.trim()) {
      handleRollFormula(act.damage_formula.trim(), `${token.label} · ${act.name} (Daño)`);
    }

    // Marcar como agotada si tiene mecánica de Recarga
    if (act.recharge) {
      const nextActions = token.sheet.actions.map((a) =>
        a.id === act.id ? { ...a, recharged: false } : a
      );
      socket.send({
        type: 'update_token',
        id: token.id,
        sheet: { ...token.sheet, actions: nextActions },
      });
    }
  }

  function rollMultiattack(token: Token) {
    if (status !== 'connected') return;
    const multiActs = (token.sheet?.actions ?? []).filter(
      (a) => (a.multiattack_reps ?? 0) > 0
    );
    if (multiActs.length === 0) return;

    socket.send({
      type: 'chat',
      sender: token.label,
      text: `⚡ Ejecuta Multiataque:`,
    });

    for (const act of multiActs) {
      const reps = act.multiattack_reps ?? 1;
      for (let i = 1; i <= reps; i++) {
        const suffix = reps > 1 ? ` #${i}` : '';
        const atkFormula =
          act.attack_bonus >= 0 ? `1d20+${act.attack_bonus}` : `1d20${act.attack_bonus}`;
        handleRollFormula(atkFormula, `${token.label} · ${act.name}${suffix} (Ataque)`);
        if (act.damage_formula.trim()) {
          handleRollFormula(
            act.damage_formula.trim(),
            `${token.label} · ${act.name}${suffix} (Daño)`
          );
        }
      }
    }
  }

  function handleSaveMonster(monster: MonsterTemplate) {
    if (status !== 'connected') return;
    socket.send({ type: 'save_monster', monster });
  }

  function handleDeleteMonster(id: string) {
    if (status !== 'connected') return;
    socket.send({ type: 'delete_monster', id });
  }

  function handleSpawnEncounter(opts: {
    entries: SpawnEntry[];
    roll_hp: boolean;
    patrol_initiative: boolean;
    layer: TokenLayer;
  }) {
    if (status !== 'connected') return;
    socket.send({
      type: 'spawn_encounter',
      ...opts,
      origin_x: 150,
      origin_y: 150,
    });
  }

  function handleNextTurn() {
    if (status !== 'connected') return;
    socket.send({ type: 'next_turn' });
  }

  function handleResetCombat() {
    if (status !== 'connected') return;
    socket.send({ type: 'reset_combat' });
  }

  function handleToggleFog() {
    if (status !== 'connected') return;
    socket.send({
      type: 'set_fog',
      enabled: !fogEnabled,
      explorer_mode: fogExplorer,
    });
  }

  function handleToggleFogExplorer() {
    if (status !== 'connected') return;
    socket.send({
      type: 'set_fog',
      enabled: fogEnabled,
      explorer_mode: !fogExplorer,
    });
  }

  function handleRevealFog(x: number, y: number, r: number) {
    if (status !== 'connected') return;
    socket.send({ type: 'reveal_fog', x, y, r });
  }

  function handleRevealAroundTokens() {
    if (status !== 'connected') return;
    for (const t of visibleTokens) {
      socket.send({ type: 'reveal_fog', x: t.x, y: t.y, r: 175 });
    }
    openMenu = null;
  }

  function handleResetFog() {
    if (status !== 'connected') return;
    socket.send({ type: 'reset_fog' });
    openMenu = null;
  }

  function handleResetFogMemory() {
    if (status !== 'connected') return;
    socket.send({ type: 'reset_fog_memory', scene_id: activeSceneId });
    openMenu = null;
  }

  function handleGridUpdate(partial: Partial<GridConfig>) {
    const next = { ...grid, ...partial };
    grid = next;
    if (status === 'connected') {
      socket.send({ type: 'set_grid', grid: next });
    }
  }

  const AVAILABLE_CONDITIONS = [
    'Concentración',
    'Envenenado',
    'Derribado',
    'Invisible',
    'Aturdido',
    'Fuego',
  ];

  function toggleTokenCondition(token: Token, condition: string) {
    if (status !== 'connected') return;
    const current = token.conditions ?? [];
    const next = current.includes(condition)
      ? current.filter((c) => c !== condition)
      : [...current, condition];
    socket.send({ type: 'update_token', id: token.id, conditions: next });
  }

  function updateSelectedAura(radius: number, color?: string) {
    if (status !== 'connected' || !selectedToken) return;
    socket.send({
      type: 'update_token',
      id: selectedToken.id,
      aura_radius: radius,
      aura_color: color ?? selectedToken.aura_color,
    });
  }

  function handleCreateScene() {
    if (status !== 'connected') return;
    const name = newSceneName.trim() || `Escena ${scenes.length + 1}`;
    socket.send({ type: 'create_scene', name });
    newSceneName = '';
    openMenu = null;
  }

  function handleSwitchScene(sceneId: string) {
    if (status !== 'connected' || sceneId === activeSceneId) return;
    socket.send({ type: 'switch_scene', scene_id: sceneId });
    openMenu = null;
  }

  function handleDeleteScene(sceneId: string) {
    if (status !== 'connected' || scenes.length <= 1) return;
    socket.send({ type: 'delete_scene', scene_id: sceneId });
  }

  function handleCloneScene() {
    if (status !== 'connected') return;
    const currName = scenes.find((s) => s.id === activeSceneId)?.name ?? 'Escena';
    const name = cloneSceneName.trim() || `${currName} (Copia)`;
    socket.send({ type: 'clone_scene', name });
    cloneSceneName = '';
    openMenu = null;
  }

  function handleSetSpawnZone(x: number, y: number) {
    if (status !== 'connected' || !effectiveIsGm) return;
    socket.send({ type: 'set_spawn_zone', spawn_zone: { x, y } });
    tool = 'select';
    messages = [
      ...messages,
      { sender: 'Escena', text: '📍 Zona de reaparición actualizada para esta escena.', system: true },
    ];
  }

  function handleClearSpawnZone() {
    if (status !== 'connected' || !effectiveIsGm) return;
    socket.send({ type: 'set_spawn_zone', spawn_zone: null });
    openMenu = null;
  }

  function handleToggleCameraLock() {
    if (status !== 'connected' || !isGm) return;
    socket.send({ type: 'set_camera_lock', locked: !cameraLocked });
  }

  async function handleInviteLink() {
    openMenu = null;
    if (typeof window === 'undefined') return;
    const tok = sessionToken || loadRoomSessionToken(roomId);
    if (status !== 'connected' || !isGm || !tok) {
      messages = [
        ...messages,
        {
          sender: 'Invitación',
          text: 'Solo un DM autenticado en la sala puede generar enlaces de invitación.',
          system: true,
        },
      ];
      return;
    }
    try {
      const res = await fetch(`${getApiBase()}/api/rooms/${encodeURIComponent(roomId)}/invites`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Authorization: `Bearer ${tok}`,
        },
        body: JSON.stringify({ max_uses: 5, ttl_secs: 3600 }),
      });
      if (!res.ok) {
        throw new Error('No se pudo crear la invitación');
      }
      const created = (await res.json()) as CreateInviteResponse;
      const url = `${window.location.origin}${window.location.pathname}?room=${encodeURIComponent(roomId)}&invite=${encodeURIComponent(created.invite_code)}`;
      try {
        await navigator.clipboard.writeText(url);
        messages = [
          ...messages,
          {
            sender: 'Sala',
            text: `🔗 Invitación (máx. ${created.invite.max_uses} usos, 1 h) copiada: ${url}`,
            system: true,
          },
        ];
      } catch {
        messages = [
          ...messages,
          { sender: 'Sala', text: `🔗 Comparte este enlace de invitación: ${url}`, system: true },
        ];
      }
    } catch (err) {
      messages = [
        ...messages,
        {
          sender: 'Invitación',
          text: err instanceof Error ? err.message : 'Error generando enlace de invitación.',
          system: true,
        },
      ];
    }
  }

  function handleToggleFullscreen() {
    openMenu = null;
    if (typeof document === 'undefined') return;
    if (!document.fullscreenElement) {
      document.documentElement.requestFullscreen?.().catch(() => {});
    } else {
      document.exitFullscreen?.().catch(() => {});
    }
  }

  function handleGroupHpAdjust(tokenIds: string[], delta: number) {
    if (status !== 'connected' || tokenIds.length === 0 || delta === 0) return;
    socket.send({ type: 'group_hp_adjust', token_ids: tokenIds, delta });
  }

  function handleGroupRest(kind: 'short' | 'long', tokenIds: string[]) {
    if (status !== 'connected') return;
    socket.send({ type: 'group_rest', kind, token_ids: tokenIds });
  }

  function handleAwardXpIds(tokenIds: string[], xpEach: number, reason: string) {
    if (status !== 'connected' || tokenIds.length === 0 || xpEach <= 0) return;
    socket.send({ type: 'award_xp', token_ids: tokenIds, xp_each: xpEach, reason });
  }

  function handleSelectSingleToken(id: string | null) {
    selectedTokenId = id;
    if (id === null) {
      selectedTokenIds = [];
    } else if (!selectedTokenIds.includes(id)) {
      selectedTokenIds = [id];
    }
  }

  function handleDeleteSelected() {
    if (status !== 'connected') return;
    const deletableIds = getDeletableTokenIds(selectedTokenIds, selectedTokenId, tokens, {
      effectiveIsGm,
      userName,
      playerId,
      layersState,
    });
    if (deletableIds.length === 0) return;
    for (const id of deletableIds) {
      socket.send({ type: 'remove_token', id });
    }
    const removedSet = new Set(deletableIds);
    selectedTokenIds = selectedTokenIds.filter((id) => !removedSet.has(id));
    selectedTokenId =
      selectedTokenId && !removedSet.has(selectedTokenId)
        ? selectedTokenId
        : (selectedTokenIds[0] ?? null);
    openMenu = null;
  }

  function loadImageSize(url: string): Promise<{ w: number; h: number } | null> {
    const safeUrl = sanitizeMediaUrl(url);
    if (!safeUrl) return Promise.resolve(null);
    return new Promise((resolve) => {
      const img = new Image();
      img.referrerPolicy = 'no-referrer';
      if (!safeUrl.startsWith('data:')) {
        img.crossOrigin = 'anonymous';
      }
      img.onload = () => {
        resolve({
          w: img.naturalWidth || img.width || 1,
          h: img.naturalHeight || img.height || 1,
        });
      };
      img.onerror = () => resolve(null);
      img.src = safeUrl;
    });
  }

  async function handleSetMapUrl() {
    if (status !== 'connected') return;
    const raw = mapInput.trim();
    if (!raw) {
      socket.send({ type: 'set_map', url: null });
      handleGridUpdate({ map_cols: 0, map_rows: 0 });
      openMenu = null;
      return;
    }
    const url = sanitizeMediaUrl(raw);
    if (!url) {
      messages = [
        ...messages,
        {
          sender: 'Seguridad',
          text: 'URL de mapa rechazada. Usa https://, http://, ruta relativa o imagen raster data: (PNG/JPEG/WebP/GIF).',
          system: true,
        },
      ];
      openMenu = null;
      return;
    }
    const dims = await loadImageSize(url);
    if (!dims) {
      socket.send({ type: 'set_map', url });
      handleGridUpdate({ map_cols: 0, map_rows: 0 });
      openMenu = null;
      return;
    }
    mapSizeDialog = { url, w: dims.w, h: dims.h, isNew: true };
    openMenu = null;
  }

  function handleClearMap() {
    if (status !== 'connected') return;
    mapInput = '';
    socket.send({ type: 'set_map', url: null });
    handleGridUpdate({ map_cols: 0, map_rows: 0 });
    openMenu = null;
  }

  function handleMapFileChange(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file || status !== 'connected') {
      input.value = '';
      return;
    }

    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== 'string') return;
      const img = new Image();
      img.onload = () => {
        const MAX_DIM = 2048;
        let { width, height } = img;
        if (width > MAX_DIM || height > MAX_DIM) {
          const ratio = Math.min(MAX_DIM / width, MAX_DIM / height);
          width = Math.round(width * ratio);
          height = Math.round(height * ratio);
        }
        const canvas = document.createElement('canvas');
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext('2d');
        if (ctx) {
          ctx.drawImage(img, 0, 0, width, height);
          const compressed = canvas.toDataURL('image/webp', 0.85);
          mapSizeDialog = { url: compressed, w: width, h: height, isNew: true };
          openMenu = null;
        }
      };
      img.src = reader.result;
    };
    reader.readAsDataURL(file);
    input.value = '';
  }

  async function handleOpenCurrentMapSize() {
    if (status !== 'connected' || !mapUrl) return;
    const targetUrl = mapUrl;
    openMenu = null;
    const dims = await loadImageSize(targetUrl);
    if (!dims) {
      messages = [
        ...messages,
        { sender: 'Sistema', text: 'No se pudo leer el tamaño de la imagen del mapa actual.', system: true },
      ];
      return;
    }
    mapSizeDialog = { url: targetUrl, w: dims.w, h: dims.h, isNew: false };
  }

  function handleConfirmMapSize(cols: number, rows: number) {
    if (!mapSizeDialog || status !== 'connected') {
      mapSizeDialog = null;
      return;
    }
    const { url, isNew } = mapSizeDialog;
    if (isNew) {
      socket.send({ type: 'set_map', url });
    }
    handleGridUpdate({ map_cols: cols, map_rows: rows, offset_x: 0, offset_y: 0 });
    mapSizeDialog = null;
  }

  function handleMapError(errorMsg: string) {
    messages = [...messages, { sender: 'Sistema', text: errorMsg, system: true }];
  }

  function clampOpenDropdown() {
    if (!topbarEl || !openMenu) return;
    const panel = topbarEl.querySelector('.dropdown-panel') as HTMLElement | null;
    if (!panel) return;
    panel.style.transform = '';
    const rect = panel.getBoundingClientRect();
    const pad = 8;
    if (rect.right > window.innerWidth - pad) {
      const shift = window.innerWidth - pad - rect.right;
      panel.style.transform = `translateX(${shift}px)`;
    } else if (rect.left < pad) {
      const shift = pad - rect.left;
      panel.style.transform = `translateX(${shift}px)`;
    }
  }

  $effect(() => {
    if (!openMenu) return;
    const raf = requestAnimationFrame(() => clampOpenDropdown());
    window.addEventListener('resize', clampOpenDropdown);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('resize', clampOpenDropdown);
    };
  });

  function handleWindowPointerDown(e: PointerEvent) {
    if (openMenu && topbarEl && !topbarEl.contains(e.target as Node)) {
      openMenu = null;
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (isEditableElement(document.activeElement as HTMLElement | null)) return;
    if (e.key === 'Escape') {
      board2dRef?.cancelActiveInteraction();
      if (openMenu && topbarEl) {
        const openTrigger = topbarEl.querySelector('.menu-trigger.open') as HTMLElement | null;
        openMenu = null;
        requestAnimationFrame(() => openTrigger?.focus());
      } else {
        openMenu = null;
      }
      pendingTextPos = null;
      pendingPinPos = null;
      activePinPopup = null;
      if (tool !== 'select') {
        tool = 'select';
      }
      if (selectedTokenId !== null || selectedTokenIds.length > 0) {
        selectedTokenId = null;
        selectedTokenIds = [];
      }
      return;
    }
    if (
      shouldHandleDeleteShortcut(
        e.key,
        document.activeElement as HTMLElement | null,
        Boolean(selectedTokenId || selectedTokenIds.length > 0)
      )
    ) {
      e.preventDefault();
      handleDeleteSelected();
    } else if ((e.key === 'q' || e.key === 'Q') && selectedTokenId) {
      rotateSelectedToken(-45);
    } else if ((e.key === 'e' || e.key === 'E') && selectedTokenId) {
      rotateSelectedToken(45);
    }
  }

  function formatFate(val: number): string {
    if (val > 0) return '+';
    if (val < 0) return '-';
    return '0';
  }

  onDestroy(() => {
    audioEngine.dispose();
    socket.disconnect();
  });
</script>

<svelte:window
  onkeydown={handleKeyDown}
  onpointerdown={(e) => {
    audioEngine.unlock();
    handleWindowPointerDown(e);
  }}
/>

<div class="layout" class:light-theme={lightTheme}>
  {#if activeView === 'hub'}
    <CampaignHub
      {campaign}
      {roomId}
      {userName}
      {gmSecret}
      {inviteCode}
      {authError}
      hasSavedSession={Boolean(sessionToken)}
      {createdHostCredentialBanner}
      {isGm}
      {status}
      {tokens}
      {scenes}
      {activeSceneId}
      bestiaryCount={bestiary.length}
      handoutsCount={handouts.length}
      propsCount={props.length}
      {roomUsers}
      {lightTheme}
      {messages}
      {round}
      {activeTurnId}
      onUpdateUserName={(v) => (userName = v)}
      onUpdateRoomId={handleRoomIdChange}
      onUpdateGmSecret={(v) => (gmSecret = v)}
      onUpdateInviteCode={(v) => (inviteCode = v)}
      onDismissHostBanner={() => (createdHostCredentialBanner = null)}
      onConnect={handleConnect}
      onDisconnect={handleDisconnect}
      onLogout={handleLogout}
      onEnterBoard={handleEnterBoard}
      onSelectCampaign={handleSelectCampaign}
      onCampaignCreated={handleCampaignCreated}
      onSelectScene={handleSwitchScene}
      onOpenSheet={(tokenId) => (openSheetTokenId = tokenId)}
      onOpenCreator={() => (showCharCreator = true)}
      onOpenBestiary={() => (showBestiary = true)}
      onOpenJournal={() => (showJournal = true)}
      onOpenCompendium={() => (showCompendium = true)}
      onOpenLoot={() => (showLoot = true)}
      onOpenAssets={() => (showAssetsProps = true)}
      onOpenCampaigns={() => (showCampaigns = true)}
      onOpenJukebox={() => {
        audioEngine.unlock();
        showJukebox = true;
      }}
      onOpenHelp={() => (showHelp = true)}
      onToggleTheme={() => (lightTheme = !lightTheme)}
      onSendChat={(text) => {
        if (status === 'connected') socket.send({ type: 'chat', sender: userName.trim(), text });
      }}
      onRollFormula={(formula) => handleQuickRoll(formula)}
      onNextTurn={handleNextTurn}
      onResetCombat={handleResetCombat}
      onAdjustHp={(tid, delta) => handleGroupHpAdjust([tid], delta)}
      onSavePrivateNotes={(notes) =>
        handleUpdateCampaign(campaign.name, campaign.description, undefined, notes, campaign.allow_guest)}
    />
  {:else}
  <header class="topbar" bind:this={topbarEl}>
    <div class="nav-left">
      <button
        type="button"
        class="menu-trigger btn-back-hub"
        onclick={() => {
          openMenu = null;
          activeView = 'hub';
        }}
        title="Volver al Centro de Campaña"
        aria-label="Volver al Centro de Campaña"
      >
        <span>←</span><span class="back-label"> Campaña</span>
      </button>
      <div class="brand">
        <span
          class="dot"
          class:online={status === 'connected'}
          class:connecting={status === 'connecting'}
          title={status === 'connected' ? 'Conectado' : status === 'connecting' ? 'Conectando...' : 'Desconectado'}
        ></span>
        <strong title={campaign.name || 'Tablero VTT'}>{campaign.name || 'Tablero VTT'}</strong>
        {#if isGm}
          <span class="gm-badge" title="Director de Juego">DM</span>
        {/if}
        {#if latencyMs !== null}
          <span class="ping" title="Latencia">{latencyMs} ms</span>
        {/if}
      </div>
    </div>

    <div class="nav-center">
      <nav class="menu-bar" aria-label="Herramientas del tablero">
        <!-- Menú: Herramientas -->
        <div class="dropdown">
          <button
            type="button"
            class="menu-trigger"
            class:open={openMenu === 'tools'}
            class:active-tool={tool !== 'select'}
            aria-haspopup="true"
            aria-expanded={openMenu === 'tools'}
            title="Herramientas: selección, medición, áreas, dibujo y pines"
            onclick={() => toggleMenu('tools')}
          >
            🛠 <span class="menu-label">{toolLabels[tool]}</span> <span class="caret">▾</span>
          </button>
          {#if openMenu === 'tools'}
            <div class="dropdown-panel form-panel">
              <div class="menu-section">
                <div class="panel-label">Selección</div>
                <div class="tool-grid">
                  <button
                    type="button"
                    class="tool-tile"
                    class:selected={tool === 'select'}
                    onclick={() => selectTool('select')}
                  >
                    <span class="tool-ico">🖐️</span>
                    <span>Mover</span>
                  </button>
                  <button
                    type="button"
                    class="tool-tile"
                    class:selected={tool === 'ping'}
                    onclick={() => selectTool('ping')}
                    title="Alt+Clic en el mapa"
                  >
                    <span class="tool-ico">📡</span>
                    <span>Ping</span>
                  </button>
                  <button
                    type="button"
                    class="tool-tile"
                    class:selected={tool === 'pin'}
                    onclick={() => selectTool('pin')}
                  >
                    <span class="tool-ico">📍</span>
                    <span>Pin</span>
                  </button>
                </div>
              </div>

              <div class="panel-sep"></div>

              <div class="menu-section">
                <div class="panel-label">Medir y áreas</div>
                <div class="tool-grid">
                  <button
                    type="button"
                    class="tool-tile"
                    class:selected={tool === 'ruler'}
                    onclick={() => selectTool('ruler')}
                  >
                    <span class="tool-ico">📏</span>
                    <span>Regla</span>
                  </button>
                  <button
                    type="button"
                    class="tool-tile"
                    class:selected={tool === 'circle'}
                    onclick={() => selectTool('circle')}
                  >
                    <span class="tool-ico">⭕</span>
                    <span>Círculo</span>
                  </button>
                  <button
                    type="button"
                    class="tool-tile"
                    class:selected={tool === 'cone'}
                    onclick={() => selectTool('cone')}
                  >
                    <span class="tool-ico">🔺</span>
                    <span>Cono</span>
                  </button>
                  <button
                    type="button"
                    class="tool-tile"
                    class:selected={tool === 'cube'}
                    onclick={() => selectTool('cube')}
                  >
                    <span class="tool-ico">🟦</span>
                    <span>Cubo</span>
                  </button>
                  <button
                    type="button"
                    class="tool-tile"
                    class:selected={tool === 'line_aoe'}
                    onclick={() => selectTool('line_aoe')}
                  >
                    <span class="tool-ico">➖</span>
                    <span>Línea</span>
                  </button>
                </div>
                <label class="checkbox-field pad-inline">
                  <input type="checkbox" bind:checked={pinTemplates} />
                  <span>📌 Fijar plantilla al soltar</span>
                </label>
                {#if templates.length > 0}
                  <button class="btn danger-outline full" onclick={handleClearTemplates}>
                    Quitar plantillas ({templates.length})
                  </button>
                {/if}
              </div>

              <div class="panel-sep"></div>

              <div class="menu-section">
                <div class="panel-label">Dibujo</div>
                <div class="tool-grid">
                  <button
                    type="button"
                    class="tool-tile"
                    class:selected={tool === 'draw_free'}
                    onclick={() => selectTool('draw_free')}
                  >
                    <span class="tool-ico">✏️</span>
                    <span>Pincel</span>
                  </button>
                  <button
                    type="button"
                    class="tool-tile"
                    class:selected={tool === 'draw_text'}
                    onclick={() => selectTool('draw_text')}
                  >
                    <span class="tool-ico">🔤</span>
                    <span>Texto</span>
                  </button>
                </div>
                <div class="draw-opts-row">
                  <input type="color" class="color-picker" bind:value={drawColor} title="Color de trazo/texto" />
                  {#if isGm}
                    <select bind:value={drawLayer}>
                      <option value="tokens">Visible</option>
                      <option value="gm">Nota DM</option>
                    </select>
                  {/if}
                </div>
                {#if drawings.length > 0}
                  <button class="btn danger-outline full" onclick={handleClearDrawings}>
                    Borrar dibujos ({drawings.length})
                  </button>
                {/if}
              </div>
            </div>
          {/if}
        </div>

        <!-- Menú: Capas (7 capas estilo Nivel20) -->
        <div class="dropdown">
          <button
            type="button"
            class="menu-trigger"
            class:open={openMenu === 'layers'}
            class:active-tool={activeLayerConfig.hidden || activeLayerConfig.locked || activeLayer === 'gm'}
            aria-haspopup="true"
            aria-expanded={openMenu === 'layers'}
            onclick={() => toggleMenu('layers')}
            title="Capa activa, ocultar o bloquear capas"
          >
            {activeLayerMeta.icon} <span class="menu-label">{activeLayerMeta.label}</span> <span class="caret">▾</span>
          </button>
          {#if openMenu === 'layers'}
            <div class="dropdown-panel layers-panel">
              <div class="panel-label">Capa activa</div>
              {#each LAYER_MENU_ORDER.filter((l) => l.id !== 'gm' || effectiveIsGm) as l (l.id)}
                {@const cfg = layersState[l.id] ?? { hidden: false, locked: false }}
                <div class="layer-item-row" class:active={activeLayer === l.id}>
                  <button
                    type="button"
                    class="layer-pick-btn"
                    onclick={() => selectActiveLayer(l.id)}
                  >
                    <span>{l.icon}</span>
                    <span>{l.label}</span>
                    {#if activeLayer === l.id}<small class="active-mark">✓</small>{/if}
                  </button>
                  {#if effectiveIsGm && l.id !== 'gm'}
                    <button
                      type="button"
                      class="layer-flag-btn"
                      class:flagged={cfg.hidden}
                      onclick={() => toggleLayerFlag(l.id, 'hidden')}
                      title={cfg.hidden ? 'Mostrar capa' : 'Ocultar capa'}
                    >
                      {cfg.hidden ? '🚫' : '👁️'}
                    </button>
                    <button
                      type="button"
                      class="layer-flag-btn"
                      class:flagged={cfg.locked}
                      onclick={() => toggleLayerFlag(l.id, 'locked')}
                      title={cfg.locked ? 'Desbloquear capa' : 'Bloquear capa'}
                    >
                      {cfg.locked ? '🔒' : '🔓'}
                    </button>
                  {/if}
                </div>
              {/each}
              {#if effectiveIsGm && activeLayer !== 'gm'}
                <div class="panel-sep"></div>
                <button
                  type="button"
                  class="dropdown-item"
                  onclick={() => toggleLayerFlag(activeLayer, 'hidden')}
                >
                  {activeLayerConfig.hidden ? '👁️ Mostrar capa activa' : '🚫 Ocultar capa activa'}
                </button>
                <button
                  type="button"
                  class="dropdown-item"
                  onclick={() => toggleLayerFlag(activeLayer, 'locked')}
                >
                  {activeLayerConfig.locked ? '🔓 Desbloquear capa activa' : '🔒 Bloquear capa activa'}
                </button>
              {/if}
            </div>
          {/if}
        </div>

        <!-- Menú: Mapa -->
        <div class="dropdown">
          <button
            type="button"
            class="menu-trigger"
            class:open={openMenu === 'map'}
            aria-haspopup="true"
            aria-expanded={openMenu === 'map'}
            title="Mapa: carga, rejilla y escenografía"
            onclick={() => toggleMenu('map')}
          >
            🗺️ <span class="menu-label">Mapa</span> <span class="caret">▾</span>
          </button>
          {#if openMenu === 'map'}
            <div class="dropdown-panel form-panel">
              <div class="menu-section">
                <div class="panel-label">Imagen del mapa</div>
                <input
                  type="file"
                  accept="image/*"
                  class="hidden-file"
                  bind:this={fileInputEl}
                  onchange={handleMapFileChange}
                />
                <button
                  class="btn primary full"
                  onclick={() => fileInputEl?.click()}
                  disabled={status !== 'connected'}
                >
                  Subir desde carpeta...
                </button>

                <div class="field">
                  <span>Desde URL</span>
                  <div class="url-row">
                    <input
                      type="text"
                      placeholder="https://..."
                      bind:value={mapInput}
                      disabled={status !== 'connected'}
                    />
                    <button
                      class="btn secondary small"
                      onclick={handleSetMapUrl}
                      disabled={status !== 'connected'}
                    >
                      Cargar
                    </button>
                  </div>
                </div>

                <input
                  type="file"
                  accept=".dd2vtt,.uvtt,application/json"
                  class="hidden-file"
                  bind:this={uvttFileInputEl}
                  onchange={handleUvttFileChange}
                />
                <button
                  class="btn secondary full"
                  onclick={() => uvttFileInputEl?.click()}
                  disabled={status !== 'connected'}
                  title="Importar imagen, rejilla y muros/puertas desde Dungeondraft / Universal VTT"
                >
                  🗺️ Importar UVTT (.dd2vtt)
                </button>

                <button
                  class="btn secondary full"
                  onclick={handleOpenCurrentMapSize}
                  disabled={status !== 'connected' || !mapUrl}
                >
                  📐 Ajustar casillas del mapa…
                </button>

                {#if mapUrl}
                  <button class="btn danger-outline full" onclick={handleClearMap}>
                    Quitar mapa actual
                  </button>
                {/if}

                <div class="map-dims-info">
                  {#if (grid.map_cols ?? 0) > 0 && (grid.map_rows ?? 0) > 0}
                    Mapa: {grid.map_cols}×{grid.map_rows} casillas
                  {:else}
                    Mapa: tamaño original
                  {/if}
                </div>
              </div>

              <div class="panel-sep"></div>

              <div class="menu-section">
                <div class="panel-label">Rejilla</div>
                <div class="field">
                  <span>Tamaño de casilla ({grid.size}px)</span>
                  <div class="range-row">
                    <input
                      type="range"
                      min="20"
                      max="150"
                      value={grid.size}
                      onchange={(e) =>
                        handleGridUpdate({ size: Number((e.currentTarget as HTMLInputElement).value) || 50 })}
                    />
                    <input
                      type="number"
                      min="20"
                      max="150"
                      value={grid.size}
                      onchange={(e) =>
                        handleGridUpdate({ size: Number((e.currentTarget as HTMLInputElement).value) || 50 })}
                    />
                  </div>
                </div>
                <div class="field">
                  <span>Opacidad ({Math.round(grid.alpha * 100)}%)</span>
                  <input
                    type="range"
                    min="0"
                    max="1"
                    step="0.05"
                    value={grid.alpha}
                    onchange={(e) =>
                      handleGridUpdate({ alpha: Number((e.currentTarget as HTMLInputElement).value) })}
                  />
                </div>
                <div class="field-row">
                  <label class="field half">
                    <span>Offset X</span>
                    <input
                      type="number"
                      value={grid.offset_x}
                      onchange={(e) =>
                        handleGridUpdate({
                          offset_x: Number((e.currentTarget as HTMLInputElement).value) || 0,
                        })}
                    />
                  </label>
                  <label class="field half">
                    <span>Offset Y</span>
                    <input
                      type="number"
                      value={grid.offset_y}
                      onchange={(e) =>
                        handleGridUpdate({
                          offset_y: Number((e.currentTarget as HTMLInputElement).value) || 0,
                        })}
                    />
                  </label>
                </div>
                <label class="field">
                  <span>Cálculo de distancia</span>
                  <select
                    value={grid.diagonal_rule ?? 'free'}
                    onchange={(e) =>
                      handleGridUpdate({
                        diagonal_rule: (e.currentTarget as HTMLSelectElement).value as DiagonalRule,
                      })}
                  >
                    <option value="free">Diagonal libre (1:1)</option>
                    <option value="dnd5e">Diagonal alterna (5/10/5)</option>
                    <option value="euclidean">Distancia real</option>
                    <option value="manhattan">Sin diagonales</option>
                  </select>
                </label>
                <label class="field">
                  <span>Magnetismo de rejilla</span>
                  <select
                    value={grid.snap_mode ?? 'center'}
                    onchange={(e) =>
                      handleGridUpdate({
                        snap_mode: (e.currentTarget as HTMLSelectElement).value as SnapMode,
                      })}
                  >
                    <option value="center">Centro de casilla</option>
                    <option value="corners">Centros y vértices</option>
                    <option value="free">Libre (sin imán)</option>
                  </select>
                </label>
              </div>

              <div class="panel-sep"></div>

              <div class="menu-section">
                <div class="panel-label">Escenografía</div>
                <button
                  class="dropdown-item"
                  onclick={() => {
                    openMenu = null;
                    showAssetsProps = true;
                  }}
                  disabled={status !== 'connected'}
                >
                  🌲 Escenografía y Galería ({props.length})
                </button>
                <button
                  class="dropdown-item"
                  onclick={() => {
                    openMenu = null;
                    showSceneryGallery = true;
                  }}
                  disabled={status !== 'connected'}
                >
                  🏛️ Galería de Escenografía 3D (78)
                </button>
              </div>
            </div>
          {/if}
        </div>

        <!-- Menú: Visión (Niebla, Muros, Luz y Clima) -->
        <div class="dropdown">
          <button
            type="button"
            class="menu-trigger"
            class:open={openMenu === 'vision'}
            class:active-tool={fogEnabled}
            aria-haspopup="true"
            aria-expanded={openMenu === 'vision'}
            title="Visión: niebla de guerra, muros, iluminación y clima"
            onclick={() => toggleMenu('vision')}
          >
            👁️ <span class="menu-label">Visión</span> <span class="caret">▾</span>
          </button>
          {#if openMenu === 'vision'}
            <div class="dropdown-panel form-panel">
              <div class="menu-section">
                <div class="panel-label">Niebla de Guerra</div>
                <label class="checkbox-field">
                  <input
                    type="checkbox"
                    checked={fogEnabled}
                    onchange={handleToggleFog}
                    disabled={status !== 'connected'}
                  />
                  <span>Activar niebla en sala</span>
                </label>
                <label class="checkbox-field">
                  <input
                    type="checkbox"
                    checked={fogExplorer}
                    onchange={handleToggleFogExplorer}
                    disabled={status !== 'connected' || !fogEnabled}
                  />
                  <span>Memoria de exploración</span>
                </label>

                <button
                  class="btn secondary full"
                  onclick={() => selectTool('fog_reveal')}
                  disabled={status !== 'connected' || !fogEnabled}
                >
                  Pincel revelador (arrastrar)
                </button>
                <button
                  class="btn primary full"
                  onclick={handleRevealAroundTokens}
                  disabled={status !== 'connected' || !fogEnabled}
                >
                  Revelar alrededor de tokens
                </button>
                <button
                  class="btn danger-outline full"
                  onclick={handleResetFog}
                  disabled={status !== 'connected' || !fogEnabled}
                >
                  Cubrir todo de nuevo
                </button>
                <button
                  class="btn secondary full"
                  onclick={handleResetFogMemory}
                  disabled={status !== 'connected' || !fogEnabled || !fogExplorer}
                >
                  Limpiar memoria explorada
                </button>
              </div>

              {#if effectiveIsGm}
                <div class="panel-sep"></div>

                <div class="menu-section">
                  <div class="panel-label">Muros, Puertas y Ventanas ({walls.length})</div>
                  <button
                    class="btn secondary full"
                    onclick={() => selectTool('wall')}
                    disabled={status !== 'connected'}
                  >
                    Dibujar muro sólido
                  </button>
                  <button
                    class="btn secondary full"
                    onclick={() => selectTool('door')}
                    disabled={status !== 'connected'}
                  >
                    🚪 Dibujar puerta interactiva
                  </button>
                  <button
                    class="btn secondary full"
                    onclick={() => selectTool('secret_door')}
                    disabled={status !== 'connected'}
                  >
                    🕵️ Dibujar puerta secreta
                  </button>
                  <button
                    class="btn secondary full"
                    onclick={() => selectTool('window')}
                    disabled={status !== 'connected'}
                  >
                    🪟 Dibujar ventana (pasa luz)
                  </button>
                  {#if walls.some((w) => (w.kind ?? 'wall') === 'door')}
                    <div class="door-admin-list" style="display:flex;flex-direction:column;gap:4px;margin-top:6px;">
                      {#each walls.filter((w) => (w.kind ?? 'wall') === 'door') as d, idx (d.id)}
                        <div style="display:flex;flex-direction:column;gap:4px;font-size:12px;padding:4px 6px;border-radius:6px;background:rgba(15,23,42,0.45);border:1px solid {selectedWallId === d.id ? '#facc15' : 'transparent'};">
                          <div style="display:flex;align-items:center;justify-content:space-between;gap:4px;">
                            <button
                              type="button"
                              class="btn secondary"
                              style="padding:2px 6px;font-size:11px;"
                              title="Seleccionar puerta en tablero y editar ubicación"
                              onclick={() => selectWallForEdit(selectedWallId === d.id ? null : d.id)}
                            >
                              {d.secret ? (d.revealed ? '👁️' : '🕵️') : d.locked ? '🔒' : d.open ? '🔓' : '🚪'}
                              #{idx + 1}
                            </button>
                            <div style="display:flex;gap:3px;flex-wrap:wrap;">
                              <button
                                class="btn secondary"
                                style="padding:2px 6px;font-size:11px;"
                                title={d.open ? 'Cerrar' : 'Abrir'}
                                onclick={() => handleToggleDoor(d.id)}
                                disabled={status !== 'connected'}
                              >
                                {d.open ? 'Cerrar' : 'Abrir'}
                              </button>
                              <button
                                class="btn secondary"
                                style="padding:2px 6px;font-size:11px;"
                                title={d.locked ? 'Desbloquear' : 'Bloquear'}
                                onclick={() =>
                                  handleUpdateWall(d.id, {
                                    locked: !d.locked,
                                    ...(!d.locked ? { open: false } : {}),
                                  })}
                                disabled={status !== 'connected'}
                              >
                                {d.locked ? '🔓' : '🔒'}
                              </button>
                              {#if d.secret}
                                <button
                                  class="btn secondary"
                                  style="padding:2px 6px;font-size:11px;"
                                  title={d.revealed ? 'Ocultar de jugadores' : 'Revelar a jugadores'}
                                  onclick={() =>
                                    handleUpdateWall(d.id, {
                                      revealed: !d.revealed,
                                      ...(d.revealed ? { open: false } : {}),
                                    })}
                                  disabled={status !== 'connected'}
                                >
                                  {d.revealed ? 'Ocultar' : 'Revelar'}
                                </button>
                              {/if}
                              <button
                                class="btn secondary"
                                style="padding:2px 6px;font-size:11px;"
                                title={d.secret ? 'Convertir en puerta normal' : 'Convertir en secreta'}
                                onclick={() =>
                                  handleUpdateWall(d.id, {
                                    secret: !d.secret,
                                    revealed: false,
                                    ...(!d.secret ? { open: false } : {}),
                                  })}
                                disabled={status !== 'connected'}
                              >
                                {d.secret ? 'Normal' : 'Secreta'}
                              </button>
                              <button
                                class="btn danger-outline"
                                style="padding:2px 6px;font-size:11px;"
                                title="Eliminar puerta"
                                onclick={() => handleRemoveWall(d.id)}
                                disabled={status !== 'connected'}
                              >
                                ✕
                              </button>
                            </div>
                          </div>
                          {#if selectedWallId === d.id && wallEditCoords}
                            <div style="display:grid;grid-template-columns:repeat(4,1fr) auto;gap:3px;align-items:center;">
                              <input type="number" aria-label="x1" bind:value={wallEditCoords.x1} style="width:100%;font-size:11px;padding:2px 4px;" />
                              <input type="number" aria-label="y1" bind:value={wallEditCoords.y1} style="width:100%;font-size:11px;padding:2px 4px;" />
                              <input type="number" aria-label="x2" bind:value={wallEditCoords.x2} style="width:100%;font-size:11px;padding:2px 4px;" />
                              <input type="number" aria-label="y2" bind:value={wallEditCoords.y2} style="width:100%;font-size:11px;padding:2px 4px;" />
                              <button
                                class="btn primary"
                                style="padding:2px 6px;font-size:11px;"
                                onclick={() => handleSaveWallGeometry(d.id)}
                                disabled={status !== 'connected'}
                              >
                                OK
                              </button>
                            </div>
                          {/if}
                        </div>
                      {/each}
                    </div>
                  {/if}
                  {#if walls.length > 0}
                    <button
                      class="btn danger-outline full"
                      onclick={handleClearWalls}
                      disabled={status !== 'connected'}
                    >
                      Borrar barreras ({walls.length})
                    </button>
                  {/if}
                </div>
              {/if}

              <div class="panel-sep"></div>

              <div class="menu-section">
                <div class="panel-label">Ambientación</div>
                <button
                  class="btn secondary full"
                  onclick={() => {
                    showAmbiencePanel = !showAmbiencePanel;
                    openMenu = null;
                  }}
                >
                  ☀️ Panel de ambientación
                </button>
              </div>
            </div>
          {/if}
        </div>

        <!-- Menú: Escenas -->
        <div class="dropdown">
          <button
            type="button"
            class="menu-trigger"
            class:open={openMenu === 'scenes'}
            aria-haspopup="true"
            aria-expanded={openMenu === 'scenes'}
            title="Escenas de la sala"
            onclick={() => toggleMenu('scenes')}
          >
            🎬 <span class="menu-label">Escenas</span> <span class="caret">▾</span>
          </button>
          {#if openMenu === 'scenes'}
            <div class="dropdown-panel form-panel">
              <div class="panel-label">Escenas de la sala</div>
              <div class="scene-list">
                {#each scenes as scene (scene.id)}
                  <div class="scene-row" class:active={scene.id === activeSceneId}>
                    <button
                      class="scene-select"
                      onclick={() => handleSwitchScene(scene.id)}
                      disabled={status !== 'connected'}
                    >
                      {scene.name}
                    </button>
                    {#if scenes.length > 1}
                      <button
                        class="scene-del"
                        onclick={() => handleDeleteScene(scene.id)}
                        title="Eliminar escena"
                      >
                        ✕
                      </button>
                    {/if}
                  </div>
                {/each}
              </div>
              <div class="panel-sep"></div>
              <div class="field">
                <span>Nueva escena</span>
                <input
                  type="text"
                  placeholder="Ej. Taberna, Mazmorra..."
                  bind:value={newSceneName}
                  disabled={status !== 'connected'}
                />
              </div>
              <button
                class="btn primary full"
                onclick={handleCreateScene}
                disabled={status !== 'connected'}
              >
                + Crear y cambiar
              </button>

              {#if effectiveIsGm}
                <div class="panel-sep"></div>
                <div class="field">
                  <span>Guardar escena actual como nueva</span>
                  <input
                    type="text"
                    placeholder="Nombre de la copia (opcional)"
                    bind:value={cloneSceneName}
                    disabled={status !== 'connected'}
                  />
                </div>
                <button
                  class="btn secondary full"
                  onclick={handleCloneScene}
                  disabled={status !== 'connected'}
                >
                  ➕ Guardar como nueva
                </button>
                <div class="panel-sep"></div>
                <button
                  class="dropdown-item"
                  class:selected={tool === 'spawn_zone'}
                  onclick={() => selectTool('spawn_zone')}
                  disabled={status !== 'connected'}
                >
                  📍 Marcar zona de reaparición
                </button>
                {#if spawnZone}
                  <button
                    class="btn danger-outline full"
                    onclick={handleClearSpawnZone}
                    disabled={status !== 'connected'}
                  >
                    Quitar zona de reaparición
                  </button>
                {/if}
              {/if}
            </div>
          {/if}
        </div>

        <!-- Menú: Fichas (Crear PJ, Bestiario, Miniaturas 3D, Token rápido) -->
        <div class="dropdown">
          <button
            type="button"
            class="menu-trigger"
            class:open={openMenu === 'tokens'}
            aria-haspopup="true"
            aria-expanded={openMenu === 'tokens'}
            title="Tokens: creación, bestiario, miniaturas y administración"
            onclick={() => toggleMenu('tokens')}
          >
            🧝 <span class="menu-label">Tokens</span> <span class="caret">▾</span>
          </button>
          {#if openMenu === 'tokens'}
            <div class="dropdown-panel form-panel">
              <div class="menu-section">
                <div class="panel-label">Personajes y Criaturas</div>
                <button
                  class="dropdown-item"
                  onclick={() => {
                    openMenu = null;
                    showCharCreator = true;
                  }}
                  disabled={status !== 'connected'}
                >
                  ✨ Asistente Crear PJ (5e)
                </button>
                <button
                  class="dropdown-item"
                  onclick={() => {
                    openMenu = null;
                    showBestiary = true;
                  }}
                  disabled={status !== 'connected'}
                >
                  🐉 Bestiario y Encuentros ({bestiary.length})
                </button>
                <button
                  class="dropdown-item"
                  onclick={() => {
                    openMenu = null;
                    miniatureTargetTokenId = null;
                    showMiniaturesGallery = true;
                  }}
                  disabled={status !== 'connected'}
                >
                  🧙 Galería de Miniaturas 3D (48)
                </button>
              </div>

              <div class="panel-sep"></div>

              <details class="menu-collapse">
                <summary>Nuevo token rápido</summary>
                <div class="collapse-body">
                  <div class="field">
                    <span>Nombre</span>
                    <input
                      type="text"
                      placeholder="Ej. Orco"
                      bind:value={newTokenLabel}
                      disabled={status !== 'connected'}
                    />
                  </div>
                  <div class="field-row">
                    <label class="field">
                      <span>Color</span>
                      <input
                        type="color"
                        class="color-picker"
                        bind:value={newTokenColor}
                        disabled={status !== 'connected'}
                      />
                    </label>
                    <label class="field">
                      <span>Tamaño</span>
                      <select bind:value={newTokenSize} disabled={status !== 'connected'}>
                        <option value={1}>1x1 (Mediano)</option>
                        <option value={2}>2x2 (Grande)</option>
                        <option value={3}>3x3 (Enorme)</option>
                      </select>
                    </label>
                  </div>
                  <div class="field-row">
                    <label class="field half">
                      <span>HP Máx</span>
                      <input
                        type="number"
                        min="1"
                        bind:value={newTokenHp}
                        disabled={status !== 'connected'}
                      />
                    </label>
                    <label class="field half">
                      <span>CA</span>
                      <input
                        type="number"
                        min="1"
                        bind:value={newTokenAc}
                        disabled={status !== 'connected'}
                      />
                    </label>
                  </div>
                  {#if isGm}
                    <label class="field">
                      <span>Capa</span>
                      <select bind:value={newTokenLayer} disabled={status !== 'connected'}>
                        {#each LAYER_MENU_ORDER as l (l.id)}
                          <option value={l.id}>{l.icon} {l.label}</option>
                        {/each}
                      </select>
                    </label>
                  {/if}
                  <div class="field">
                    <span>Imagen / Avatar (opcional)</span>
                    <input
                      type="file"
                      accept="image/*"
                      class="hidden-file"
                      bind:this={newTokenAvatarInputEl}
                      onchange={handleNewTokenAvatarChange}
                    />
                    <div class="avatar-upload-row">
                      {#if sanitizeMediaUrl(newTokenAvatar)}
                        <img
                          src={sanitizeMediaUrl(newTokenAvatar)}
                          alt="Avatar"
                          class="preview-avatar"
                          referrerpolicy="no-referrer"
                        />
                      {/if}
                      <button
                        class="btn secondary full"
                        onclick={() => newTokenAvatarInputEl?.click()}
                        disabled={status !== 'connected'}
                      >
                        {newTokenAvatar ? 'Cambiar imagen' : 'Elegir imagen...'}
                      </button>
                    </div>
                  </div>
                  <button
                    class="btn primary full"
                    onclick={handleAddToken}
                    disabled={status !== 'connected'}
                  >
                    + Añadir Token-Ficha
                  </button>
                </div>
              </details>

              {#if selectedToken}
                <div class="panel-sep"></div>
                <div class="menu-section">
                  <div class="panel-label">Seleccionado: {selectedToken.label}</div>
                  {#if isGm}
                    <label class="field">
                      <span>Propietario (permisos y visión)</span>
                      <select
                        value={selectedToken.owner ?? ''}
                        onchange={(e) => {
                          const val = (e.currentTarget as HTMLSelectElement).value;
                          socket.send({
                            type: 'update_token',
                            id: selectedToken.id,
                            owner: val ? val : null,
                          });
                        }}
                      >
                        <option value="">Sin propietario (solo DM)</option>
                        <option value="__GM__">Solo DM</option>
                        {#each roomUsers.filter((u) => !u.is_gm) as u (u.user_id)}
                          <option value={u.user_id}>{u.user_name}</option>
                        {/each}
                      </select>
                    </label>
                  {/if}
                  <button class="btn danger full" onclick={handleDeleteSelected}>
                    Eliminar token
                  </button>
                </div>
              {/if}
            </div>
          {/if}
        </div>

        <!-- Menú: Sesión (DM) -->
        {#if effectiveIsGm}
          <div class="dropdown">
            <button
              type="button"
              class="menu-trigger"
              class:open={openMenu === 'session'}
              aria-haspopup="true"
              aria-expanded={openMenu === 'session'}
              title="Sesión: encuentro, iniciativa, daño, curación, descanso y XP"
              onclick={() => toggleMenu('session')}
            >
              ⚔️ <span class="menu-label">Sesión</span> <span class="caret">▾</span>
            </button>
            {#if openMenu === 'session'}
              <div class="dropdown-panel list-panel">
                <div class="panel-label">Sesión</div>
                <button
                  class="dropdown-item"
                  disabled={status !== 'connected'}
                  onclick={() => {
                    openMenu = null;
                    sessionModalMode = 'hp';
                  }}
                >
                  ❤️‍🩹 Aplicar daño o curación
                </button>
                <button
                  class="dropdown-item"
                  disabled={status !== 'connected'}
                  onclick={() => {
                    openMenu = null;
                    showBestiary = true;
                  }}
                >
                  ⚔️ Encuentro ({bestiary.length})
                </button>
                <button
                  class="dropdown-item"
                  onclick={() => {
                    openMenu = null;
                    sidebarTab = 'combat';
                    sidebarCollapsed = false;
                  }}
                >
                  ☰ Iniciativa ({sortedCombatTokens.length})
                </button>
                <button
                  class="dropdown-item"
                  disabled={status !== 'connected'}
                  onclick={() => {
                    openMenu = null;
                    sessionModalMode = 'rest';
                  }}
                >
                  🌙 Descanso
                </button>
                <button
                  class="dropdown-item"
                  disabled={status !== 'connected'}
                  onclick={() => {
                    openMenu = null;
                    sessionModalMode = 'xp';
                  }}
                >
                  ⭐ Repartir experiencia
                </button>
              </div>
            {/if}
          </div>
        {/if}

        <!-- Menú: Dados y Macros -->
        <div class="dropdown">
          <button
            type="button"
            class="menu-trigger"
            class:open={openMenu === 'dice'}
            aria-haspopup="true"
            aria-expanded={openMenu === 'dice'}
            title="Dados: tiradas rápidas y macros"
            onclick={() => toggleMenu('dice')}
          >
            🎲 <span class="menu-label">Dados</span> <span class="caret">▾</span>
          </button>
          {#if openMenu === 'dice'}
            <div class="dropdown-panel form-panel">
              <div class="quick-dice-header">
                <span class="panel-label">Tirada rápida</span>
                <label class="secret-toggle">
                  <input type="checkbox" bind:checked={secretRoll} />
                  <span>Secreta</span>
                </label>
              </div>
              <div class="dice-grid">
                {#each quickRolls as q}
                  <button
                    type="button"
                    class="dice-btn"
                    onclick={() => handleQuickRoll(q.formula)}
                    disabled={status !== 'connected'}
                    title={`Tirar ${q.formula}`}
                  >
                    {q.label}
                  </button>
                {/each}
              </div>

              <div class="panel-sep"></div>

              <div class="macros-section">
                <div class="macros-head">
                  <span>Macros</span>
                  <button
                    type="button"
                    class="macro-add-toggle"
                    onclick={() => (showMacroForm = !showMacroForm)}
                    title="Crear o cerrar formulario de macro"
                  >
                    {showMacroForm ? 'Cerrar' : '+ Macro'}
                  </button>
                </div>
                {#if showMacroForm}
                  <form class="macro-form" onsubmit={addMacro}>
                    <input
                      type="text"
                      placeholder="Nombre (ej. Ataque)"
                      bind:value={newMacroName}
                      maxlength={24}
                    />
                    <input
                      type="text"
                      placeholder="Fórmula o texto (ej. 1d20+5)"
                      bind:value={newMacroCmd}
                      maxlength={80}
                    />
                    <button type="submit">Guardar</button>
                  </form>
                {/if}
                <div class="macros-list">
                  {#each macros as macro (macro.id)}
                    <div class="macro-chip">
                      <button
                        type="button"
                        class="macro-run"
                        onclick={() => runMacro(macro)}
                        disabled={status !== 'connected'}
                        title={`Ejecutar: ${macro.command}`}
                      >
                        ⚡ {macro.name}
                      </button>
                      <button
                        type="button"
                        class="macro-del"
                        onclick={() => removeMacro(macro.id)}
                        title="Eliminar macro"
                      >
                        ×
                      </button>
                    </div>
                  {/each}
                </div>
              </div>
            </div>
          {/if}
        </div>

        <!-- Menú: Campaña -->
        <div class="dropdown">
          <button
            type="button"
            class="menu-trigger"
            class:open={openMenu === 'campaign'}
            aria-haspopup="true"
            aria-expanded={openMenu === 'campaign'}
            title="Campaña: diario, manuales, compendio, botín y gestor"
            onclick={() => toggleMenu('campaign')}
          >
            📜 <span class="menu-label">Campaña</span> <span class="caret">▾</span>
          </button>
          {#if openMenu === 'campaign'}
            <div class="dropdown-panel list-panel">
              <div class="panel-label">Recursos de Campaña</div>
              <button
                class="dropdown-item"
                onclick={() => {
                  openMenu = null;
                  showJournal = true;
                }}
                disabled={status !== 'connected'}
              >
                📜 Diario y Handouts ({handouts.length})
              </button>
              <button
                class="dropdown-item"
                onclick={() => {
                  openMenu = null;
                  showCompendium = true;
                }}
              >
                📚 Manuales y Compendio
              </button>
              <button
                class="dropdown-item"
                onclick={() => {
                  openMenu = null;
                  showLoot = true;
                }}
                disabled={status !== 'connected'}
              >
                💰 Botín y Tienda
              </button>
              <button
                class="dropdown-item"
                onclick={() => {
                  openMenu = null;
                  showCampaigns = true;
                }}
              >
                🏰 Gestor de Campañas
              </button>
            </div>
          {/if}
        </div>
      </nav>
    </div>

    <div class="nav-right">
      <span class="users-pill" title="Participantes conectados en la sala">
        <span class="dot" class:online={status === 'connected'}></span>
        👤 {Math.max(1, roomUsers.length)}
      </span>
      <button
        type="button"
        class="menu-trigger"
        class:active-tool={audioState.playing}
        onclick={() => {
          audioEngine.unlock();
          showJukebox = true;
        }}
        title="Jukebox de música ambiental y efectos de sonido (SFX)"
        aria-label="Audio"
      >
        <span>🎵</span><span class="nav-label"> {audioState.playing ? 'Audio ●' : 'Audio'}</span>
      </button>
      <button
        type="button"
        class="menu-trigger"
        class:active-tool={view3D}
        onclick={() => (view3D = !view3D)}
        title="Alternar vista 2D cenital / Motor 3D Real (Three.js)"
        aria-pressed={view3D}
      >
        <span>🧊</span><span class="nav-label"> {view3D ? '3D Activo' : '3D'}</span>
      </button>
      {#if isGm}
        <button
          type="button"
          class="menu-trigger"
          class:active-tool={viewAsPlayer}
          onclick={() => (viewAsPlayer = !viewAsPlayer)}
          title="Alternar vista de jugador para probar niebla y capas ocultas"
          aria-pressed={viewAsPlayer}
        >
          <span>👁️</span><span class="nav-label"> {viewAsPlayer ? 'Jugador' : 'Vista Jugador'}</span>
        </button>
      {/if}
      <div class="dropdown">
        <button
          type="button"
          class="menu-trigger"
          class:open={openMenu === 'settings'}
          aria-haspopup="true"
          aria-expanded={openMenu === 'settings'}
          onclick={() => toggleMenu('settings')}
          title="Ajustes de sala, conexión, vista y ayuda"
        >
          <span>⚙️</span><span class="nav-label"> Ajustes</span> <span class="caret">▾</span>
        </button>
        {#if openMenu === 'settings'}
          <div class="dropdown-panel form-panel align-right">
            <div class="menu-section">
              <div class="panel-label">Sala ({roomId})</div>
              <button class="dropdown-item" onclick={handleInviteLink}>
                👤+ Invitar (copiar enlace)
              </button>
              <details class="menu-collapse">
                <summary>Conexión</summary>
                <div class="collapse-body">
                  <label class="field">
                    <span>ID de Sala</span>
                    <input
                      type="text"
                      value={roomId}
                      oninput={(e) => handleRoomIdChange((e.currentTarget as HTMLInputElement).value)}
                      disabled={status === 'connected'}
                    />
                  </label>
                  <label class="field">
                    <span>Tu Nombre</span>
                    <input type="text" bind:value={userName} disabled={status === 'connected'} />
                  </label>
                  {#if status !== 'connected'}
                    <label class="field">
                      <span>Credencial de DM (opcional)</span>
                      <input type="password" bind:value={gmSecret} placeholder="Solo para anfitrión" />
                    </label>
                    <label class="field">
                      <span>Código de invitación</span>
                      <input type="text" bind:value={inviteCode} placeholder="inv_..." />
                    </label>
                  {/if}
                  {#if authError}
                    <small style="color:#f87171;">{authError}</small>
                  {/if}
                  {#if status === 'connected'}
                    <button class="btn danger full" onclick={handleDisconnect}>Desconectar</button>
                    <button class="btn full" onclick={handleLogout}>Cerrar sesión</button>
                  {:else}
                    <button class="btn primary full" onclick={handleConnect}>Conectar</button>
                  {/if}
                </div>
              </details>
            </div>

            <div class="panel-sep"></div>

            <div class="menu-section">
              <div class="panel-label">Vista</div>
              <button
                class="dropdown-item menu-check-item"
                onclick={() => (showMovementTrail = !showMovementTrail)}
              >
                <span>〰️ Mostrar estela de movimiento</span>
                {#if showMovementTrail}<small class="active-mark">✓</small>{/if}
              </button>
              <label class="field">
                <span>Calidad gráfica</span>
                <select
                  value={graphicsQuality}
                  onchange={(e) => {
                    const q = (e.target as HTMLSelectElement).value as 'low' | 'medium' | 'high';
                    graphicsQuality = q;
                    try {
                      localStorage.setItem('vtt_graphics_quality', q);
                    } catch {
                      // ignore
                    }
                  }}
                >
                  <option value="high">Alta (Retina / Full FX)</option>
                  <option value="medium">Media (Equilibrada)</option>
                  <option value="low">Baja (Ahorro GPU / Móvil)</option>
                </select>
              </label>
              <button
                class="dropdown-item menu-check-item"
                onclick={() => (lightTheme = !lightTheme)}
              >
                <span>🌙 Modo oscuro</span>
                {#if !lightTheme}<small class="active-mark">✓</small>{/if}
              </button>
              <button class="dropdown-item" onclick={handleToggleFullscreen}>
                ⛶ Alternar pantalla completa
              </button>
            </div>

            {#if isGm}
              <div class="panel-sep"></div>
              <div class="menu-section">
                <div class="panel-label">Cámara de jugadores</div>
                <button
                  class="dropdown-item menu-check-item"
                  disabled={status !== 'connected'}
                  onclick={handleToggleCameraLock}
                >
                  <span>🔒 Bloquear cámara participantes</span>
                  {#if cameraLocked}<small class="active-mark">✓</small>{/if}
                </button>
                <button
                  class="dropdown-item"
                  disabled={status !== 'connected'}
                  onclick={() => {
                    openMenu = null;
                    handleFocusCameraAll();
                  }}
                >
                  🎯 Centrar cámara de todos
                </button>
              </div>
            {/if}

            <div class="panel-sep"></div>
            <button
              class="dropdown-item"
              onclick={() => {
                openMenu = null;
                showHelp = true;
              }}
            >
              ❓ Guía y Novedades
            </button>
            <button
              class="dropdown-item"
              onclick={() => {
                openMenu = null;
                activeView = 'hub';
              }}
            >
              ↪ Salir al Centro de Campaña
            </button>
          </div>
        {/if}
      </div>
      <button
        type="button"
        class="menu-trigger"
        class:active-tool={sidebarCollapsed}
        onclick={() => (sidebarCollapsed = !sidebarCollapsed)}
        title={sidebarCollapsed ? 'Mostrar panel lateral' : 'Ocultar panel lateral'}
        aria-label={sidebarCollapsed ? 'Mostrar panel lateral' : 'Ocultar panel lateral'}
      >
        {sidebarCollapsed ? '◧' : '◨'}
      </button>
      {#if status === 'connected'}
        <button type="button" class="btn-chip online" onclick={handleDisconnect} title="Conectado (clic para desconectar)">
          Conectado
        </button>
      {:else}
        <button type="button" class="btn-chip offline" onclick={handleConnect} title="Conectar a la sala">
          Conectar
        </button>
      {/if}
    </div>
  </header>

  <main class="workspace">
    <section class="board-pane">
      {#if showCampaignLoading}
        <div class="board-loading" role="status" aria-live="polite">
          <span>Conectando y cargando la campaña...</span>
        </div>
      {:else if view3D}
        <VttBoard3D
          {tokens}
          {mapUrl}
          {grid}
          {tool}
          {activeLayer}
          {layersState}
          isGm={effectiveIsGm}
          {userName}
          {playerId}
          {selectedTokenId}
          {activeTurnId}
          {latestPing}
          {fogEnabled}
          walls={effectiveIsGm ? walls : walls.filter((w) => !w.secret || w.revealed)}
          {props}
          {ambience}
          {lightningSeq}
          {tiltDeg}
          {yawDeg}
          {standees3D}
          {cameraFocus}
          {showMovementTrail}
          {cameraLocked}
          {spawnZone}
          onSetSpawnZone={handleSetSpawnZone}
          onSelectToken={handleSelectSingleToken}
          onSelectTokens={(ids) => (selectedTokenIds = ids)}
          onMoveToken={handleMoveToken}
          onToggleDoor={handleToggleDoor}
          onPingMap={handlePingMap}
          onViewportCenterChange={(x, y, zoom) => {
            viewportCenter = { x, y, zoom };
          }}
          onBlockedMove={handleBlockedMove}
          onUnauthorizedDrag={handleUnauthorizedDrag}
        />
      {:else}
      {#key graphicsQuality}
      <VttBoard
        bind:this={board2dRef}
        sceneId={activeSceneId}
        {tokens}
        {mapUrl}
        {grid}
        {tool}
        {pinTemplates}
        {drawColor}
        {drawLayer}
        {activeLayer}
        {layersState}
        isGm={effectiveIsGm}
        {userName}
        {playerId}
        {selectedTokenId}
        {selectedTokenIds}
        {activeTurnId}
        {latestPing}
        {fogEnabled}
        {fogExplorer}
        {fogResetSeq}
        {fogReveals}
        {fogMemory}
        isPreviewAsPlayer={isGm && viewAsPlayer}
        walls={effectiveIsGm ? walls : walls.filter((w) => !w.secret || w.revealed)}
        selectedWallId={effectiveIsGm ? selectedWallId : null}
        {templates}
        {drawings}
        {props}
        {pins}
        {weather}
        {ambientLight}
        {ambience}
        {lightningSeq}
        {view3D}
        {tiltDeg}
        {yawDeg}
        {standees3D}
        {graphicsQuality}
        {cameraFocus}
        {showMovementTrail}
        {cameraLocked}
        {spawnZone}
        onSetSpawnZone={handleSetSpawnZone}
        onSelectToken={handleSelectSingleToken}
        onSelectTokens={(ids) => (selectedTokenIds = ids)}
        onMoveToken={handleMoveToken}
        onMoveTokens={handleMoveTokens}
        onMoveProp={(moved) => socket.send({ type: 'update_prop', prop: moved })}
        onClickPin={handleClickPin}
        onRequestPin={(x, y) => {
          pendingPinPos = { x, y };
          pinTitleInput = '';
          pinNotesInput = '';
          pinHandoutId = '';
        }}
        onViewportCenterChange={(x, y, zoom) => {
          viewportCenter = { x, y, zoom };
        }}
        onBlockedMove={handleBlockedMove}
        onUnauthorizedDrag={handleUnauthorizedDrag}
        onPingMap={handlePingMap}
        onRevealFog={handleRevealFog}
        onAddWall={handleAddWall}
        onToggleDoor={handleToggleDoor}
        onSelectWall={selectWallForEdit}
        onAddTemplate={handleAddTemplate}
        onAddDrawing={handleAddDrawing}
        onRequestTextDrawing={(x, y) => {
          pendingTextPos = { x, y };
          pendingTextInput = '';
        }}
        onMapError={handleMapError}
      />
      {/key}
      {/if}

      {#if tool !== 'select'}
        <div class="tool-context-bar">
          <span class="ctx-name">🛠 {toolLabels[tool]}</span>
          {#if tool === 'ruler' || tool === 'circle' || tool === 'cone' || tool === 'cube' || tool === 'line_aoe'}
            <label class="ctx-check" title="Mantener nuevas plantillas en el mapa hasta borrarlas">
              <input type="checkbox" bind:checked={pinTemplates} />
              <span>📌 Fijar</span>
            </label>
            {#if templates.length > 0}
              <button type="button" class="ctx-btn danger" onclick={handleClearTemplates}>
                🗑️ ({templates.length})
              </button>
            {/if}
          {/if}
          {#if tool === 'draw_free' || tool === 'draw_text'}
            <input type="color" class="color-picker ctx-color" bind:value={drawColor} title="Color de dibujo" />
            {#if drawings.length > 0}
              <button type="button" class="ctx-btn danger" onclick={handleClearDrawings}>
                🗑️ ({drawings.length})
              </button>
            {/if}
          {/if}
          <button type="button" class="ctx-btn" onclick={() => selectTool('select')}>
            🖐️ Mover
          </button>
        </div>
      {/if}

      {#if showAmbiencePanel}
        <AmbiencePanel
          {ambience}
          isGm={effectiveIsGm}
          connected={status === 'connected'}
          onClose={() => (showAmbiencePanel = false)}
          onChangeAmbience={(next) => {
            ambience = next;
            socket.send({ type: 'set_ambience', ambience: next });
          }}
          onTriggerLightning={() => socket.send({ type: 'trigger_lightning' })}
        />
      {/if}

      {#if view3D}
        <div class="cam3d-hud">
          <div class="cam3d-row">
            <span>🧊 Inclinación: {tiltDeg}°</span>
            <input type="range" min="20" max="62" bind:value={tiltDeg} />
          </div>
          <div class="cam3d-row">
            <button type="button" class="hud-btn" onclick={() => (yawDeg = (yawDeg - 45 + 360) % 360)}>
              ↺ -45°
            </button>
            <button type="button" class="hud-btn" onclick={() => (yawDeg = 0)}>0°</button>
            <button type="button" class="hud-btn" onclick={() => (yawDeg = (yawDeg + 45) % 360)}>
              ↻ +45°
            </button>
          </div>
          <label class="cam3d-check">
            <input type="checkbox" bind:checked={standees3D} />
            <span>Miniaturas verticales</span>
          </label>
          {#if selectedToken}
            <button
              type="button"
              class="btn primary small full"
              onclick={() => {
                tiltDeg = 58;
                cameraFocusSeq += 1;
                cameraFocus = {
                  id: cameraFocusSeq,
                  x: selectedToken.x,
                  y: selectedToken.y,
                  zoom: 1.45,
                };
              }}
            >
              📷 Vista desde {selectedToken.label}
            </button>
          {/if}
        </div>
      {/if}

      {#if pendingTextPos}
        <form class="text-draw-popup" onsubmit={handleSubmitTextDrawing}>
          <span>Texto en mapa:</span>
          <input
            type="text"
            placeholder="Ej. Sala 1A, Trampa..."
            bind:value={pendingTextInput}
          />
          <button type="submit" class="btn primary small">Colocar</button>
          <button
            type="button"
            class="btn secondary small"
            onclick={() => (pendingTextPos = null)}
          >
            ✕
          </button>
        </form>
      {/if}

      {#if pendingPinPos}
        <form class="text-draw-popup pin-popup" onsubmit={handleSubmitPin}>
          <strong>📍 Nuevo Pin en mapa</strong>
          <input type="text" placeholder="Título (ej. Posada del Pony)" bind:value={pinTitleInput} />
          <input type="text" placeholder="Nota breve (opcional)" bind:value={pinNotesInput} />
          <select bind:value={pinHandoutId}>
            <option value="">Sin Handout vinculado</option>
            {#each handouts as h (h.id)}
              <option value={h.id}>📜 {h.title}</option>
            {/each}
          </select>
          <label class="pin-vis-check">
            <input type="checkbox" bind:checked={pinVisiblePlayers} />
            <span>Visible jugadores</span>
          </label>
          <button type="submit" class="btn primary small">Colocar</button>
          <button type="button" class="btn secondary small" onclick={() => (pendingPinPos = null)}>
            ✕
          </button>
        </form>
      {/if}

      {#if activePinPopup}
        <div class="text-draw-popup pin-popup">
          <strong>📍 {activePinPopup.title}</strong>
          {#if activePinPopup.notes}
            <span>{activePinPopup.notes}</span>
          {/if}
          {#if effectiveIsGm}
            <button
              type="button"
              class="btn danger small"
              onclick={() => {
                if (activePinPopup) {
                  socket.send({ type: 'remove_pin', id: activePinPopup.id });
                  activePinPopup = null;
                }
              }}
            >
              🗑️ Quitar
            </button>
          {/if}
          <button type="button" class="btn secondary small" onclick={() => (activePinPopup = null)}>
            Cerrar
          </button>
        </div>
      {/if}

      <!-- Barra inferior contextual estilo Nivel20 al seleccionar token -->
      {#if selectedToken}
        <TokenActionBar
          token={selectedToken}
          connected={status === 'connected'}
          isGm={effectiveIsGm}
          gridSize={grid.size}
          hasMultiattack={selectedHasMultiattack}
          availableConditions={AVAILABLE_CONDITIONS}
          onAdjustHp={(delta) => adjustTokenHp(selectedToken, delta)}
          onAddTempHp={(amt) => addSelectedTempHp(amt)}
          onOpenSheet={() => (openSheetTokenId = selectedToken.id)}
          onRollFormula={handleRollFormula}
          onRollInitiative={() => handleRollSheetInitiative(selectedToken)}
          onRollAction={(act) => rollActionQuick(selectedToken, act)}
          onRollMultiattack={() => rollMultiattack(selectedToken)}
          onCastSpell={(sp, consume) => handleCastSpellQuick(selectedToken, sp, consume)}
          onToggleSpellSlot={(lvl, delta) => handleToggleSpellSlotQuick(selectedToken, lvl, delta)}
          onRotate={(deg) => rotateSelectedToken(deg)}
          onSetVisionAngle={(angle) => setSelectedVisionAngle(angle)}
          onDuplicate={handleDuplicateSelected}
          onUpdateAura={(rad, col) => updateSelectedAura(rad, col)}
          onUpdateTokenFields={(fields) =>
            socket.send({ type: 'update_token', id: selectedToken.id, ...fields } as never)}
          onOpenTokenEditor={() => (editingTokenId = selectedToken.id)}
          onUploadAvatar={handleUploadAvatarFile}
          onDelete={handleDeleteSelected}
          onToggleCondition={(cond) => toggleTokenCondition(selectedToken, cond)}
          onAddTimedEffect={(name, rounds) => handleAddTimedEffectQuick(selectedToken, name, rounds)}
          onRemoveTimedEffect={(effId) => handleRemoveTimedEffect(selectedToken, effId)}
        />
      {:else}
        <div class="hint">
          Clic derecho: Mover cámara · Rueda: Zoom · Shift+Arrastrar: Caja múltiple · Ctrl+Arrastrar: Regla · Alt+Clic: Ping · Q/E: Rotar
        </div>
      {/if}
    </section>

    <aside class="sidebar" class:collapsed={sidebarCollapsed}>
      <div class="sidebar-tabs">
        <button
          class="tab-btn"
          class:active={sidebarTab === 'chat'}
          onclick={() => (sidebarTab = 'chat')}
        >
          Chat y Dados
        </button>
        <button
          class="tab-btn"
          class:active={sidebarTab === 'combat'}
          onclick={() => (sidebarTab = 'combat')}
        >
          Combate ({visibleTokens.length})
        </button>
        <button
          class="tab-btn"
          class:active={sidebarTab === 'characters'}
          onclick={() => (sidebarTab = 'characters')}
        >
          Personajes ({characterTokens.length})
        </button>
      </div>

      {#if sidebarTab === 'chat'}
        <div class="chat-log">
          {#each messages as entry}
            {#if entry.roll}
              <div class="dice-card" class:secret={entry.roll.secret}>
                <div class="dice-card-header">
                  <strong>{entry.sender}</strong>
                  <span class="dice-formula">
                    {entry.roll.formula}
                    {#if entry.roll.secret}
                      <span class="secret-tag">Secreto</span>
                    {/if}
                  </span>
                </div>
                <div class="dice-groups">
                  {#each entry.roll.groups as group}
                    <div class="dice-group">
                      {#if group.sign < 0}<span class="sign">-</span>{/if}
                      {#each group.rolls as die}
                        <span
                          class="die-pill"
                          class:dropped={!die.kept}
                          class:crit={!die.is_fate && die.kept && die.sides >= 4 && die.value === die.sides}
                          class:fumble={!die.is_fate && die.kept && die.value === 1}
                        >
                          {die.is_fate ? formatFate(die.value) : die.value}
                        </span>
                      {/each}
                    </div>
                  {/each}
                  {#if entry.roll.modifier !== 0}
                    <span class="mod-pill">
                      {entry.roll.modifier > 0 ? `+${entry.roll.modifier}` : entry.roll.modifier}
                    </span>
                  {/if}
                </div>
                <div class="dice-total">
                  <span>Total</span>
                  <strong>{entry.roll.total}</strong>
                </div>
                {#if status === 'connected' && (!entry.roll.secret || isGm) && entry.roll.total !== 0}
                  {@const targetIds =
                    selectedTokenIds.length > 0
                      ? selectedTokenIds
                      : selectedTokenId
                        ? [selectedTokenId]
                        : []}
                  <div class="dice-apply-row">
                    <button
                      type="button"
                      class="dice-apply-btn dmg"
                      disabled={targetIds.length === 0}
                      onclick={() => handleGroupHpAdjust(targetIds, -Math.abs(entry.roll!.total))}
                      title={targetIds.length > 0
                        ? `Aplicar -${Math.abs(entry.roll.total)} PG a ${targetIds.length} token(s)`
                        : 'Selecciona un token en el mapa'}
                    >
                      💥 -{Math.abs(entry.roll.total)}
                    </button>
                    <button
                      type="button"
                      class="dice-apply-btn heal"
                      disabled={targetIds.length === 0}
                      onclick={() => handleGroupHpAdjust(targetIds, Math.abs(entry.roll!.total))}
                      title={targetIds.length > 0
                        ? `Curar +${Math.abs(entry.roll.total)} PG a ${targetIds.length} token(s)`
                        : 'Selecciona un token en el mapa'}
                    >
                      💚 +{Math.abs(entry.roll.total)}
                    </button>
                  </div>
                {/if}
              </div>
            {:else}
              <div class="msg" class:system={entry.system}>
                <strong>{entry.sender}:</strong>
                <span>{entry.text}</span>
              </div>
            {/if}
          {/each}
        </div>

        <form class="chat-form" onsubmit={handleSendChat}>
          <input
            type="text"
            placeholder="Mensaje o /r 1d20+5..."
            bind:value={chatInput}
            disabled={status !== 'connected'}
          />
          <button type="submit" disabled={status !== 'connected'}>Enviar</button>
          <button
            type="button"
            class="chat-clear-btn"
            title="Limpiar mensajes del chat"
            onclick={() =>
              (messages = [{ sender: 'Sistema', text: 'Chat limpiado.', system: true }])}
          >
            🗑️
          </button>
        </form>
      {:else if sidebarTab === 'combat'}
        <div class="combat-panel">
          <div class="combat-header">
            <span class="round-badge">Asalto {round}</span>
            <div class="combat-actions">
              <button
                class="btn primary small"
                onclick={handleNextTurn}
                disabled={status !== 'connected'}
              >
                Siguiente turno ▶
              </button>
              <button
                class="btn secondary small"
                onclick={handleResetCombat}
                disabled={status !== 'connected'}
                title="Reiniciar asalto a 1"
              >
                ↺
              </button>
            </div>
          </div>

          <div class="turn-timer-bar">
            <label class="timer-select-wrap">
              <span>⏱️ Turno</span>
              <select bind:value={turnTimerLimit}>
                <option value={0}>Sin límite</option>
                <option value={30}>30 s</option>
                <option value={60}>1 min</option>
                <option value={90}>1m 30s</option>
                <option value={120}>2 min</option>
              </select>
            </label>
            {#if turnTimerLimit > 0}
              <span
                class="timer-countdown"
                class:warn={turnTimerLeft > 0 && turnTimerLeft <= 15}
                class:expired={turnTimerLeft === 0}
              >
                {turnTimerLeft === 0 ? '¡Tiempo!' : formatTimer(turnTimerLeft)}
              </span>
              <button
                type="button"
                class="timer-icon-btn"
                onclick={() => (turnTimerPaused = !turnTimerPaused)}
                title={turnTimerPaused ? 'Reanudar reloj' : 'Pausar reloj'}
              >
                {turnTimerPaused ? '▶' : '⏸'}
              </button>
              <button
                type="button"
                class="timer-icon-btn"
                onclick={() => {
                  turnTimerLeft = turnTimerLimit;
                  turnTimerPaused = false;
                }}
                title="Reiniciar reloj"
              >
                ↺
              </button>
            {/if}
          </div>

          <div class="combat-list">
            {#each sortedCombatTokens as token (token.id)}
              <div
                class="combat-card"
                class:active-turn={token.id === activeTurnId}
                class:selected={token.id === selectedTokenId}
                role="button"
                tabindex="0"
                onclick={() => handleSelectSingleToken(token.id)}
                onkeydown={(e) => {
                  if (e.key === 'Enter' || e.key === ' ') handleSelectSingleToken(token.id);
                }}
              >
                <div class="combat-card-top">
                  <div class="combat-init">
                    <input
                      type="number"
                      class="init-input"
                      placeholder="--"
                      value={token.initiative ?? ''}
                      onclick={(e) => e.stopPropagation()}
                      onchange={(e) =>
                        setTokenInitiative(token, (e.target as HTMLInputElement).value)}
                      title="Iniciativa"
                    />
                    <button
                      class="mini-dice"
                      onclick={(e) => {
                        e.stopPropagation();
                        rollTokenInitiative(token);
                      }}
                      title="Tirar 1d20 iniciativa"
                    >
                      🎲
                    </button>
                  </div>

                  <div class="combat-info">
                    <div class="combat-name">
                      {#if sanitizeMediaUrl(token.avatar)}
                        <img
                          src={sanitizeMediaUrl(token.avatar)}
                          alt={token.label}
                          class="mini-avatar"
                          referrerpolicy="no-referrer"
                        />
                      {:else}
                        <span class="mini-dot" style:background={token.color}></span>
                      {/if}
                      <strong>{token.label}</strong>
                      {#if token.patrol_id}
                        <span class="patrol-tag" title="Iniciativa de Patrulla compartida">Patrulla</span>
                      {/if}
                      {#if token.layer === 'gm'}
                        <span class="gm-tag">DM</span>
                      {/if}
                    </div>
                    <div class="combat-stats">
                      <span>CA {token.ac}</span>
                      <span>·</span>
                      <span>
                        HP {token.hp}/{token.max_hp}
                        {#if (token.temp_hp ?? 0) > 0}
                          <small class="temp-badge">+{token.temp_hp}</small>
                        {/if}
                      </span>
                      {#if (token.timed_effects?.length ?? 0) > 0}
                        <span>·</span>
                        <span title={token.timed_effects?.map((e) => `${e.name} (${e.rounds_left}r)`).join(', ')}>
                          ⏳ {token.timed_effects?.length}
                        </span>
                      {/if}
                    </div>
                  </div>
                </div>

                <div class="combat-hp-bar">
                  <div
                    class="combat-hp-fill"
                    style:width={`${
                      token.max_hp > 0
                        ? Math.max(0, Math.min(100, (token.hp / token.max_hp) * 100))
                        : 0
                    }%`}
                    class:warn={token.hp / token.max_hp <= 0.5 && token.hp / token.max_hp > 0.25}
                    class:low={token.hp / token.max_hp <= 0.25}
                  ></div>
                </div>

                <div class="combat-hp-controls">
                  <button
                    class="hp-btn"
                    onclick={(e) => {
                      e.stopPropagation();
                      adjustTokenHp(token, -5);
                    }}
                  >
                    -5
                  </button>
                  <button
                    class="hp-btn"
                    onclick={(e) => {
                      e.stopPropagation();
                      adjustTokenHp(token, -1);
                    }}
                  >
                    -1
                  </button>
                  <button
                    class="hp-btn"
                    onclick={(e) => {
                      e.stopPropagation();
                      adjustTokenHp(token, 1);
                    }}
                  >
                    +1
                  </button>
                  <button
                    class="hp-btn"
                    onclick={(e) => {
                      e.stopPropagation();
                      adjustTokenHp(token, 5);
                    }}
                  >
                    +5
                  </button>
                </div>
              </div>
            {/each}
          </div>

          {#if isGm}
            <div class="xp-award-box">
              <div class="panel-label">⭐ Repartir Experiencia (PX)</div>
              <div class="xp-award-row">
                <input type="number" min="1" bind:value={awardXpAmount} title="PX por personaje" />
                <input
                  type="text"
                  bind:value={awardXpReason}
                  placeholder="Motivo (ej. Misión)"
                />
                <button
                  class="btn primary small"
                  onclick={handleAwardXp}
                  disabled={status !== 'connected'}
                >
                  Dar PX
                </button>
              </div>
            </div>
          {/if}
        </div>
      {:else}
        <CharactersSidebarPanel
          tokens={characterTokens}
          {selectedTokenId}
          {activeTurnId}
          onSelectToken={handleSelectSingleToken}
          onOpenSheet={(id) => (openSheetTokenId = id)}
        />
      {/if}
    </aside>
  </main>
  {/if}
  {#if mapSizeDialog}
    <MapSizeModal
      imageUrl={mapSizeDialog.url}
      naturalWidth={mapSizeDialog.w}
      naturalHeight={mapSizeDialog.h}
      gridSize={grid.size}
      initialCols={mapSizeDialog.isNew ? 0 : (grid.map_cols ?? 0)}
      initialRows={mapSizeDialog.isNew ? 0 : (grid.map_rows ?? 0)}
      onConfirm={handleConfirmMapSize}
      onCancel={() => (mapSizeDialog = null)}
    />
  {/if}
</div>

{#if sheetToken}
  <CharacterSheetModal
    token={sheetToken}
    {bestiary}
    onClose={() => (openSheetTokenId = null)}
    onSave={(updates) => handleSaveSheet(sheetToken.id, updates)}
    onRollFormula={handleRollFormula}
    onRollInitiative={handleRollSheetInitiative}
    onChatNotice={handleChatNotice}
    onSpawnCompanion={(comp) => {
      if (status !== 'connected') return;
      const gs = Math.max(20, grid.size || 50);
      socket.send({
        type: 'add_token',
        label: comp.name,
        color: comp.color || '#22c55e',
        size: comp.size || 1,
        layer: 'tokens',
        x: sheetToken.x + gs,
        y: sheetToken.y,
        hp: comp.hp,
        max_hp: comp.max_hp,
        ac: comp.ac,
        avatar: comp.avatar ?? null,
        owner: sheetToken.owner ?? null,
        team: sheetToken.team ?? 'players',
      });
      handleChatNotice(sheetToken.label, `🐾 Despliega a ${comp.name} en el mapa.`);
    }}
  />
{/if}

{#if editingToken}
  <TokenEditorModal
    token={editingToken}
    isGm={effectiveIsGm}
    {sessionToken}
    gridSize={grid.size}
    {roomUsers}
    onAuthError={handleHttpAuthError}
    onClose={() => (editingTokenId = null)}
    onSave={(fields) =>
      socket.send({ type: 'update_token', id: editingToken.id, ...fields } as never)}
    onOpenMiniaturesGallery={(targetId) => {
      miniatureTargetTokenId = targetId;
      editingTokenId = null;
      showMiniaturesGallery = true;
    }}
  />
{/if}

{#if showMiniaturesGallery}
  <MiniaturesGalleryModal
    targetToken={miniatureTargetToken}
    isGm={effectiveIsGm}
    connected={status === 'connected'}
    onClose={() => {
      showMiniaturesGallery = false;
      miniatureTargetTokenId = null;
    }}
    onAssignToToken={(tok, modelId, thumbUrl) =>
      socket.send({
        type: 'update_token',
        id: tok.id,
        display_3d: 'model3d',
        model_id: modelId,
        avatar: tok.avatar ?? thumbUrl,
      })}
    onSpawnMiniature={(spec: MiniatureSpec, thumbUrl: string) => {
      const gs = Math.max(20, grid.size || 50);
      const halfSpan = (spec.defaultSize * gs) / 2;
      const isPlayer = spec.group === 'characters';
      const base = isPlayer && spawnZone ? spawnZone : viewportCenter;
      const sx = Math.round((base.x - grid.offset_x - halfSpan) / gs) * gs + halfSpan + grid.offset_x;
      const sy = Math.round((base.y - grid.offset_y - halfSpan) / gs) * gs + halfSpan + grid.offset_y;
      socket.send({
        type: 'add_token',
        label: spec.name,
        color: spec.primaryColor,
        size: spec.defaultSize,
        layer: isPlayer ? 'tokens' : 'rivals',
        x: sx,
        y: sy,
        hp: spec.defaultHp,
        max_hp: spec.defaultHp,
        ac: spec.defaultAc,
        avatar: thumbUrl,
        owner: !effectiveIsGm ? playerId ?? null : null,
        team: isPlayer ? 'players' : 'rivals',
        display_3d: 'model3d',
        model_id: spec.id,
      });
    }}
  />
{/if}

{#if showCharCreator}
  <CharacterCreatorModal
    {isGm}
    gridSize={grid.size}
    compendium={campaignCompendium}
    onClose={() => (showCharCreator = false)}
    onCreateCharacter={handleCreateCharacterWizard}
  />
{/if}

{#if showCompendium}
  <CompendiumModal
    {isGm}
    {sessionToken}
    onAuthError={handleHttpAuthError}
    onClose={() => (showCompendium = false)}
    onCompendiumChanged={fetchCompendium}
    onSendToChat={(title, text) => handleChatNotice('Compendio', `📖 ${title}: ${text}`)}
  />
{/if}

{#if showHelp}
  <HelpModal onClose={() => (showHelp = false)} />
{/if}

{#if sessionModalMode}
  <SessionActionModal
    mode={sessionModalMode}
    tokens={visibleTokens}
    selectedIds={selectedTokenIds.length > 0 ? selectedTokenIds : selectedTokenId ? [selectedTokenId] : []}
    onClose={() => (sessionModalMode = null)}
    onGroupHpAdjust={handleGroupHpAdjust}
    onGroupRest={handleGroupRest}
    onAwardXp={handleAwardXpIds}
  />
{/if}

{#if showBestiary}
  <BestiaryModal
    {bestiary}
    {isGm}
    onClose={() => (showBestiary = false)}
    onSaveMonster={handleSaveMonster}
    onDeleteMonster={handleDeleteMonster}
    onSpawnEncounter={handleSpawnEncounter}
  />
{/if}

{#if showJournal}
  <JournalModal
    {handouts}
    {isGm}
    connected={status === 'connected'}
    onClose={() => (showJournal = false)}
    onUpsert={handleUpsertHandout}
    onDelete={handleDeleteHandout}
    onShowToPlayers={handleShowHandoutToPlayers}
  />
{/if}

{#if showCampaigns}
  <CampaignsModal
    currentCampaign={campaign}
    users={roomUsers}
    {isGm}
    {sessionToken}
    connected={status === 'connected'}
    onAuthError={handleHttpAuthError}
    onClose={() => (showCampaigns = false)}
    onSelectCampaign={handleSelectCampaign}
    onCampaignCreated={handleCampaignCreated}
    onUpdateCampaign={handleUpdateCampaign}
  />
{/if}

{#if showAssetsProps}
  <AssetsPropsModal
    propsList={props}
    isGm={effectiveIsGm}
    {sessionToken}
    connected={status === 'connected'}
    gridSize={grid.size}
    {viewportCenter}
    onAuthError={handleHttpAuthError}
    onClose={() => (showAssetsProps = false)}
    onAddProp={(p) => socket.send({ type: 'add_prop', prop: p })}
    onUpdateProp={(p) => socket.send({ type: 'update_prop', prop: p })}
    onRemoveProp={(id) => socket.send({ type: 'remove_prop', id })}
    onClearProps={() => socket.send({ type: 'clear_props' })}
    onUseAssetAsMap={(url) => socket.send({ type: 'set_map', url })}
    onOpenSceneryGallery={() => (showSceneryGallery = true)}
    onUseAssetAsToken={(name, url) =>
      socket.send({
        type: 'add_token',
        label: name,
        color: '#3b82f6',
        size: 1,
        layer: 'tokens',
        x: viewportCenter.x,
        y: viewportCenter.y,
        hp: 15,
        max_hp: 15,
        ac: 12,
        avatar: url,
      })}
  />
{/if}

{#if showSceneryGallery}
  <SceneryGalleryModal
    isGm={effectiveIsGm}
    connected={status === 'connected'}
    gridSize={grid.size}
    {viewportCenter}
    onClose={() => (showSceneryGallery = false)}
    onAddProp={(p) => socket.send({ type: 'add_prop', prop: p })}
  />
{/if}

{#if showLoot}
  <LootModal
    {tokens}
    isGm={effectiveIsGm}
    connected={status === 'connected'}
    onClose={() => (showLoot = false)}
    onGrantLoot={(payload) => socket.send({ type: 'grant_loot', ...payload })}
    onBuyItem={(tokenId, name, priceGp, weight) =>
      socket.send({ type: 'buy_shop_item', token_id: tokenId, name, price_gp: priceGp, weight })}
  />
{/if}

{#if showJukebox}
  <JukeboxModal
    {audioState}
    volume={audioVolume}
    muted={audioMuted}
    isGm={effectiveIsGm}
    connected={status === 'connected'}
    onClose={() => (showJukebox = false)}
    onVolumeChange={handleAudioVolumeChange}
    onToggleMute={handleAudioToggleMute}
    onSetAudio={(track, customUrl, playing) =>
      socket.send({ type: 'set_audio', track, custom_url: customUrl, playing })}
    onPlaySfx={(sfx) => {
      audioEngine.unlock();
      socket.send({ type: 'play_sfx', sfx });
    }}
  />
{/if}

{#if presentedHandout}
  <div
    class="presented-backdrop"
    role="presentation"
    onclick={() => (presentedHandout = null)}
  >
    <div
      class="presented-card"
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => {
        if (e.key === 'Escape') presentedHandout = null;
      }}
    >
      <div class="presented-head">
        <div>
          <span class="presented-folder">📜 {presentedHandout.folder || 'Handout'}</span>
          <h3>{presentedHandout.title}</h3>
        </div>
        <button class="btn secondary" onclick={() => (presentedHandout = null)}>Cerrar</button>
      </div>
      {#if sanitizeMediaUrl(presentedHandout.image_url)}
        <div class="presented-img-wrap">
          <img
            src={sanitizeMediaUrl(presentedHandout.image_url)}
            alt={presentedHandout.title}
            referrerpolicy="no-referrer"
          />
        </div>
      {/if}
      {#if presentedHandout.content.trim()}
        <p class="presented-text">{presentedHandout.content}</p>
      {/if}
    </div>
  </div>
{/if}

<style>
  .layout {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    overflow: hidden;
  }

  .topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.32rem 0.6rem;
    min-height: 44px;
    background: #0b1220;
    border-bottom: 1px solid #1e293b;
    gap: 0.5rem;
    position: relative;
    z-index: 40;
  }

  .nav-left {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    min-width: 0;
    flex: 0 1 auto;
  }

  .nav-center {
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 0;
    flex: 1 1 auto;
  }

  .nav-right {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    flex-shrink: 0;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    white-space: nowrap;
    min-width: 0;
    font-size: 0.85rem;
  }
  .brand strong {
    max-width: 150px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #ef4444;
    flex-shrink: 0;
  }
  .dot.connecting {
    background: #f59e0b;
  }
  .dot.online {
    background: #22c55e;
  }

  .gm-badge {
    font-size: 0.66rem;
    font-weight: 700;
    padding: 0.08rem 0.32rem;
    border-radius: 4px;
    background: #7e22ce;
    color: #f3e8ff;
    flex-shrink: 0;
  }

  .ping {
    font-size: 0.7rem;
    color: #38bdf8;
    font-family: monospace;
    flex-shrink: 0;
  }

  .menu-bar {
    display: flex;
    align-items: center;
    gap: 0.18rem;
    background: rgba(30, 41, 59, 0.45);
    border: 1px solid rgba(51, 65, 85, 0.65);
    border-radius: 8px;
    padding: 2px;
  }

  .dropdown {
    position: relative;
  }

  .menu-trigger {
    height: 28px;
    box-sizing: border-box;
    background: transparent;
    color: #cbd5e1;
    border: 1px solid transparent;
    padding: 0 0.48rem;
    border-radius: 6px;
    font-size: 0.76rem;
    font-weight: 500;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 0.28rem;
    white-space: nowrap;
    transition: background 0.12s ease, border-color 0.12s ease, color 0.12s ease;
  }
  .nav-right .menu-trigger,
  .nav-left .menu-trigger {
    background: #1e293b;
    border-color: #334155;
    color: #e2e8f0;
  }
  .menu-trigger:hover,
  .menu-trigger.open {
    background: #334155;
    border-color: #475569;
    color: #f8fafc;
  }
  .menu-trigger.active-tool {
    background: #1d4ed8;
    border-color: #3b82f6;
    color: #ffffff;
  }
  .menu-trigger:focus-visible,
  .btn-chip:focus-visible {
    outline: 2px solid #3b82f6;
    outline-offset: 1px;
  }

  .caret {
    font-size: 0.65rem;
    opacity: 0.75;
  }

  .dropdown-panel {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 8px;
    box-shadow: 0 10px 25px rgba(0, 0, 0, 0.55);
    z-index: 50;
    max-height: calc(100vh - 70px);
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .list-panel {
    min-width: 210px;
    padding: 0.4rem;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .form-panel {
    width: 280px;
    padding: 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
  }

  .menu-section {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }

  .tool-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.35rem;
  }

  .tool-tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.15rem;
    min-height: 54px;
    padding: 0.35rem 0.2rem;
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #e2e8f0;
    font-size: 0.71rem;
    cursor: pointer;
  }
  .tool-tile:hover {
    background: #334155;
  }
  .tool-tile.selected {
    background: #2563eb;
    border-color: #3b82f6;
    color: #ffffff;
    font-weight: 600;
  }
  .tool-ico {
    font-size: 1.05rem;
    line-height: 1;
  }

  .dice-grid {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 0.3rem;
  }

  details.menu-collapse {
    border: 1px solid #1e293b;
    border-radius: 6px;
    padding: 0.35rem 0.45rem;
    background: rgba(15, 23, 42, 0.55);
  }
  details.menu-collapse > summary {
    cursor: pointer;
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #94a3b8;
    list-style: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    user-select: none;
  }
  details.menu-collapse > summary::-webkit-details-marker {
    display: none;
  }
  details.menu-collapse > summary::after {
    content: '▸';
    font-size: 0.75rem;
  }
  details.menu-collapse[open] > summary::after {
    content: '▾';
  }
  .collapse-body {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    margin-top: 0.5rem;
  }

  .range-row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .range-row input[type='range'] {
    flex: 1;
    min-width: 0;
  }
  .range-row input[type='number'] {
    width: 64px;
    flex-shrink: 0;
  }
  .url-row {
    display: flex;
    gap: 0.35rem;
    align-items: center;
  }
  .url-row input {
    flex: 1;
    min-width: 0;
  }
  .map-dims-info {
    font-size: 0.74rem;
    color: #94a3b8;
    padding: 0.1rem 0.05rem;
  }

  .dropdown-item {
    background: transparent;
    color: #e2e8f0;
    border: none;
    text-align: left;
    padding: 0.45rem 0.65rem;
    border-radius: 5px;
    font-size: 0.82rem;
    cursor: pointer;
  }
  .dropdown-item:hover {
    background: #1e293b;
  }
  .dropdown-item.selected {
    background: #2563eb;
    color: white;
    font-weight: 600;
  }

  .layers-panel {
    min-width: 235px;
    padding: 0.45rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .layer-item-row {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    border-radius: 6px;
    padding: 0.1rem;
  }
  .layer-item-row.active {
    background: rgba(37, 99, 235, 0.2);
  }
  .layer-pick-btn {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 0.4rem;
    background: transparent;
    border: none;
    color: #e2e8f0;
    font-size: 0.78rem;
    padding: 0.35rem 0.45rem;
    border-radius: 5px;
    cursor: pointer;
    text-align: left;
  }
  .layer-pick-btn:hover {
    background: #1e293b;
  }
  .active-mark {
    margin-left: auto;
    color: #60a5fa;
    font-weight: 700;
  }
  .layer-flag-btn {
    background: transparent;
    border: 1px solid transparent;
    color: #94a3b8;
    border-radius: 5px;
    padding: 0.25rem 0.35rem;
    font-size: 0.75rem;
    cursor: pointer;
  }
  .layer-flag-btn:hover {
    background: #1e293b;
    color: #f8fafc;
  }
  .layer-flag-btn.flagged {
    background: rgba(239, 68, 68, 0.18);
    border-color: rgba(239, 68, 68, 0.4);
    color: #fca5a5;
  }

  :global(.layout.light-theme) .layer-pick-btn {
    color: #1e293b;
  }
  :global(.layout.light-theme) .layer-pick-btn:hover,
  :global(.layout.light-theme) .layer-flag-btn:hover {
    background: #e2e8f0;
    color: #0f172a;
  }

  .menu-check-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
  }
  .dropdown-panel.align-right {
    left: auto;
    right: 0;
  }
  .users-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.28rem 0.55rem;
    font-size: 0.78rem;
    color: #e2e8f0;
  }
  :global(.layout.light-theme) .users-pill {
    background: #f1f5f9;
    border-color: #cbd5e1;
    color: #0f172a;
  }

  .panel-label {
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #94a3b8;
    padding: 0.15rem 0.2rem;
  }

  .panel-sep {
    height: 1px;
    background: #1e293b;
    margin: 0.2rem 0;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.78rem;
    color: #cbd5e1;
  }

  .field.half {
    flex: 1;
    min-width: 0;
  }

  .checkbox-field {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.8rem;
    color: #cbd5e1;
    cursor: pointer;
  }

  .field-row {
    display: flex;
    gap: 0.5rem;
    align-items: flex-end;
  }
  .field-row .field:last-child {
    flex: 1;
  }

  input[type='text'],
  input[type='number'],
  select {
    background: #1e293b;
    border: 1px solid #334155;
    color: #f8fafc;
    padding: 0.35rem 0.55rem;
    border-radius: 6px;
    font-size: 0.82rem;
    width: 100%;
  }

  .color-picker {
    padding: 0;
    width: 36px;
    height: 30px;
    border: 1px solid #334155;
    border-radius: 6px;
    background: transparent;
    cursor: pointer;
  }

  .hidden-file {
    display: none;
  }

  .btn,
  .btn-chip {
    padding: 0.35rem 0.75rem;
    border: 1px solid transparent;
    border-radius: 6px;
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
    color: white;
  }
  .btn.small {
    padding: 0.28rem 0.55rem;
    font-size: 0.75rem;
  }
  .btn.full {
    width: 100%;
  }
  .btn.primary {
    background: #2563eb;
  }
  .btn.primary:hover:not(:disabled) {
    background: #1d4ed8;
  }
  .btn.secondary {
    background: #334155;
  }
  .btn.secondary:hover:not(:disabled) {
    background: #475569;
  }
  .btn.danger {
    background: #dc2626;
  }
  .btn.danger:hover:not(:disabled) {
    background: #b91c1c;
  }
  .btn.danger-outline {
    background: transparent;
    border-color: #ef4444;
    color: #fca5a5;
  }
  .btn-chip.online {
    height: 28px;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    background: #14532d;
    border-color: #22c55e;
    color: #86efac;
  }
  .btn-chip.offline {
    height: 28px;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    background: #2563eb;
    border-color: #3b82f6;
    color: #ffffff;
  }
  .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .workspace {
    display: flex;
    flex: 1;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
  }

  .board-pane {
    flex: 1;
    min-width: 0;
    min-height: 0;
    position: relative;
    overflow: hidden;
  }

  .board-loading {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #0b1120;
    color: #cbd5e1;
    font-size: 0.95rem;
    font-weight: 600;
  }
  .layout.light-theme .board-loading {
    background: #f1f5f9;
    color: #0f172a;
  }

  .hint {
    position: absolute;
    bottom: 0.75rem;
    left: 0.75rem;
    background: rgba(15, 23, 42, 0.85);
    border: 1px solid #334155;
    padding: 0.35rem 0.7rem;
    border-radius: 6px;
    font-size: 0.76rem;
    color: #94a3b8;
    pointer-events: none;
  }

  .btn-back-hub {
    background: #1e3a8a;
    border-color: #3b82f6;
    color: #dbeafe;
    font-weight: 600;
  }
  .btn-back-hub:hover {
    background: #1d4ed8;
  }
  .layout.light-theme .btn-back-hub {
    background: #dbeafe;
    border-color: #93c5fd;
    color: #1e40af;
  }

  .chat-form button.chat-clear-btn {
    background: #1e293b;
    border: 1px solid #334155;
    padding: 0.35rem 0.5rem;
  }
  .sidebar {
    width: 320px;
    background: #0f172a;
    border-left: 1px solid #1e293b;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
    transition: width 0.15s ease;
  }
  .sidebar.collapsed {
    display: none;
  }

  .sidebar-tabs {
    display: flex;
    border-bottom: 1px solid #1e293b;
    flex-shrink: 0;
  }

  .tab-btn {
    flex: 1;
    background: transparent;
    border: none;
    color: #94a3b8;
    padding: 0.6rem 0.3rem;
    font-size: 0.76rem;
    font-weight: 600;
    cursor: pointer;
    border-bottom: 2px solid transparent;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tab-btn.active {
    color: #f8fafc;
    border-bottom-color: #3b82f6;
    background: #111c33;
  }

  .chat-log {
    flex: 1;
    padding: 0.75rem;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
    font-size: 0.85rem;
  }

  .msg {
    line-height: 1.35;
    word-break: break-word;
  }
  .msg.system {
    color: #94a3b8;
    font-style: italic;
  }

  .dice-card {
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.55rem 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .dice-card.secret {
    border-color: #7e22ce;
    background: #1e1633;
  }

  .dice-card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.78rem;
  }

  .dice-formula {
    color: #94a3b8;
    font-family: monospace;
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }

  .secret-tag {
    background: #7e22ce;
    color: #f3e8ff;
    font-family: system-ui, sans-serif;
    font-size: 0.65rem;
    padding: 0.08rem 0.3rem;
    border-radius: 4px;
  }

  .dice-groups {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.35rem;
  }

  .dice-group {
    display: flex;
    align-items: center;
    gap: 0.25rem;
  }

  .die-pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 24px;
    height: 24px;
    padding: 0 0.3rem;
    border-radius: 5px;
    background: #0f172a;
    border: 1px solid #475569;
    font-weight: 700;
    font-size: 0.8rem;
  }
  .die-pill.crit {
    border-color: #22c55e;
    color: #4ade80;
    background: rgba(34, 197, 94, 0.12);
  }
  .die-pill.fumble {
    border-color: #ef4444;
    color: #f87171;
    background: rgba(239, 68, 68, 0.12);
  }
  .die-pill.dropped {
    opacity: 0.45;
    text-decoration: line-through;
  }

  .mod-pill {
    font-size: 0.78rem;
    color: #cbd5e1;
    font-family: monospace;
  }

  .dice-total {
    display: flex;
    justify-content: space-between;
    align-items: center;
    border-top: 1px solid #334155;
    padding-top: 0.3rem;
    font-size: 0.82rem;
  }
  .dice-total strong {
    font-size: 1.05rem;
    color: #38bdf8;
  }

  .quick-dice-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.72rem;
    color: #94a3b8;
    text-transform: uppercase;
  }

  .secret-toggle {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    text-transform: none;
    cursor: pointer;
    color: #cbd5e1;
  }

  .dice-btn {
    background: #1e293b;
    color: #e2e8f0;
    border: 1px solid #334155;
    border-radius: 5px;
    padding: 0.28rem 0.2rem;
    font-size: 0.75rem;
    font-weight: 600;
    cursor: pointer;
  }
  .dice-btn:hover:not(:disabled) {
    background: #2563eb;
    border-color: #3b82f6;
    color: white;
  }
  .dice-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .chat-form {
    display: flex;
    padding: 0.65rem 0.75rem;
    gap: 0.5rem;
    border-top: 1px solid #1e293b;
  }

  .chat-form input {
    flex: 1;
    min-width: 0;
  }

  .chat-form button {
    background: #2563eb;
    color: white;
    border: none;
    border-radius: 6px;
    padding: 0.4rem 0.8rem;
    cursor: pointer;
  }
  .chat-form button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .combat-panel {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .combat-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.65rem 0.75rem;
    border-bottom: 1px solid #1e293b;
    background: #0b1120;
  }

  .round-badge {
    font-weight: 700;
    font-size: 0.85rem;
    color: #38bdf8;
  }

  .combat-actions {
    display: flex;
    gap: 0.35rem;
  }

  .combat-list {
    flex: 1;
    overflow-y: auto;
    padding: 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  .combat-card {
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.55rem 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    cursor: pointer;
  }
  .combat-card.selected {
    border-color: #facc15;
  }
  .combat-card.active-turn {
    border-color: #22d3ee;
    box-shadow: 0 0 0 1px #22d3ee;
    background: #13253a;
  }

  .combat-card-top {
    display: flex;
    align-items: center;
    gap: 0.55rem;
  }

  .combat-init {
    display: flex;
    align-items: center;
    gap: 0.25rem;
  }

  .init-input {
    width: 44px !important;
    text-align: center;
    padding: 0.25rem !important;
    font-weight: 700;
  }

  .mini-dice {
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 5px;
    padding: 0.2rem 0.3rem;
    cursor: pointer;
    font-size: 0.78rem;
  }
  .mini-dice:hover {
    background: #334155;
  }

  .combat-info {
    flex: 1;
    min-width: 0;
  }

  .combat-name {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.85rem;
  }
  .combat-name strong {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mini-avatar {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    object-fit: cover;
  }

  .mini-dot {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .gm-tag {
    font-size: 0.65rem;
    background: #7e22ce;
    color: #f3e8ff;
    padding: 0.05rem 0.25rem;
    border-radius: 3px;
  }

  .combat-stats {
    display: flex;
    gap: 0.35rem;
    font-size: 0.74rem;
    color: #94a3b8;
  }

  .combat-hp-bar {
    height: 5px;
    background: #0f172a;
    border-radius: 3px;
    overflow: hidden;
  }

  .combat-hp-fill {
    height: 100%;
    background: #22c55e;
    transition: width 0.2s ease;
  }
  .combat-hp-fill.warn {
    background: #f59e0b;
  }
  .combat-hp-fill.low {
    background: #ef4444;
  }

  .combat-hp-controls {
    display: flex;
    gap: 0.3rem;
  }

  .hp-btn {
    flex: 1;
    background: #0f172a;
    border: 1px solid #334155;
    color: #cbd5e1;
    border-radius: 4px;
    padding: 0.18rem;
    font-size: 0.72rem;
    cursor: pointer;
  }
  .hp-btn:hover {
    background: #334155;
    color: white;
  }

  .scene-list {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    max-height: 180px;
    overflow-y: auto;
  }

  .scene-row {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.15rem;
  }
  .scene-row.active {
    border-color: #3b82f6;
    background: #1d4ed8;
  }

  .scene-select {
    flex: 1;
    background: transparent;
    border: none;
    color: #f8fafc;
    text-align: left;
    padding: 0.3rem 0.45rem;
    font-size: 0.8rem;
    cursor: pointer;
  }

  .scene-del {
    background: transparent;
    border: none;
    color: #fca5a5;
    cursor: pointer;
    padding: 0.25rem 0.4rem;
    font-size: 0.75rem;
  }
  .scene-del:hover {
    color: #ef4444;
  }

  .avatar-upload-row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }

  .preview-avatar {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    object-fit: cover;
    border: 1px solid #475569;
    flex-shrink: 0;
  }

  .patrol-tag {
    font-size: 0.63rem;
    background: #0e7490;
    color: #cffafe;
    padding: 0.05rem 0.28rem;
    border-radius: 3px;
  }

  .pad-inline {
    padding: 0.25rem 0.45rem;
  }

  .draw-opts-row {
    display: flex;
    gap: 0.4rem;
    padding: 0.2rem 0.4rem;
    align-items: center;
  }

  .text-draw-popup {
    position: absolute;
    top: 1rem;
    left: 50%;
    transform: translateX(-50%);
    background: #0f172a;
    border: 1px solid #3b82f6;
    border-radius: 8px;
    padding: 0.5rem 0.75rem;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.7);
    z-index: 30;
    font-size: 0.8rem;
  }
  .text-draw-popup input {
    width: 190px;
  }

  .presented-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(2, 6, 23, 0.82);
    backdrop-filter: blur(5px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 70;
    padding: 1rem;
  }

  .presented-card {
    width: min(680px, 100%);
    max-height: 88vh;
    overflow-y: auto;
    background: #0f172a;
    border: 1px solid #14b8a6;
    border-radius: 14px;
    padding: 1.15rem;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.75);
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }

  .presented-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 0.75rem;
  }

  .presented-folder {
    font-size: 0.72rem;
    color: #5eead4;
  }

  .presented-head h3 {
    margin: 0.2rem 0 0;
    font-size: 1.15rem;
    color: #f8fafc;
  }

  .presented-img-wrap {
    display: flex;
    justify-content: center;
    background: #020617;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 0.5rem;
  }

  .presented-img-wrap img {
    max-width: 100%;
    max-height: 400px;
    object-fit: contain;
    border-radius: 6px;
  }

  .presented-text {
    margin: 0;
    white-space: pre-wrap;
    line-height: 1.55;
    font-size: 0.92rem;
    color: #e2e8f0;
  }

  .xp-award-box {
    border-top: 1px solid #1e293b;
    padding: 0.55rem 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    background: #0b1120;
  }
  .xp-award-row {
    display: flex;
    gap: 0.35rem;
    align-items: center;
  }
  .xp-award-row input[type='number'] {
    width: 68px;
  }
  .xp-award-row input[type='text'] {
    flex: 1;
    min-width: 0;
  }

  /* Tema claro opcional */
  .layout.light-theme {
    background: #f1f5f9;
    color: #0f172a;
  }
  .layout.light-theme .topbar,
  .layout.light-theme .sidebar,
  .layout.light-theme .xp-award-box {
    background: #ffffff;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  .layout.light-theme .sidebar-tabs {
    border-bottom-color: #cbd5e1;
  }
  .layout.light-theme .tab-btn {
    color: #64748b;
  }
  .layout.light-theme .tab-btn.active {
    color: #0f172a;
    background: #f1f5f9;
    border-bottom-color: #2563eb;
  }
  .layout.light-theme .menu-bar {
    background: #f1f5f9;
    border-color: #cbd5e1;
  }
  .layout.light-theme .menu-trigger,
  .layout.light-theme .dropdown-panel,
  .layout.light-theme .combat-card {
    background: #f8fafc;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  .layout.light-theme .menu-bar .menu-trigger {
    background: transparent;
    border-color: transparent;
    color: #334155;
  }
  .layout.light-theme .menu-bar .menu-trigger:hover,
  .layout.light-theme .menu-bar .menu-trigger.open {
    background: #e2e8f0;
    color: #0f172a;
  }
  .layout.light-theme .menu-trigger.active-tool {
    background: #2563eb;
    border-color: #1d4ed8;
    color: #ffffff;
  }
  .layout.light-theme input,
  .layout.light-theme select {
    background: #ffffff;
    color: #0f172a;
    border-color: #94a3b8;
  }
  .pin-popup {
    flex-wrap: wrap;
    max-width: min(740px, 92vw);
  }
  .pin-vis-check {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    font-size: 0.74rem;
  }
  .cam3d-hud {
    position: absolute;
    top: 0.75rem;
    right: 0.75rem;
    background: rgba(15, 23, 42, 0.9);
    border: 1px solid #334155;
    border-radius: 10px;
    padding: 0.55rem 0.7rem;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    z-index: 25;
    width: 210px;
    font-size: 0.74rem;
    backdrop-filter: blur(4px);
    box-shadow: 0 10px 25px rgba(0, 0, 0, 0.55);
  }
  .cam3d-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.35rem;
  }
  .cam3d-row input[type='range'] {
    width: 96px;
  }
  .cam3d-check {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    cursor: pointer;
  }

  .macros-section {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .macros-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.7rem;
    color: #94a3b8;
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }
  .macro-add-toggle {
    background: #1e293b;
    border: 1px solid #334155;
    color: #cbd5e1;
    border-radius: 5px;
    padding: 0.15rem 0.45rem;
    font-size: 0.7rem;
    cursor: pointer;
  }
  .macro-form {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.4rem;
  }
  .macro-form input {
    background: #020617;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 4px;
    padding: 0.25rem 0.4rem;
    font-size: 0.75rem;
  }
  .macro-form button {
    background: #2563eb;
    border: none;
    color: #fff;
    border-radius: 4px;
    padding: 0.25rem 0.5rem;
    font-size: 0.75rem;
    font-weight: 600;
    cursor: pointer;
  }
  .macros-list {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .macro-chip {
    display: inline-flex;
    align-items: center;
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    overflow: hidden;
  }
  .macro-run {
    background: transparent;
    border: none;
    color: #e2e8f0;
    padding: 0.22rem 0.45rem;
    font-size: 0.74rem;
    cursor: pointer;
  }
  .macro-run:hover:not(:disabled) {
    background: rgba(56, 189, 248, 0.14);
  }
  .macro-run:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .macro-del {
    background: transparent;
    border: none;
    border-left: 1px solid #334155;
    color: #94a3b8;
    padding: 0.2rem 0.35rem;
    font-size: 0.75rem;
    cursor: pointer;
    line-height: 1;
  }
  .macro-del:hover {
    color: #f87171;
    background: rgba(239, 68, 68, 0.12);
  }

  :global(.layout.light-theme) .tool-tile {
    background: #ffffff;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .tool-tile:hover {
    background: #e2e8f0;
  }
  :global(.layout.light-theme) .tool-tile.selected {
    background: #2563eb;
    border-color: #3b82f6;
    color: #ffffff;
  }
  :global(.layout.light-theme) details.menu-collapse {
    background: #f1f5f9;
    border-color: #cbd5e1;
  }
  :global(.layout.light-theme) details.menu-collapse > summary,
  :global(.layout.light-theme) .map-dims-info {
    color: #475569;
  }
  :global(.layout.light-theme) .secret-toggle {
    color: #334155;
  }
  :global(.layout.light-theme) .dice-btn {
    background: #ffffff;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .dropdown-item {
    color: #0f172a;
  }
  :global(.layout.light-theme) .dropdown-item:hover {
    background: #e2e8f0;
  }
  :global(.layout.light-theme) .field,
  :global(.layout.light-theme) .checkbox-field {
    color: #334155;
  }
  :global(.layout.light-theme) .macro-chip,
  :global(.layout.light-theme) .macro-add-toggle {
    background: #ffffff;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .macro-run {
    color: #0f172a;
  }
  :global(.layout.light-theme) .macro-form {
    background: #f8fafc;
    border-color: #cbd5e1;
  }

  @media (max-width: 1440px) {
    .topbar {
      padding: 0.3rem 0.45rem;
      gap: 0.35rem;
    }
    .nav-left {
      gap: 0.3rem;
    }
    .nav-right {
      gap: 0.22rem;
    }
    .brand {
      gap: 0.25rem;
      font-size: 0.8rem;
    }
    .brand strong {
      max-width: 100px;
    }
    .menu-bar {
      gap: 0.1rem;
    }
    .menu-trigger {
      padding: 0 0.36rem;
      font-size: 0.72rem;
      gap: 0.2rem;
    }
    .users-pill {
      height: 28px;
      padding: 0 0.4rem;
      font-size: 0.72rem;
    }
    .btn-chip {
      padding: 0 0.48rem;
      font-size: 0.72rem;
    }
    .nav-right .nav-label {
      display: none;
    }
    .ping {
      display: none;
    }
  }

  @media (max-width: 1180px) {
    .topbar {
      flex-wrap: wrap;
      row-gap: 0.3rem;
      padding: 0.32rem 0.5rem;
    }
    .nav-left {
      order: 1;
      flex: 1 1 auto;
    }
    .nav-right {
      order: 2;
      flex: 0 0 auto;
    }
    .nav-center {
      order: 3;
      flex: 1 0 100%;
      justify-content: center;
    }
    .menu-bar {
      flex-wrap: wrap;
      justify-content: center;
      width: 100%;
      gap: 0.2rem;
    }
    .dropdown-panel {
      max-height: calc(100vh - 96px);
    }
  }

  .tool-context-bar {
    position: absolute;
    top: 0.7rem;
    left: 0.7rem;
    z-index: 25;
    display: flex;
    align-items: center;
    gap: 0.45rem;
    background: rgba(15, 23, 42, 0.9);
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.32rem 0.55rem;
    font-size: 0.76rem;
    color: #e2e8f0;
    backdrop-filter: blur(4px);
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.45);
  }
  .ctx-name {
    font-weight: 600;
    color: #93c5fd;
  }
  .ctx-check {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    cursor: pointer;
    color: #cbd5e1;
  }
  .ctx-color {
    width: 24px;
    height: 22px;
  }
  .ctx-btn {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 5px;
    padding: 0.18rem 0.45rem;
    font-size: 0.74rem;
    cursor: pointer;
  }
  .ctx-btn:hover {
    background: #334155;
  }
  .ctx-btn.danger {
    border-color: rgba(239, 68, 68, 0.45);
    color: #fca5a5;
  }

  .dice-apply-row {
    display: flex;
    gap: 0.35rem;
    margin-top: 0.15rem;
  }
  .dice-apply-btn {
    flex: 1;
    border: 1px solid #334155;
    border-radius: 5px;
    background: #0f172a;
    color: #e2e8f0;
    padding: 0.22rem 0.4rem;
    font-size: 0.72rem;
    font-weight: 600;
    cursor: pointer;
  }
  .dice-apply-btn.dmg:hover:not(:disabled) {
    background: rgba(220, 38, 38, 0.22);
    border-color: #ef4444;
    color: #fca5a5;
  }
  .dice-apply-btn.heal:hover:not(:disabled) {
    background: rgba(22, 163, 74, 0.22);
    border-color: #22c55e;
    color: #86efac;
  }
  .dice-apply-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .turn-timer-bar {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.35rem 0.75rem;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
    font-size: 0.74rem;
    color: #cbd5e1;
  }
  .timer-select-wrap {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    flex: 1;
    min-width: 0;
  }
  .timer-select-wrap span {
    white-space: nowrap;
  }
  .timer-select-wrap select {
    padding: 0.18rem 0.35rem;
    font-size: 0.74rem;
    width: auto;
  }
  .timer-countdown {
    font-family: monospace;
    font-weight: 700;
    font-size: 0.82rem;
    padding: 0.12rem 0.4rem;
    border-radius: 5px;
    background: #1e293b;
    color: #38bdf8;
  }
  .timer-countdown.warn {
    color: #fbbf24;
    background: rgba(245, 158, 11, 0.16);
  }
  .timer-countdown.expired {
    color: #f87171;
    background: rgba(239, 68, 68, 0.2);
  }
  .timer-icon-btn {
    background: #1e293b;
    border: 1px solid #334155;
    color: #cbd5e1;
    border-radius: 5px;
    padding: 0.14rem 0.35rem;
    font-size: 0.72rem;
    cursor: pointer;
  }
  .timer-icon-btn:hover {
    background: #334155;
  }

  :global(.layout.light-theme) .tool-context-bar {
    background: rgba(255, 255, 255, 0.94);
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .ctx-name {
    color: #1d4ed8;
  }
  :global(.layout.light-theme) .ctx-check {
    color: #334155;
  }
  :global(.layout.light-theme) .ctx-btn,
  :global(.layout.light-theme) .dice-apply-btn,
  :global(.layout.light-theme) .timer-icon-btn {
    background: #f1f5f9;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .turn-timer-bar {
    background: #f8fafc;
    border-color: #cbd5e1;
    color: #334155;
  }

  @media (max-width: 900px) {
    .topbar {
      padding: 0.3rem 0.45rem;
      row-gap: 0.28rem;
    }
    .btn-back-hub .back-label {
      display: none;
    }
    .brand strong {
      max-width: 90px;
    }
    .menu-bar {
      justify-content: flex-start;
      gap: 0.18rem;
    }
    .workspace {
      flex-direction: column;
    }
    .board-pane {
      min-height: 45vh;
    }
    .chat-form button.chat-clear-btn {
    background: #1e293b;
    border: 1px solid #334155;
    padding: 0.35rem 0.5rem;
  }
  .sidebar {
      width: 100%;
      min-width: 0;
      flex: 0 0 auto;
      max-height: 42vh;
      border-left: none;
      border-top: 1px solid #1e293b;
      transition: none;
    }
    .cam3d-hud {
      width: 180px;
      top: 0.4rem;
      right: 0.4rem;
    }
  }
</style>
