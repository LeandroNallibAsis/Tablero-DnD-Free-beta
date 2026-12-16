<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { Application, Circle, Container, Graphics, Sprite, Text, Texture } from 'pixi.js';
  import { sanitizeMediaUrl } from '../lib/security';
  import {
    BOARD_MAX_ZOOM,
    BOARD_MIN_ZOOM,
    BOARD_ZOOM_STEP,
    cancelTemporaryInteraction,
    canControlTokenInClient,
    clampBoardZoom,
    computeFitCamera,
    isTokenOwnedByPlayer,
    shouldRebuildTokenSprite,
    type TemporaryInteractionState,
  } from '../lib/board2d';
  import {
    createEmptyFogMemoryState,
    type ClientFogMemoryState,
  } from '../lib/fogMemory';
  import {
    LAYER_RENDER_ORDER,
    type AmbientLight,
    type AmbientSettings,
    type DrawPoint,
    type FogMemoryShape,
    type FogReveal,
    type GridConfig,
    type LayerConfig,
    type MapDrawing,
    type MapPin,
    type MapPing,
    type MapProp,
    type PinnedTemplate,
    type SpawnZone,
    type TemplateKind,
    type Token,
    type TokenLayer,
    type TokenMove,
    type Wall,
    type WallKind,
    type WeatherType,
  } from '../lib/protocol';

  export type BoardTool =
    | 'select'
    | 'ruler'
    | 'circle'
    | 'cone'
    | 'cube'
    | 'line_aoe'
    | 'ping'
    | 'fog_reveal'
    | 'wall'
    | 'door'
    | 'secret_door'
    | 'window'
    | 'draw_free'
    | 'draw_text'
    | 'pin'
    | 'spawn_zone';

  interface Props {
    sceneId: string;
    tokens: Token[];
    mapUrl: string | null;
    grid: GridConfig;
    tool: BoardTool;
    pinTemplates: boolean;
    drawColor: string;
    drawLayer: TokenLayer;
    activeLayer?: TokenLayer;
    layersState?: Record<string, LayerConfig>;
    isGm: boolean;
    userName: string;
    playerId?: string | null;
    selectedTokenId: string | null;
    selectedTokenIds?: string[];
    activeTurnId: string | null;
    latestPing: MapPing | null;
    fogEnabled: boolean;
    fogExplorer: boolean;
    fogResetSeq: number;
    fogReveals: FogReveal[];
    fogMemory?: ClientFogMemoryState;
    isPreviewAsPlayer?: boolean;
    walls: Wall[];
    selectedWallId?: string | null;
    templates: PinnedTemplate[];
    drawings: MapDrawing[];
    props?: MapProp[];
    pins?: MapPin[];
    weather: WeatherType;
    ambientLight?: AmbientLight;
    ambience?: AmbientSettings;
    lightningSeq?: number;
    view3D?: boolean;
    tiltDeg?: number;
    yawDeg?: number;
    standees3D?: boolean;
    graphicsQuality?: 'low' | 'medium' | 'high';
    cameraFocus?: { id: number; x: number; y: number; zoom?: number } | null;
    showMovementTrail?: boolean;
    cameraLocked?: boolean;
    spawnZone?: SpawnZone | null;
    onSetSpawnZone?: (x: number, y: number) => void;
    onSelectToken: (id: string | null) => void;
    onSelectTokens?: (ids: string[]) => void;
    onMoveToken: (id: string, x: number, y: number) => void;
    onMoveTokens?: (moves: TokenMove[]) => void;
    onMoveProp?: (prop: MapProp) => void;
    onClickPin?: (pin: MapPin) => void;
    onRequestPin?: (x: number, y: number) => void;
    onViewportCenterChange?: (x: number, y: number, zoom: number) => void;
    onBlockedMove?: () => void;
    onUnauthorizedDrag?: (label: string) => void;
    onPingMap: (x: number, y: number) => void;
    onRevealFog: (x: number, y: number, r: number) => void;
    onAddWall: (
      x1: number,
      y1: number,
      x2: number,
      y2: number,
      kind: WallKind,
      options?: { locked?: boolean; secret?: boolean }
    ) => void;
    onToggleDoor: (id: string) => void;
    onSelectWall?: (id: string | null) => void;
    onAddTemplate: (tpl: {
      kind: TemplateKind;
      x1: number;
      y1: number;
      x2: number;
      y2: number;
      color: string;
      label: string;
    }) => void;
    onAddDrawing: (drw: {
      kind: 'freehand' | 'text';
      points: DrawPoint[];
      x: number;
      y: number;
      text: string;
      color: string;
      layer: TokenLayer;
    }) => void;
    onRequestTextDrawing: (x: number, y: number) => void;
    onMapError?: (msg: string) => void;
  }

  let {
    sceneId,
    tokens,
    mapUrl,
    grid,
    tool,
    pinTemplates,
    drawColor,
    drawLayer,
    activeLayer = 'tokens',
    layersState = {},
    isGm,
    userName,
    playerId = null,
    selectedTokenId,
    selectedTokenIds = [],
    activeTurnId,
    latestPing,
    fogEnabled,
    fogExplorer,
    fogResetSeq,
    fogReveals,
    fogMemory = createEmptyFogMemoryState(),
    isPreviewAsPlayer = false,
    walls,
    selectedWallId = null,
    templates,
    drawings,
    props = [],
    pins = [],
    weather,
    ambientLight = 'day',
    ambience,
    lightningSeq = 0,
    view3D = false,
    tiltDeg = 48,
    yawDeg = 0,
    standees3D = true,
    graphicsQuality = 'high',
    cameraFocus = null,
    showMovementTrail = false,
    cameraLocked = false,
    spawnZone = null,
    onSetSpawnZone,
    onSelectToken,
    onSelectTokens,
    onMoveToken,
    onMoveTokens,
    onMoveProp,
    onClickPin,
    onRequestPin,
    onViewportCenterChange,
    onBlockedMove,
    onUnauthorizedDrag,
    onPingMap,
    onRevealFog,
    onAddWall,
    onToggleDoor,
    onSelectWall,
    onAddTemplate,
    onAddDrawing,
    onRequestTextDrawing,
    onMapError,
  }: Props = $props();

  let containerEl: HTMLDivElement;
  let app: Application | null = null;
  let bgHitLayer: Container | null = null;
  let cameraTiltLayer: Container | null = null;
  let worldLayer: Container | null = null;
  let mapLayer: Container | null = null;
  let gridGraphics: Graphics | null = null;
  let layerContainers: Partial<Record<TokenLayer, Container>> = {};
  let propBoxes: Container[] = [];
  let templatesLayer: Container | null = null;
  let drawingsLayer: Container | null = null;
  let trailGraphics: Graphics | null = null;
  let spawnZoneLayer: Container | null = null;
  let dmLayer: Container | null = null;
  let wallGraphics: Graphics | null = null;
  let doorControlsLayer: Container | null = null;
  let pinsLayer: Container | null = null;
  let vfxLayer: Container | null = null;
  let fogLayer: Container | null = null;
  let ambientGraphics: Graphics | null = null;
  let rulerLayer: Container | null = null;
  let weatherGraphics: Graphics | null = null;

  let currentMapSprite: Sprite | null = null;
  let loadedMapUrl: string | null = null;
  let lastPingId = 0;
  let lastCameraFocusId = 0;
  let trackedSceneId = '';
  let trackedResetSeq = 0;
  let renderedMemorySceneId = '';
  let renderedMemoryRevision = -1;
  let renderedMemoryCount = 0;
  let lightningAlpha = 0;
  let lightningCooldown = 3.5;

  let fogCanvas: HTMLCanvasElement | null = null;
  let fogCtx: CanvasRenderingContext2D | null = null;
  let exploredCanvas: HTMLCanvasElement | null = null;
  let exploredCtx: CanvasRenderingContext2D | null = null;
  let fogTexture: Texture | null = null;
  let fogSprite: Sprite | null = null;

  interface TokenEntry {
    container: Container;
    standeeGroup: Container;
    baseGraphics: Graphics;
    size: number;
    color: string;
    display2d: 'circle' | 'image';
    gridSize: number;
    hasAvatar: boolean;
    layer: TokenLayer;
    display3d: 'standee' | 'flat' | 'model3d';
    radius: number;
    lightGraphics: Graphics;
    auraGraphics: Graphics;
    facingGraphics: Graphics;
    hpBarFill: Graphics;
    conditionsGraphics: Graphics;
    labelText: Text;
    avatarContainer: Container;
    loadedAvatar: string | null;
  }

  const tokenSprites = new Map<string, TokenEntry>();

  interface ActivePingAnim {
    group: Container;
    ring: Graphics;
    color: string;
    elapsed: number;
  }
  const activePings: ActivePingAnim[] = [];

  interface WeatherParticle {
    x: number;
    y: number;
    speed: number;
    size: number;
    drift: number;
  }
  const particles: WeatherParticle[] = Array.from({ length: 80 }, () => ({
    x: Math.random() * 1920,
    y: Math.random() * 1080,
    speed: 0.5 + Math.random(),
    size: 1.5 + Math.random() * 2.5,
    drift: (Math.random() - 0.5) * 0.6,
  }));

  let draggingProp: {
    prop: MapProp;
    container: Container;
    ox: number;
    oy: number;
    originX: number;
    originY: number;
  } | null = null;
  let draggingId: string | null = null;
  let dragOffset = { x: 0, y: 0 };
  let dragOriginWorld = { x: 0, y: 0 };
  let groupDragOrigins = new Map<string, { x: number; y: number }>();

  let isBoxSelecting = false;
  let boxStart = { x: 0, y: 0 };
  let boxEnd = { x: 0, y: 0 };

  let isPanning = false;
  let panStart = { x: 0, y: 0 };
  let panStartCam = { x: 420, y: 320 };
  let camX = 420;
  let camY = 320;
  let camZoom = 1;
  let camZoomPct = $state(100);
  let isDestroyed = false;
  let resizeObserver: ResizeObserver | null = null;

  let isMeasuring = false;
  let activeMeasureTool: Exclude<BoardTool, 'select' | 'ping' | 'draw_text' | 'pin' | 'spawn_zone'> =
    'ruler';
  let rulerStart = { x: 0, y: 0 };
  let rulerEnd = { x: 0, y: 0 };
  let lastMeasureLabel = '';
  let freehandPoints: DrawPoint[] = [];
  let rulerGraphics: Graphics | null = null;
  let rulerLabel: Text | null = null;

  const WORLD_SIZE = 3000;
  const FOG_SCALE = 2;
  const MIN_ZOOM = BOARD_MIN_ZOOM;
  const MAX_ZOOM = BOARD_MAX_ZOOM;

  const CONDITION_COLORS: Record<string, number> = {
    Concentración: 0x38bdf8,
    Envenenado: 0x22c55e,
    Derribado: 0xf59e0b,
    Invisible: 0xa855f7,
    Aturdido: 0xeab308,
    Fuego: 0xef4444,
  };

  onMount(async () => {
    const pixiApp = new Application();
    const res =
      graphicsQuality === 'low'
        ? 1
        : graphicsQuality === 'medium'
          ? Math.min(1.5, window.devicePixelRatio || 1)
          : window.devicePixelRatio || 1;
    await pixiApp.init({
      resizeTo: containerEl,
      backgroundColor: 0x0f172a,
      antialias: graphicsQuality !== 'low',
      autoDensity: true,
      resolution: res,
    });
    if (isDestroyed || !containerEl) {
      pixiApp.destroy(true, { children: true });
      return;
    }
    containerEl.appendChild(pixiApp.canvas);
    app = pixiApp;

    bgHitLayer = new Container();
    bgHitLayer.eventMode = 'static';
    bgHitLayer.hitArea = pixiApp.screen;
    pixiApp.stage.addChild(bgHitLayer);

    cameraTiltLayer = new Container();
    pixiApp.stage.addChild(cameraTiltLayer);

    worldLayer = new Container();
    cameraTiltLayer.addChild(worldLayer);

    // 1. Mapa
    mapLayer = new Container();
    mapLayer.eventMode = 'none';
    mapLayer.interactiveChildren = false;
    worldLayer.addChild(mapLayer);

    // 2. Rejilla
    gridGraphics = new Graphics();
    gridGraphics.eventMode = 'none';
    worldLayer.addChild(gridGraphics);
    redrawGrid(grid);

    // 3. Plantillas y dibujos base
    templatesLayer = new Container();
    templatesLayer.eventMode = 'none';
    templatesLayer.interactiveChildren = false;
    worldLayer.addChild(templatesLayer);

    drawingsLayer = new Container();
    drawingsLayer.eventMode = 'none';
    drawingsLayer.interactiveChildren = false;
    worldLayer.addChild(drawingsLayer);

    trailGraphics = new Graphics();
    trailGraphics.eventMode = 'none';
    worldLayer.addChild(trailGraphics);

    spawnZoneLayer = new Container();
    spawnZoneLayer.eventMode = 'none';
    spawnZoneLayer.interactiveChildren = false;
    worldLayer.addChild(spawnZoneLayer);

    // 4. 7 Capas ordenadas de escena y tokens (Suelo -> Mobiliario -> Rivales -> Personajes -> Entorno -> Tejados -> Oculta)
    layerContainers = {};
    for (const lid of LAYER_RENDER_ORDER) {
      const c = new Container();
      c.sortableChildren = true;
      worldLayer.addChild(c);
      layerContainers[lid] = c;
    }
    dmLayer = layerContainers.gm ?? null;
    applyLayersVisibility(isGm, activeLayer, layersState);

    // 7. Pings VFX
    vfxLayer = new Container();
    vfxLayer.eventMode = 'none';
    vfxLayer.interactiveChildren = false;
    worldLayer.addChild(vfxLayer);

    // 8. Niebla de Guerra + Memoria de Exploración
    fogLayer = new Container();
    fogLayer.eventMode = 'none';
    fogLayer.interactiveChildren = false;
    worldLayer.addChild(fogLayer);

    fogCanvas = document.createElement('canvas');
    fogCanvas.width = WORLD_SIZE / FOG_SCALE;
    fogCanvas.height = WORLD_SIZE / FOG_SCALE;
    fogCtx = fogCanvas.getContext('2d');

    exploredCanvas = document.createElement('canvas');
    exploredCanvas.width = WORLD_SIZE / FOG_SCALE;
    exploredCanvas.height = WORLD_SIZE / FOG_SCALE;
    exploredCtx = exploredCanvas.getContext('2d');

    fogTexture = Texture.from(fogCanvas);
    fogSprite = new Sprite(fogTexture);
    fogSprite.eventMode = 'none';
    fogSprite.scale.set(FOG_SCALE);
    fogSprite.visible = false;
    fogLayer.addChild(fogSprite);

    // 9. Luz Ambiental (Día / Atardecer / Noche / Oscuridad)
    ambientGraphics = new Graphics();
    ambientGraphics.eventMode = 'none';
    worldLayer.addChild(ambientGraphics);
    redrawAmbient(ambientLight);

    // 10. Muros (vista DM) + Botones interactivos de Puertas
    wallGraphics = new Graphics();
    wallGraphics.eventMode = 'none';
    wallGraphics.visible = isGm;
    worldLayer.addChild(wallGraphics);

    doorControlsLayer = new Container();
    worldLayer.addChild(doorControlsLayer);

    pinsLayer = new Container();
    worldLayer.addChild(pinsLayer);

    // 10. Regla / Vista previa de trazado
    rulerLayer = new Container();
    rulerLayer.eventMode = 'none';
    rulerLayer.interactiveChildren = false;
    worldLayer.addChild(rulerLayer);
    rulerGraphics = new Graphics();
    rulerLabel = new Text({
      text: '',
      style: {
        fontFamily: 'system-ui, sans-serif',
        fontSize: 13,
        fill: 0xfef08a,
        fontWeight: 'bold',
        stroke: { color: 0x020617, width: 4 },
      },
    });
    rulerLabel.visible = false;
    rulerLayer.addChild(rulerGraphics, rulerLabel);

    // 11. Clima
    weatherGraphics = new Graphics();
    weatherGraphics.eventMode = 'none';
    pixiApp.stage.addChild(weatherGraphics);

    pixiApp.ticker.add((ticker) => {
      const dt = ticker.deltaMS / 1000;
      for (let i = activePings.length - 1; i >= 0; i--) {
        const p = activePings[i];
        p.elapsed += dt;
        const progress = p.elapsed / 1.3;
        if (progress >= 1) {
          vfxLayer?.removeChild(p.group);
          p.group.destroy({ children: true });
          activePings.splice(i, 1);
          continue;
        }
        const radius = 8 + progress * 56;
        p.ring.clear();
        p.ring
          .circle(0, 0, radius)
          .stroke({ width: 3.5 * (1 - progress * 0.5), color: p.color, alpha: 1 - progress });
        p.group.alpha = 1 - Math.pow(progress, 2);
      }

      updateWeather(dt, pixiApp.screen.width, pixiApp.screen.height);
    });

    pixiApp.stage.eventMode = 'static';
    pixiApp.stage.hitArea = pixiApp.screen;

    pixiApp.renderer.on('resize', () => {
      if (bgHitLayer) {
        bgHitLayer.hitArea = pixiApp.screen;
      }
      if (pixiApp) {
        pixiApp.stage.hitArea = pixiApp.screen;
      }
      applyCameraTransform();
    });

    if (typeof ResizeObserver !== 'undefined') {
      resizeObserver = new ResizeObserver(() => {
        syncCanvasSize();
      });
      resizeObserver.observe(containerEl);
    }

    pixiApp.stage.on('pointerdown', (e) => {
      if (!worldLayer) return;

      if (e.button === 2 || e.button === 1) {
        if (cameraLocked && !isGm) return;
        isPanning = true;
        panStart = { x: e.global.x, y: e.global.y };
        panStartCam = { x: camX, y: camY };
        return;
      }

      if (e.button !== 0) return;

      const localPos = worldLayer.toLocal(e.global);

      if (tool === 'spawn_zone') {
        const gs = Math.max(20, grid.size || 50);
        const sx = Math.round((localPos.x - grid.offset_x - gs / 2) / gs) * gs + gs / 2 + grid.offset_x;
        const sy = Math.round((localPos.y - grid.offset_y - gs / 2) / gs) * gs + gs / 2 + grid.offset_y;
        onSetSpawnZone?.(sx, sy);
        return;
      }

      if (tool === 'ping' || e.altKey) {
        onPingMap(localPos.x, localPos.y);
        return;
      }

      if (tool === 'draw_text') {
        onRequestTextDrawing(localPos.x, localPos.y);
        return;
      }

      if (tool === 'pin') {
        onRequestPin?.(localPos.x, localPos.y);
        return;
      }

      if (tool === 'select' && e.shiftKey) {
        isBoxSelecting = true;
        boxStart = { x: localPos.x, y: localPos.y };
        boxEnd = { x: localPos.x, y: localPos.y };
        return;
      }

      if (tool !== 'select' || e.ctrlKey) {
        isMeasuring = true;
        activeMeasureTool = tool !== 'select' ? tool : 'ruler';
        const isBarrier =
          activeMeasureTool === 'wall' ||
          activeMeasureTool === 'door' ||
          activeMeasureTool === 'secret_door' ||
          activeMeasureTool === 'window';
        const startX =
          isBarrier && !e.ctrlKey ? Math.round(localPos.x / 25) * 25 : localPos.x;
        const startY =
          isBarrier && !e.ctrlKey ? Math.round(localPos.y / 25) * 25 : localPos.y;
        rulerStart = { x: startX, y: startY };
        rulerEnd = { x: startX, y: startY };
        freehandPoints = activeMeasureTool === 'draw_free' ? [{ x: startX, y: startY }] : [];
        drawMeasurement(startX, startY);
        return;
      }

      if (!draggingId) {
        onSelectToken(null);
        onSelectTokens?.([]);
        if (!cameraLocked || isGm) {
          isPanning = true;
          panStart = { x: e.global.x, y: e.global.y };
          panStartCam = { x: camX, y: camY };
        }
      }
    });

    pixiApp.stage.on('pointermove', (e) => {
      if (!worldLayer) return;

      if (isBoxSelecting) {
        const localPos = worldLayer.toLocal(e.global);
        boxEnd = { x: localPos.x, y: localPos.y };
        if (rulerGraphics) {
          rulerGraphics.clear();
          const rx = Math.min(boxStart.x, boxEnd.x);
          const ry = Math.min(boxStart.y, boxEnd.y);
          const rw = Math.abs(boxEnd.x - boxStart.x);
          const rh = Math.abs(boxEnd.y - boxStart.y);
          rulerGraphics
            .rect(rx, ry, rw, rh)
            .fill({ color: 0x38bdf8, alpha: 0.16 })
            .stroke({ width: 1.5, color: 0x38bdf8 });
        }
        return;
      }

      if (isMeasuring) {
        const localPos = worldLayer.toLocal(e.global);
        const isBarrier =
          activeMeasureTool === 'wall' ||
          activeMeasureTool === 'door' ||
          activeMeasureTool === 'secret_door' ||
          activeMeasureTool === 'window';
        const endX =
          isBarrier && !e.ctrlKey ? Math.round(localPos.x / 25) * 25 : localPos.x;
        const endY =
          isBarrier && !e.ctrlKey ? Math.round(localPos.y / 25) * 25 : localPos.y;
        rulerEnd = { x: endX, y: endY };

        if (activeMeasureTool === 'draw_free') {
          const prev = freehandPoints[freehandPoints.length - 1];
          if (!prev || Math.hypot(endX - prev.x, endY - prev.y) >= 6) {
            freehandPoints.push({ x: endX, y: endY });
          }
        }
        drawMeasurement(endX, endY);
        return;
      }

      if (draggingProp) {
        const localPos = worldLayer.toLocal(e.global);
        draggingProp.container.x = localPos.x - draggingProp.ox;
        draggingProp.container.y = localPos.y - draggingProp.oy;
        return;
      }

      if (draggingId) {
        const entry = tokenSprites.get(draggingId);
        if (!entry) return;
        const localPos = worldLayer.toLocal(e.global);
        const newX = localPos.x - dragOffset.x;
        const newY = localPos.y - dragOffset.y;
        const dx = newX - dragOriginWorld.x;
        const dy = newY - dragOriginWorld.y;
        entry.container.x = newX;
        entry.container.y = newY;
        if (groupDragOrigins.size > 1) {
          for (const [gid, orig] of groupDragOrigins.entries()) {
            if (gid === draggingId) continue;
            const gEntry = tokenSprites.get(gid);
            if (gEntry) {
              gEntry.container.x = orig.x + dx;
              gEntry.container.y = orig.y + dy;
            }
          }
        }
      } else if (isPanning) {
        const sdx = e.global.x - panStart.x;
        const sdy = (e.global.y - panStart.y) / getTiltScaleY();
        const yawRad = view3D ? (yawDeg * Math.PI) / 180 : 0;
        const cos = Math.cos(-yawRad);
        const sin = Math.sin(-yawRad);
        const wx = (sdx * cos - sdy * sin) / camZoom;
        const wy = (sdx * sin + sdy * cos) / camZoom;
        camX = panStartCam.x - wx;
        camY = panStartCam.y - wy;
        applyCameraTransform();
      }
    });

    const stopInteraction = () => {
      if (isPanning) {
        isPanning = false;
        emitViewportCenter();
      }

      if (isBoxSelecting) {
        isBoxSelecting = false;
        clearPreviewOverlay();
        const minX = Math.min(boxStart.x, boxEnd.x);
        const maxX = Math.max(boxStart.x, boxEnd.x);
        const minY = Math.min(boxStart.y, boxEnd.y);
        const maxY = Math.max(boxStart.y, boxEnd.y);
        if (maxX - minX >= 6 && maxY - minY >= 6) {
          const matched = tokens
            .filter(
              (t) =>
                isTokenVisibleInView(t, isGm, activeLayer, layersState) &&
                !isLayerLocked(t.layer, layersState) &&
                canControlToken(t) &&
                t.x >= minX &&
                t.x <= maxX &&
                t.y >= minY &&
                t.y <= maxY
            )
            .map((t) => t.id);
          onSelectTokens?.(matched);
          onSelectToken(matched[0] ?? null);
        }
        return;
      }

      if (isMeasuring) {
        isMeasuring = false;
        const dist = Math.hypot(rulerEnd.x - rulerStart.x, rulerEnd.y - rulerStart.y);

        if (activeMeasureTool === 'fog_reveal') {
          const r = Math.max(25, dist);
          onRevealFog(rulerStart.x, rulerStart.y, r);
        } else if (
          activeMeasureTool === 'wall' ||
          activeMeasureTool === 'door' ||
          activeMeasureTool === 'secret_door' ||
          activeMeasureTool === 'window'
        ) {
          if (dist >= 10) {
            if (activeMeasureTool === 'secret_door') {
              onAddWall(rulerStart.x, rulerStart.y, rulerEnd.x, rulerEnd.y, 'door', {
                secret: true,
              });
            } else {
              onAddWall(
                rulerStart.x,
                rulerStart.y,
                rulerEnd.x,
                rulerEnd.y,
                activeMeasureTool
              );
            }
          }
        } else if (activeMeasureTool === 'draw_free') {
          if (freehandPoints.length >= 2) {
            onAddDrawing({
              kind: 'freehand',
              points: [...freehandPoints],
              x: 0,
              y: 0,
              text: '',
              color: drawColor,
              layer: isGm ? drawLayer : 'tokens',
            });
          }
          freehandPoints = [];
        } else if (
          pinTemplates &&
          (activeMeasureTool === 'circle' ||
            activeMeasureTool === 'cone' ||
            activeMeasureTool === 'cube' ||
            activeMeasureTool === 'line_aoe') &&
          dist >= 12
        ) {
          const defaultColors: Record<TemplateKind, string> = {
            circle: '#38bdf8',
            cone: '#f97316',
            cube: '#a855f7',
            line_aoe: '#eab308',
          };
          onAddTemplate({
            kind: activeMeasureTool,
            x1: rulerStart.x,
            y1: rulerStart.y,
            x2: rulerEnd.x,
            y2: rulerEnd.y,
            color: defaultColors[activeMeasureTool],
            label: lastMeasureLabel,
          });
        }

        clearPreviewOverlay();
      }

      if (draggingProp) {
        const moved = {
          ...draggingProp.prop,
          x: draggingProp.container.x,
          y: draggingProp.container.y,
        };
        draggingProp = null;
        onMoveProp?.(moved);
        return;
      }

      if (!draggingId) return;
      const id = draggingId;
      const entry = tokenSprites.get(id);
      draggingId = null;

      if (entry) {
        const gs = Math.max(20, grid.size || 50);
        const halfSpan = (entry.size * gs) / 2;
        const snapMode = grid.snap_mode ?? 'center';
        let snappedX = entry.container.x;
        let snappedY = entry.container.y;
        if (snapMode === 'corners') {
          const step = gs / 2;
          snappedX =
            Math.round((entry.container.x - grid.offset_x - halfSpan) / step) * step +
            halfSpan +
            grid.offset_x;
          snappedY =
            Math.round((entry.container.y - grid.offset_y - halfSpan) / step) * step +
            halfSpan +
            grid.offset_y;
        } else if (snapMode !== 'free') {
          snappedX =
            Math.round((entry.container.x - grid.offset_x - halfSpan) / gs) * gs +
            halfSpan +
            grid.offset_x;
          snappedY =
            Math.round((entry.container.y - grid.offset_y - halfSpan) / gs) * gs +
            halfSpan +
            grid.offset_y;
        }

        // Colisión contra muros, ventanas y puertas cerradas para jugadores (!isGm)
        if (!isGm && isMovementBlocked(dragOriginWorld.x, dragOriginWorld.y, snappedX, snappedY)) {
          entry.container.x = dragOriginWorld.x;
          entry.container.y = dragOriginWorld.y;
          for (const [gid, orig] of groupDragOrigins.entries()) {
            const gEntry = tokenSprites.get(gid);
            if (gEntry) {
              gEntry.container.x = orig.x;
              gEntry.container.y = orig.y;
            }
          }
          groupDragOrigins.clear();
          onBlockedMove?.();
          return;
        }

        const deltaX = snappedX - dragOriginWorld.x;
        const deltaY = snappedY - dragOriginWorld.y;
        entry.container.x = snappedX;
        entry.container.y = snappedY;

        if (groupDragOrigins.size > 1 && onMoveTokens) {
          const moves: TokenMove[] = [];
          for (const [gid, orig] of groupDragOrigins.entries()) {
            const gEntry = tokenSprites.get(gid);
            const tx = orig.x + deltaX;
            const ty = orig.y + deltaY;
            if (gEntry) {
              gEntry.container.x = tx;
              gEntry.container.y = ty;
            }
            moves.push({ id: gid, x: tx, y: ty });
          }
          groupDragOrigins.clear();
          onMoveTokens(moves);
        } else {
          groupDragOrigins.clear();
          onMoveToken(id, snappedX, snappedY);
        }
      } else {
        groupDragOrigins.clear();
      }
    };

    pixiApp.stage.on('pointerup', stopInteraction);
    pixiApp.stage.on('pointerupoutside', stopInteraction);

    trackedSceneId = sceneId;
    trackedResetSeq = fogResetSeq;
    syncMap(mapUrl);
    redrawTemplates(templates);
    redrawDrawings(drawings, isGm);
    redrawProps(props, isGm);
    redrawPins(pins, isGm);
    redrawTrails(tokens, showMovementTrail, isGm);
    redrawSpawnZone(spawnZone, isGm);
    syncTokens(tokens, selectedTokenId, selectedTokenIds, activeTurnId);
    redrawWallsAndDoors(walls, isGm);
    redrawFog(
      fogEnabled,
      fogExplorer,
      fogReveals,
      fogMemory,
      walls,
      tokens,
      props,
      isGm,
      isPreviewAsPlayer,
      playerId,
      sceneId,
      fogResetSeq
    );
    camX = Math.max(200, pixiApp.screen.width / 2);
    camY = Math.max(180, pixiApp.screen.height / 2);
    applyCameraTransform();
    redrawAmbient(ambientLight);
  });

  function segmentsIntersect(
    ax: number,
    ay: number,
    bx: number,
    by: number,
    cx: number,
    cy: number,
    dx: number,
    dy: number
  ): boolean {
    const ccw = (p1x: number, p1y: number, p2x: number, p2y: number, p3x: number, p3y: number) =>
      (p3y - p1y) * (p2x - p1x) > (p2y - p1y) * (p3x - p1x);
    return (
      ccw(ax, ay, cx, cy, dx, dy) !== ccw(bx, by, cx, cy, dx, dy) &&
      ccw(ax, ay, bx, by, cx, cy) !== ccw(ax, ay, bx, by, dx, dy)
    );
  }

  function isMovementBlocked(x1: number, y1: number, x2: number, y2: number): boolean {
    if (Math.hypot(x2 - x1, y2 - y1) < 1) return false;
    for (const w of walls) {
      const kind = w.kind ?? 'wall';
      // Puerta abierta permite el paso; muro, ventana y puerta cerrada bloquean paso
      if (kind === 'door' && w.open) continue;
      if (segmentsIntersect(x1, y1, x2, y2, w.x1, w.y1, w.x2, w.y2)) {
        return true;
      }
    }
    return false;
  }

  function getTiltScaleY(): number {
    if (!view3D) return 1;
    const rad = (Math.min(64, Math.max(15, tiltDeg)) * Math.PI) / 180;
    return Math.max(0.42, Math.cos(rad));
  }

  function clearPreviewOverlay() {
    rulerGraphics?.clear();
    if (rulerLabel) rulerLabel.visible = false;
  }

  export function cancelActiveInteraction(): boolean {
    const snapshot: TemporaryInteractionState<MapProp, Container> = {
      isMeasuring,
      isBoxSelecting,
      isPanning,
      draggingId,
      draggingProp,
      dragOriginWorld,
      groupDragOrigins,
      freehandPoints,
      lastMeasureLabel,
    };
    const canceled = cancelTemporaryInteraction(snapshot, {
      getTokenContainer: (id) => tokenSprites.get(id)?.container,
      clearPreview: clearPreviewOverlay,
      onCancelPan: () => {
        camX = panStartCam.x;
        camY = panStartCam.y;
        applyCameraTransform();
        emitViewportCenter();
      },
    });
    isMeasuring = snapshot.isMeasuring;
    isBoxSelecting = snapshot.isBoxSelecting;
    isPanning = snapshot.isPanning;
    draggingId = snapshot.draggingId;
    draggingProp = snapshot.draggingProp;
    freehandPoints = snapshot.freehandPoints as DrawPoint[];
    lastMeasureLabel = snapshot.lastMeasureLabel;
    return canceled;
  }

  function applyCameraTransform() {
    if (!cameraTiltLayer || !worldLayer || !app) return;
    const tiltY = getTiltScaleY();
    const yawRad = view3D ? (yawDeg * Math.PI) / 180 : 0;

    cameraTiltLayer.x = app.screen.width / 2;
    cameraTiltLayer.y = app.screen.height / 2;
    cameraTiltLayer.scale.set(1, tiltY);

    worldLayer.pivot.set(camX, camY);
    worldLayer.scale.set(camZoom);
    worldLayer.rotation = yawRad;
    worldLayer.position.set(0, 0);
    camZoomPct = Math.round(camZoom * 100);

    updateAllToken3DTransforms();
  }

  function syncCanvasSize() {
    if (!app || !containerEl || isDestroyed) return;
    const width = Math.floor(containerEl.clientWidth);
    const height = Math.floor(containerEl.clientHeight);
    if (width <= 0 || height <= 0) return;
    if (
      Math.abs(app.screen.width - width) >= 1 ||
      Math.abs(app.screen.height - height) >= 1
    ) {
      app.renderer.resize(width, height);
    }
    if (bgHitLayer) {
      bgHitLayer.hitArea = app.screen;
    }
    app.stage.hitArea = app.screen;
    applyCameraTransform();
  }

  function zoomBy(factor: number) {
    if (cameraLocked && !isGm) return;
    if (!app) return;
    const nextZoom = clampBoardZoom(camZoom * factor);
    if (nextZoom === camZoom) return;
    camZoom = nextZoom;
    applyCameraTransform();
    emitViewportCenter();
  }

  function resetZoom100() {
    if (cameraLocked && !isGm) return;
    if (!app) return;
    camZoom = 1;
    applyCameraTransform();
    emitViewportCenter();
  }

  function fitCameraToMap() {
    if (cameraLocked && !isGm) return;
    if (!app) return;

    let bounds: { minX: number; minY: number; maxX: number; maxY: number } | null = null;
    if (currentMapSprite && currentMapSprite.width > 0 && currentMapSprite.height > 0) {
      bounds = {
        minX: currentMapSprite.x,
        minY: currentMapSprite.y,
        maxX: currentMapSprite.x + currentMapSprite.width,
        maxY: currentMapSprite.y + currentMapSprite.height,
      };
    } else {
      const visible = tokens.filter((t) =>
        isTokenVisibleInView(t, isGm, activeLayer, layersState)
      );
      if (visible.length > 0) {
        const gs = Math.max(20, grid.size || 50);
        let minX = Infinity;
        let minY = Infinity;
        let maxX = -Infinity;
        let maxY = -Infinity;
        for (const tok of visible) {
          const half = ((tok.size || 1) * gs) / 2 + gs;
          minX = Math.min(minX, tok.x - half);
          minY = Math.min(minY, tok.y - half);
          maxX = Math.max(maxX, tok.x + half);
          maxY = Math.max(maxY, tok.y + half);
        }
        bounds = { minX, minY, maxX, maxY };
      }
    }

    const fit = computeFitCamera(app.screen.width, app.screen.height, bounds);
    camX = fit.x;
    camY = fit.y;
    camZoom = fit.zoom;
    applyCameraTransform();
    emitViewportCenter();
  }

  function emitViewportCenter() {
    onViewportCenterChange?.(camX, camY, camZoom);
  }

  let lastLightningSeq = 0;

  function redrawAmbient(light: AmbientLight, amb?: AmbientSettings) {
    if (!ambientGraphics) return;
    ambientGraphics.clear();
    if (amb) {
      const tintHex = /^#[0-9a-fA-F]{6}$/.test(amb.light_color || '')
        ? parseInt(amb.light_color.slice(1), 16)
        : 0xffffff;
      if (amb.light_intensity < 0.98) {
        const darkAlpha = Math.min(0.68, Math.max(0.04, (1 - amb.light_intensity) * 0.72));
        ambientGraphics.rect(0, 0, WORLD_SIZE, WORLD_SIZE).fill({ color: 0x020617, alpha: darkAlpha });
      }
      if (tintHex !== 0xffffff) {
        ambientGraphics.rect(0, 0, WORLD_SIZE, WORLD_SIZE).fill({ color: tintHex, alpha: 0.14 });
      }
      if (amb.fog_density > 0.01) {
        const fogAlpha = Math.min(0.45, amb.fog_density * 0.5);
        ambientGraphics.rect(0, 0, WORLD_SIZE, WORLD_SIZE).fill({ color: 0x94a3b8, alpha: fogAlpha });
      }
      if (amb.light_intensity < 0.98 || tintHex !== 0xffffff || amb.fog_density > 0.01) {
        return;
      }
    }
    if (light === 'day') return;
    const cfg: Record<Exclude<AmbientLight, 'day'>, { color: number; alpha: number }> = {
      dusk: { color: 0xf59e0b, alpha: 0.14 },
      night: { color: 0x0f172a, alpha: 0.34 },
      pitch_black: { color: 0x020617, alpha: 0.56 },
    };
    const item = cfg[light];
    if (item) {
      ambientGraphics
        .rect(0, 0, WORLD_SIZE, WORLD_SIZE)
        .fill({ color: item.color, alpha: item.alpha });
    }
  }

  function clearExploredMemory() {
    renderedMemorySceneId = '';
    renderedMemoryRevision = -1;
    renderedMemoryCount = 0;
    if (!exploredCanvas || !exploredCtx) return;
    exploredCtx.clearRect(0, 0, exploredCanvas.width, exploredCanvas.height);
  }

  function paintFogMemoryShape(ctx: CanvasRenderingContext2D, shape: FogMemoryShape) {
    if (shape.kind === 'circle') {
      ctx.beginPath();
      ctx.arc(
        shape.x / FOG_SCALE,
        shape.y / FOG_SCALE,
        shape.r / FOG_SCALE,
        0,
        Math.PI * 2
      );
      ctx.fill();
    } else if (shape.kind === 'polygon' && shape.points.length >= 3) {
      ctx.beginPath();
      ctx.moveTo(shape.points[0].x / FOG_SCALE, shape.points[0].y / FOG_SCALE);
      for (let i = 1; i < shape.points.length; i++) {
        ctx.lineTo(shape.points[i].x / FOG_SCALE, shape.points[i].y / FOG_SCALE);
      }
      ctx.closePath();
      ctx.fill();
    }
  }

  function syncExploredCanvasFromMemory(
    memory: ClientFogMemoryState,
    currentSceneId: string,
    resetSeq: number
  ) {
    if (!exploredCanvas || !exploredCtx) return;
    const needsRebuild =
      currentSceneId !== trackedSceneId ||
      resetSeq !== trackedResetSeq ||
      memory.sceneId !== renderedMemorySceneId ||
      memory.revision < renderedMemoryRevision ||
      memory.shapes.length < renderedMemoryCount;

    if (needsRebuild) {
      trackedSceneId = currentSceneId;
      trackedResetSeq = resetSeq;
      exploredCtx.clearRect(0, 0, exploredCanvas.width, exploredCanvas.height);
      renderedMemorySceneId = memory.sceneId;
      renderedMemoryRevision = memory.revision;
      renderedMemoryCount = 0;
    }

    if (memory.shapes.length > renderedMemoryCount) {
      exploredCtx.globalCompositeOperation = 'source-over';
      exploredCtx.fillStyle = '#ffffff';
      for (let i = renderedMemoryCount; i < memory.shapes.length; i++) {
        paintFogMemoryShape(exploredCtx, memory.shapes[i]);
      }
      renderedMemoryCount = memory.shapes.length;
      renderedMemoryRevision = memory.revision;
      renderedMemorySceneId = memory.sceneId;
    } else if (memory.revision !== renderedMemoryRevision) {
      renderedMemoryRevision = memory.revision;
    }
  }

  function redrawTrails(list: Token[], enabled: boolean, gmMode: boolean) {
    if (!trailGraphics) return;
    trailGraphics.clear();
    if (!enabled) return;
    for (const tok of list) {
      if (!isTokenVisibleInView(tok, gmMode, activeLayer, layersState)) continue;
      const pts = tok.last_trail ?? [];
      if (pts.length < 2) continue;
      for (let i = 0; i < pts.length - 1; i++) {
        const a = pts[i];
        const b = pts[i + 1];
        const dist = Math.hypot(b.x - a.x, b.y - a.y);
        if (dist < 2) continue;
        const steps = Math.max(2, Math.floor(dist / 12));
        for (let s = 0; s < steps; s += 2) {
          const t0 = s / steps;
          const t1 = Math.min(1, (s + 1) / steps);
          trailGraphics
            .moveTo(a.x + (b.x - a.x) * t0, a.y + (b.y - a.y) * t0)
            .lineTo(a.x + (b.x - a.x) * t1, a.y + (b.y - a.y) * t1)
            .stroke({ width: 2.5, color: tok.color || 0x38bdf8, alpha: 0.72 });
        }
      }
      trailGraphics.circle(pts[0].x, pts[0].y, 4.5).fill({ color: tok.color || 0x38bdf8, alpha: 0.75 });
    }
  }

  function redrawSpawnZone(zone: SpawnZone | null, gmMode: boolean) {
    if (!spawnZoneLayer) return;
    while (spawnZoneLayer.children.length > 0) {
      const ch = spawnZoneLayer.removeChildAt(0);
      ch.destroy({ children: true });
    }
    if (!zone || !gmMode) return;
    const g = new Graphics();
    g.circle(zone.x, zone.y, 26)
      .fill({ color: 0x10b981, alpha: 0.16 })
      .stroke({ width: 2, color: 0x34d399, alpha: 0.9 });
    g.moveTo(zone.x - 10, zone.y).lineTo(zone.x + 10, zone.y).stroke({ width: 1.5, color: 0x34d399 });
    g.moveTo(zone.x, zone.y - 10).lineTo(zone.x, zone.y + 10).stroke({ width: 1.5, color: 0x34d399 });
    const txt = new Text({
      text: '📍 Reaparición',
      style: {
        fontFamily: 'system-ui, sans-serif',
        fontSize: 10,
        fill: 0xa7f3d0,
        fontWeight: 'bold',
        stroke: { color: 0x020617, width: 3 },
      },
    });
    txt.anchor.set(0.5, 1);
    txt.x = zone.x;
    txt.y = zone.y - 29;
    spawnZoneLayer.addChild(g, txt);
  }

  function redrawGrid(cfg: GridConfig) {
    if (!gridGraphics) return;
    gridGraphics.clear();
    const gs = Math.max(20, cfg.size || 50);
    const ox = ((cfg.offset_x % gs) + gs) % gs;
    const oy = ((cfg.offset_y % gs) + gs) % gs;
    const alpha = Math.max(0, Math.min(1, cfg.alpha ?? 0.45));
    if (alpha <= 0.01) return;

    for (let x = ox; x <= WORLD_SIZE; x += gs) {
      gridGraphics.moveTo(x, 0).lineTo(x, WORLD_SIZE);
    }
    for (let y = oy; y <= WORLD_SIZE; y += gs) {
      gridGraphics.moveTo(0, y).lineTo(WORLD_SIZE, y);
    }
    gridGraphics.stroke({ width: 1, color: 0x334155, alpha });
  }

  function drawAoEGeometry(
    g: Graphics,
    kind: TemplateKind,
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    color: number | string,
    fillAlpha: number
  ) {
    const dx = x2 - x1;
    const dy = y2 - y1;
    const distPx = Math.hypot(dx, dy);
    const gs = Math.max(20, grid.size || 50);

    if (kind === 'circle') {
      g.circle(x1, y1, distPx)
        .fill({ color, alpha: fillAlpha })
        .stroke({ width: 2.5, color });
      g.circle(x1, y1, 4).fill(color);
    } else if (kind === 'cone') {
      const angle = Math.atan2(dy, dx);
      const halfAngle = Math.atan(0.5);
      if (distPx > 2) {
        g.moveTo(x1, y1)
          .arc(x1, y1, distPx, angle - halfAngle, angle + halfAngle)
          .lineTo(x1, y1)
          .fill({ color, alpha: fillAlpha })
          .stroke({ width: 2.5, color });
      }
      g.circle(x1, y1, 4).fill(color);
    } else if (kind === 'cube') {
      const side = Math.max(Math.abs(dx), Math.abs(dy));
      const rx = dx >= 0 ? x1 : x1 - side;
      const ry = dy >= 0 ? y1 : y1 - side;
      g.rect(rx, ry, side, side)
        .fill({ color, alpha: fillAlpha })
        .stroke({ width: 2.5, color });
      g.circle(x1, y1, 4).fill(color);
    } else if (kind === 'line_aoe') {
      if (distPx > 2) {
        const halfW = gs / 2;
        const nx = (-dy / distPx) * halfW;
        const ny = (dx / distPx) * halfW;
        g.poly([
          x1 + nx,
          y1 + ny,
          x2 + nx,
          y2 + ny,
          x2 - nx,
          y2 - ny,
          x1 - nx,
          y1 - ny,
        ])
          .fill({ color, alpha: fillAlpha })
          .stroke({ width: 2.5, color });
      }
      g.circle(x1, y1, 4).fill(color);
    }
  }

  function normalizeLayer(layer?: string): TokenLayer {
    return LAYER_RENDER_ORDER.includes(layer as TokenLayer) ? (layer as TokenLayer) : 'tokens';
  }

  function isLayerLocked(layer: string | undefined, lState: Record<string, LayerConfig>): boolean {
    return Boolean(lState[normalizeLayer(layer)]?.locked);
  }

  function getLayerDisplay(
    layer: TokenLayer,
    gmMode: boolean,
    currentActive: TokenLayer,
    lState: Record<string, LayerConfig>
  ): { visible: boolean; alpha: number } {
    if (layer === 'gm') {
      return { visible: gmMode, alpha: 0.58 };
    }
    const cfg = lState[layer];
    if (cfg?.hidden) {
      if (!gmMode) return { visible: false, alpha: 1 };
      return { visible: currentActive === layer, alpha: 0.45 };
    }
    return { visible: true, alpha: 1 };
  }

  function isTokenVisibleInView(
    tok: Token,
    gmMode: boolean,
    currentActive: TokenLayer,
    lState: Record<string, LayerConfig>
  ): boolean {
    return getLayerDisplay(normalizeLayer(tok.layer), gmMode, currentActive, lState).visible;
  }

  function applyLayersVisibility(
    gmMode: boolean,
    currentActive: TokenLayer,
    lState: Record<string, LayerConfig>
  ) {
    for (const lid of LAYER_RENDER_ORDER) {
      const container = layerContainers[lid];
      if (!container) continue;
      const disp = getLayerDisplay(lid, gmMode, currentActive, lState);
      container.visible = disp.visible;
      container.alpha = disp.alpha;
    }
  }

  function resolveTokenTeam(tok: Token): string {
    if (tok.team && tok.team.trim()) return tok.team.trim().toLowerCase();
    return tok.layer === 'rivals' || tok.layer === 'gm' ? 'rivals' : 'players';
  }

  function redrawProps(propList: MapProp[], gmMode: boolean) {
    for (const oldBox of propBoxes) {
      oldBox.parent?.removeChild(oldBox);
      oldBox.destroy({ children: true });
    }
    propBoxes = [];

    for (const p of propList) {
      const pLayer = normalizeLayer(p.layer);
      const parent = layerContainers[pLayer];
      if (!parent) continue;
      if (pLayer === 'gm' && !gmMode) continue;
      const box = new Container();
      box.x = p.x;
      box.y = p.y;
      box.zIndex = Math.round(p.y) - 2000;
      box.rotation = ((p.rotation ?? 0) * Math.PI) / 180;
      box.alpha = pLayer === 'gm' ? 0.6 : 1;

      const w = Math.max(24, p.width || 50);
      const h = Math.max(24, p.height || 50);

      if (p.light_radius > 0 && gmMode) {
        const lightRing = new Graphics();
        lightRing
          .circle(0, 0, p.light_radius)
          .stroke({ width: 1.5, color: 0xf59e0b, alpha: 0.3 });
        box.addChild(lightRing);
      }

      const safePropUrl = sanitizeMediaUrl(p.image_url);
      if (safePropUrl) {
        if (view3D) {
          const shadow = new Graphics();
          shadow.ellipse(4, h * 0.28, w * 0.48, h * 0.24).fill({ color: 0x020617, alpha: 0.45 });
          box.addChild(shadow);
        }
        const img = new Image();
        img.referrerPolicy = 'no-referrer';
        if (!safePropUrl.startsWith('data:')) img.crossOrigin = 'anonymous';
        img.onload = () => {
          if (box.destroyed) return;
          const sprite = new Sprite(Texture.from(img));
          sprite.anchor.set(0.5);
          sprite.width = w;
          sprite.height = h;
          box.addChild(sprite);
        };
        img.src = safePropUrl;
      } else {
        if (view3D) {
          const shadow = new Graphics();
          shadow.ellipse(4, h * 0.26, w * 0.46, h * 0.24).fill({ color: 0x020617, alpha: 0.48 });
          box.addChild(shadow);
        }
        const bg = new Graphics();
        bg.roundRect(-w / 2, -h / 2, w, h, 8)
          .fill({ color: 0x0f172a, alpha: 0.72 })
          .stroke({ width: 1.5, color: p.locked ? 0x64748b : 0x38bdf8, alpha: 0.85 });
        box.addChild(bg);

        const ic = new Text({
          text: p.icon || '📦',
          style: { fontSize: Math.round(Math.min(w, h) * 0.56) },
        });
        ic.anchor.set(0.5);
        if (view3D) {
          const yawRad = (yawDeg * Math.PI) / 180;
          ic.rotation = -yawRad - box.rotation;
          ic.scale.set(1, 1 / getTiltScaleY());
          ic.y = -h * 0.22;
        }
        box.addChild(ic);
      }

      if (!p.locked && !isLayerLocked(p.layer, layersState)) {
        box.eventMode = 'static';
        box.cursor = 'move';
        box.on('pointerdown', (e) => {
          if (e.button !== 0 || tool !== 'select' || e.altKey || e.ctrlKey || !worldLayer) return;
          if (isLayerLocked(p.layer, layersState)) return;
          e.stopPropagation();
          const localPos = worldLayer.toLocal(e.global);
          draggingProp = {
            prop: p,
            container: box,
            ox: localPos.x - box.x,
            oy: localPos.y - box.y,
            originX: box.x,
            originY: box.y,
          };
        });
      } else {
        box.eventMode = 'none';
        box.interactiveChildren = false;
      }

      parent.addChild(box);
      propBoxes.push(box);
    }
  }

  function redrawPins(pinList: MapPin[], gmMode: boolean) {
    if (!pinsLayer) return;
    pinsLayer.removeChildren().forEach((c) => c.destroy({ children: true }));

    for (const pin of pinList) {
      if (!pin.visible_to_players && !gmMode) continue;
      const group = new Container();
      group.x = pin.x;
      group.y = pin.y;
      group.eventMode = 'static';
      group.cursor = 'pointer';
      group.hitArea = new Circle(0, 0, 15);
      group.alpha = pin.visible_to_players ? 1 : 0.65;

      const bg = new Graphics();
      bg.circle(0, 0, 13)
        .fill(pin.color || '#0ea5e9')
        .stroke({ width: 2, color: 0xf8fafc });
      group.addChild(bg);

      const icon = new Text({
        text: pin.handout_id ? '📜' : '📍',
        style: { fontSize: 13 },
      });
      icon.anchor.set(0.5);
      group.addChild(icon);

      if (pin.title) {
        const lbl = new Text({
          text: pin.visible_to_players ? pin.title : `[DM] ${pin.title}`,
          style: {
            fontFamily: 'system-ui, sans-serif',
            fontSize: 11,
            fill: 0xf8fafc,
            fontWeight: 'bold',
            stroke: { color: 0x020617, width: 3 },
          },
        });
        lbl.anchor.set(0.5, 1);
        lbl.y = -15;
        group.addChild(lbl);
      }

      group.on('pointerdown', (e) => {
        if (e.button !== 0 || tool !== 'select' || e.altKey || e.ctrlKey) return;
        e.stopPropagation();
        onClickPin?.(pin);
      });

      pinsLayer.addChild(group);
    }
  }

  function redrawTemplates(list: PinnedTemplate[]) {
    if (!templatesLayer) return;
    templatesLayer.removeChildren().forEach((c) => c.destroy({ children: true }));

    for (const tpl of list) {
      const g = new Graphics();
      drawAoEGeometry(g, tpl.kind, tpl.x1, tpl.y1, tpl.x2, tpl.y2, tpl.color, 0.22);
      templatesLayer.addChild(g);

      if (tpl.label) {
        const txt = new Text({
          text: tpl.label,
          style: {
            fontFamily: 'system-ui, sans-serif',
            fontSize: 11,
            fill: 0xf8fafc,
            fontWeight: 'bold',
            stroke: { color: 0x020617, width: 3 },
          },
        });
        txt.anchor.set(0.5);
        txt.x = (tpl.x1 + tpl.x2) / 2;
        txt.y = (tpl.y1 + tpl.y2) / 2;
        templatesLayer.addChild(txt);
      }
    }
  }

  function redrawDrawings(list: MapDrawing[], gmMode: boolean) {
    if (!drawingsLayer) return;
    drawingsLayer.removeChildren().forEach((c) => c.destroy({ children: true }));

    for (const d of list) {
      if (d.layer === 'gm' && !gmMode) continue;
      const isSecret = d.layer === 'gm';

      if (d.kind === 'freehand' && d.points.length >= 2) {
        const g = new Graphics();
        g.moveTo(d.points[0].x, d.points[0].y);
        for (let i = 1; i < d.points.length; i++) {
          g.lineTo(d.points[i].x, d.points[i].y);
        }
        g.stroke({
          width: 3.5,
          color: d.color,
          alpha: isSecret ? 0.65 : 0.92,
        });
        drawingsLayer.addChild(g);
      } else if (d.kind === 'text' && d.text) {
        const txt = new Text({
          text: isSecret ? `[DM] ${d.text}` : d.text,
          style: {
            fontFamily: 'system-ui, sans-serif',
            fontSize: 15,
            fill: d.color,
            fontWeight: 'bold',
            stroke: { color: 0x020617, width: 4 },
          },
        });
        txt.alpha = isSecret ? 0.75 : 1;
        txt.x = d.x;
        txt.y = d.y;
        drawingsLayer.addChild(txt);
      }
    }
  }

  function updateWeather(dt: number, w: number, h: number) {
    if (!weatherGraphics) return;
    weatherGraphics.clear();
    if (weather !== 'none') {
      const maxParticles =
        graphicsQuality === 'low' ? 25 : graphicsQuality === 'medium' ? 50 : particles.length;
      for (let idx = 0; idx < maxParticles; idx++) {
        const p = particles[idx];
        if (weather === 'rain') {
          p.y += dt * 700 * p.speed;
          p.x -= dt * 160 * p.speed;
          if (p.y > h) p.y = -10;
          if (p.x < 0) p.x = w;
          weatherGraphics
            .moveTo(p.x, p.y)
            .lineTo(p.x - 4, p.y + 14)
            .stroke({ width: 1.4, color: 0x7dd3fc, alpha: 0.45 });
        } else if (weather === 'embers') {
          p.y -= dt * 55 * p.speed;
          p.x += dt * 25 * p.drift;
          if (p.y < -10) {
            p.y = h + 10;
            p.x = Math.random() * w;
          }
          weatherGraphics
            .circle(p.x, p.y, p.size)
            .fill({ color: p.speed > 1 ? 0xf97316 : 0xfacc15, alpha: 0.65 });
        } else if (weather === 'snow') {
          p.y += dt * 45 * p.speed;
          p.x += dt * 20 * p.drift;
          if (p.y > h) {
            p.y = -10;
            p.x = Math.random() * w;
          }
          weatherGraphics.circle(p.x, p.y, p.size).fill({ color: 0xf8fafc, alpha: 0.6 });
        } else if (weather === 'storm') {
          p.y += dt * 950 * p.speed;
          p.x -= dt * 320 * p.speed;
          if (p.y > h) p.y = -10;
          if (p.x < 0) p.x = w;
          weatherGraphics
            .moveTo(p.x, p.y)
            .lineTo(p.x - 8, p.y + 20)
            .stroke({ width: 1.8, color: 0x93c5fd, alpha: 0.58 });
        } else if (weather === 'wind') {
          p.x += dt * 480 * p.speed;
          p.y += dt * 28 * p.drift;
          if (p.x > w + 20) {
            p.x = -30;
            p.y = Math.random() * h;
          }
          weatherGraphics
            .moveTo(p.x, p.y)
            .lineTo(p.x + 26 * p.speed, p.y + 3 * p.drift)
            .stroke({ width: 1.4, color: 0xe2e8f0, alpha: 0.32 });
        }
      }
    }

    if (weather === 'storm' || ambience?.auto_lightning) {
      lightningCooldown -= dt;
      if (lightningCooldown <= 0) {
        lightningAlpha = 0.45;
        lightningCooldown = 3 + Math.random() * 5;
      }
    }
    if (lightningAlpha > 0.01) {
      weatherGraphics.rect(0, 0, w, h).fill({ color: 0xf8fafc, alpha: lightningAlpha });
      lightningAlpha = Math.max(0, lightningAlpha - dt * 1.8);
    }
  }

  function redrawWallsAndDoors(wallList: Wall[], gmMode: boolean, activeWallId: string | null = null) {
    if (!wallGraphics || !doorControlsLayer) return;

    wallGraphics.visible = gmMode;
    wallGraphics.clear();
    doorControlsLayer.removeChildren().forEach((c) => c.destroy({ children: true }));

    for (const w of wallList) {
      const kind = w.kind ?? 'wall';
      const isSelectedWall = gmMode && activeWallId === w.id;

      if (gmMode) {
        const isSecretHidden = Boolean(w.secret && !w.revealed);
        const col =
          kind === 'door'
            ? isSecretHidden
              ? 0xa855f7
              : w.locked
                ? 0xef4444
                : w.open
                  ? 0x22c55e
                  : 0xf59e0b
            : kind === 'window'
              ? 0x38bdf8
              : 0xc084fc;
        const alpha =
          kind === 'door' && w.open
            ? 0.4
            : isSecretHidden
              ? 0.65
              : kind === 'window'
                ? 0.65
                : 0.9;
        if (isSelectedWall) {
          wallGraphics
            .moveTo(w.x1, w.y1)
            .lineTo(w.x2, w.y2)
            .stroke({ width: 9, color: 0xfef08a, alpha: 0.55 });
        }
        wallGraphics
          .moveTo(w.x1, w.y1)
          .lineTo(w.x2, w.y2)
          .stroke({ width: 4, color: col, alpha });
        wallGraphics.circle(w.x1, w.y1, isSelectedWall ? 5 : 3.5).fill(isSelectedWall ? 0xfef08a : col);
        wallGraphics.circle(w.x2, w.y2, isSelectedWall ? 5 : 3.5).fill(isSelectedWall ? 0xfef08a : col);
      }

      // Botón interactivo sobre cada puerta visible para abrir/cerrar en vivo
      if (kind === 'door') {
        const isSecretHidden = Boolean(w.secret && !w.revealed);
        // Defensa adicional en cliente: el servidor ya omite puertas secretas no reveladas para jugadores
        if (!gmMode && isSecretHidden) continue;

        const mx = (w.x1 + w.x2) / 2;
        const my = (w.y1 + w.y2) / 2;

        // Si no es DM y la niebla está activa, mostrar puerta solo si está cerca de la visión de un token
        const canSeeDoor =
          gmMode ||
          !fogEnabled ||
          tokens.some(
            (t) =>
              t.layer !== 'gm' &&
              Math.hypot(t.x - mx, t.y - my) <= (t.vision_range || 250) + 20
          );

        if (canSeeDoor) {
          const btn = new Container();
          btn.x = mx;
          btn.y = my;
          btn.eventMode = 'static';
          btn.cursor = !gmMode && w.locked ? 'not-allowed' : 'pointer';
          btn.hitArea = new Circle(0, 0, 12);

          const bgColor = isSecretHidden
            ? 0x7e22ce
            : w.locked
              ? 0xb91c1c
              : w.open
                ? 0x15803d
                : 0xd97706;
          const bg = new Graphics();
          bg.circle(0, 0, isSelectedWall ? 12 : 10)
            .fill(bgColor)
            .stroke({ width: isSelectedWall ? 2.5 : 2, color: isSelectedWall ? 0xfef08a : isSecretHidden ? 0xe9d5ff : 0xf8fafc });
          btn.addChild(bg);

          const icon = new Text({
            text: isSecretHidden ? '🕵️' : w.locked ? '🔒' : w.open ? '🔓' : '🚪',
            style: { fontSize: 11 },
          });
          icon.anchor.set(0.5);
          btn.addChild(icon);

          btn.on('pointerdown', (e) => {
            if (gmMode && e.button === 2) {
              e.stopPropagation();
              onSelectWall?.(w.id);
              return;
            }
            if (e.button !== 0) return;
            e.stopPropagation();
            if (!gmMode && w.locked) return;
            onToggleDoor(w.id);
          });

          doorControlsLayer.addChild(btn);
        }
      }
    }
  }

  function raySegmentIntersection(
    ox: number,
    oy: number,
    dx: number,
    dy: number,
    x1: number,
    y1: number,
    x2: number,
    y2: number
  ): number | null {
    const sx = x2 - x1;
    const sy = y2 - y1;
    const denom = dx * sy - dy * sx;
    if (Math.abs(denom) < 1e-8) return null;

    const qpx = x1 - ox;
    const qpy = y1 - oy;
    const t = (qpx * sy - qpy * sx) / denom;
    const u = (qpx * dy - qpy * dx) / denom;

    if (t >= 0 && u >= 0 && u <= 1) {
      return t;
    }
    return null;
  }

  function normalizeAngle(a: number): number {
    let res = a % (Math.PI * 2);
    if (res < -Math.PI) res += Math.PI * 2;
    if (res > Math.PI) res -= Math.PI * 2;
    return res;
  }

  function computeVisibilityPolygon(
    ox: number,
    oy: number,
    maxDist: number,
    wallList: Wall[],
    rotationDeg = 0,
    visionAngleDeg = 360
  ): { x: number; y: number }[] {
    // Filtrar solo barreras opacas (muros sólidos y puertas cerradas; ventanas y puertas abiertas dejan pasar la luz)
    const opaqueWalls = wallList.filter((w) => {
      const k = w.kind ?? 'wall';
      if (k === 'window') return false;
      if (k === 'door' && w.open) return false;
      return true;
    });

    const isCone = visionAngleDeg > 0 && visionAngleDeg < 359;
    const centerRad = normalizeAngle(-Math.PI / 2 + (rotationDeg * Math.PI) / 180);
    const halfArc = ((Math.min(359, Math.max(15, visionAngleDeg)) / 2) * Math.PI) / 180;

    const angles: number[] = [];
    if (isCone) {
      const steps = 28;
      for (let i = 0; i <= steps; i++) {
        angles.push(-halfArc + (i / steps) * (halfArc * 2));
      }
      const rPad = maxDist + 40;
      for (const w of opaqueWalls) {
        if (
          Math.hypot(w.x1 - ox, w.y1 - oy) <= rPad ||
          Math.hypot(w.x2 - ox, w.y2 - oy) <= rPad
        ) {
          for (const raw of [
            Math.atan2(w.y1 - oy, w.x1 - ox),
            Math.atan2(w.y2 - oy, w.x2 - ox),
          ]) {
            const rel = normalizeAngle(raw - centerRad);
            if (Math.abs(rel) < halfArc) {
              angles.push(Math.max(-halfArc, rel - 0.0005), rel, Math.min(halfArc, rel + 0.0005));
            }
          }
        }
      }
      angles.sort((a, b) => a - b);

      const points: { x: number; y: number }[] = [{ x: ox, y: oy }];
      for (const rel of angles) {
        const absAngle = centerRad + rel;
        const dx = Math.cos(absAngle);
        const dy = Math.sin(absAngle);
        let closestT = maxDist;
        for (const w of opaqueWalls) {
          const t = raySegmentIntersection(ox, oy, dx, dy, w.x1, w.y1, w.x2, w.y2);
          if (t !== null && t < closestT) closestT = t;
        }
        points.push({ x: ox + dx * closestT, y: oy + dy * closestT });
      }
      return points;
    }

    const steps = 48;
    for (let i = 0; i < steps; i++) {
      angles.push((i / steps) * Math.PI * 2 - Math.PI);
    }

    const rPad = maxDist + 40;
    for (const w of opaqueWalls) {
      if (
        Math.hypot(w.x1 - ox, w.y1 - oy) <= rPad ||
        Math.hypot(w.x2 - ox, w.y2 - oy) <= rPad
      ) {
        const a1 = Math.atan2(w.y1 - oy, w.x1 - ox);
        const a2 = Math.atan2(w.y2 - oy, w.x2 - ox);
        angles.push(a1 - 0.0005, a1, a1 + 0.0005);
        angles.push(a2 - 0.0005, a2, a2 + 0.0005);
      }
    }

    angles.sort((a, b) => a - b);

    const points: { x: number; y: number }[] = [];
    for (const angle of angles) {
      const dx = Math.cos(angle);
      const dy = Math.sin(angle);
      let closestT = maxDist;

      for (const w of opaqueWalls) {
        const t = raySegmentIntersection(ox, oy, dx, dy, w.x1, w.y1, w.x2, w.y2);
        if (t !== null && t < closestT) {
          closestT = t;
        }
      }

      points.push({
        x: ox + dx * closestT,
        y: oy + dy * closestT,
      });
    }

    return points;
  }

  function canControlToken(tok: Token): boolean {
    return canControlTokenInClient(tok, {
      effectiveIsGm: isGm,
      playerId,
      layersState,
      gmBypassesLayerLock: false,
    });
  }

  function redrawFog(
    enabled: boolean,
    explorerMode: boolean,
    reveals: FogReveal[],
    memoryState: ClientFogMemoryState,
    wallList: Wall[],
    tokenList: Token[],
    propList: MapProp[],
    gmMode: boolean,
    previewAsPlayer: boolean,
    activePlayerId: string | null,
    currentSceneId: string,
    resetSeq: number
  ) {
    if (!fogSprite || !fogCanvas || !fogCtx || !fogTexture || !exploredCanvas || !exploredCtx)
      return;
    fogSprite.visible = enabled;
    if (!enabled) {
      if (currentSceneId !== trackedSceneId || resetSeq !== trackedResetSeq) {
        trackedSceneId = currentSceneId;
        trackedResetSeq = resetSeq;
        clearExploredMemory();
      }
      return;
    }

    fogSprite.alpha = gmMode ? 0.56 : 0.98;
    const cw = fogCanvas.width;
    const ch = fogCanvas.height;

    const visibleLayerTokens = tokenList.filter((t) => {
      const l = normalizeLayer(t.layer);
      return l !== 'gm' && !layersState[l]?.hidden;
    });
    const ownedTokens = !gmMode
      ? visibleLayerTokens.filter((t) => isTokenOwnedByPlayer(t.owner, activePlayerId))
      : [];
    const visionSources = gmMode
      ? visibleLayerTokens
      : previewAsPlayer && ownedTokens.length === 0
        ? visibleLayerTokens.filter(
            (t) => resolveTokenTeam(t) === 'players' && (t.owner ?? '').trim() !== '__GM__'
          )
        : ownedTokens;

    const polys: { tok: { x: number; y: number }; range: number; poly: { x: number; y: number }[] }[] = [];
    const seenVisionIds = new Set<string>();
    for (const tok of visionSources) {
      seenVisionIds.add(tok.id);
      const range = Math.max(tok.vision_range > 0 ? tok.vision_range : 250, tok.light_radius ?? 0);
      const poly = computeVisibilityPolygon(
        tok.x,
        tok.y,
        range,
        wallList,
        tok.rotation ?? 0,
        tok.vision_angle ?? 360
      );
      if (poly.length >= 3) {
        polys.push({ tok, range, poly });
      }
    }
    for (const tok of visibleLayerTokens) {
      const lr = tok.light_radius ?? 0;
      if (lr > 0 && !seenVisionIds.has(tok.id)) {
        const poly = computeVisibilityPolygon(tok.x, tok.y, lr, wallList, 0, 360);
        if (poly.length >= 3) {
          polys.push({ tok, range: lr, poly });
        }
      }
    }
    for (const p of propList) {
      const pl = normalizeLayer(p.layer);
      if (pl === 'gm' || layersState[pl]?.hidden) {
        if (!gmMode) continue;
      }
      if (p.light_radius > 0) {
        const poly = computeVisibilityPolygon(p.x, p.y, p.light_radius, wallList, 0, 360);
        if (poly.length >= 3) {
          polys.push({ tok: { x: p.x, y: p.y }, range: p.light_radius, poly });
        }
      }
    }

    // Actualizar lienzo de memoria explorada si está activo
    if (explorerMode) {
      if (!gmMode && !previewAsPlayer) {
        // Jugador real: la memoria explorada proviene exclusivamente del servidor (sin copiar FogReveal ni estado local).
        syncExploredCanvasFromMemory(memoryState, currentSceneId, resetSeq);
      } else {
        if (currentSceneId !== trackedSceneId || resetSeq !== trackedResetSeq) {
          trackedSceneId = currentSceneId;
          trackedResetSeq = resetSeq;
          clearExploredMemory();
        }
        if (previewAsPlayer) {
          exploredCtx.globalCompositeOperation = 'source-over';
          exploredCtx.fillStyle = '#ffffff';
          for (const area of reveals) {
            exploredCtx.beginPath();
            exploredCtx.arc(
              area.x / FOG_SCALE,
              area.y / FOG_SCALE,
              area.r / FOG_SCALE,
              0,
              Math.PI * 2
            );
            exploredCtx.fill();
          }
          for (const item of polys) {
            exploredCtx.beginPath();
            exploredCtx.moveTo(item.poly[0].x / FOG_SCALE, item.poly[0].y / FOG_SCALE);
            for (let i = 1; i < item.poly.length; i++) {
              exploredCtx.lineTo(item.poly[i].x / FOG_SCALE, item.poly[i].y / FOG_SCALE);
            }
            exploredCtx.closePath();
            exploredCtx.fill();
          }
        }
      }
    } else if (currentSceneId !== trackedSceneId || resetSeq !== trackedResetSeq) {
      trackedSceneId = currentSceneId;
      trackedResetSeq = resetSeq;
      clearExploredMemory();
    }

    // 1. Pintar manto oscuro completo
    fogCtx.globalCompositeOperation = 'source-over';
    fogCtx.globalAlpha = 1;
    fogCtx.clearRect(0, 0, cw, ch);
    fogCtx.fillStyle = '#020617';
    fogCtx.fillRect(0, 0, cw, ch);

    fogCtx.globalCompositeOperation = 'destination-out';

    // 2. Atenuar zonas ya exploradas (penumbra de memoria para jugadores)
    if (explorerMode && !gmMode) {
      fogCtx.globalAlpha = 0.44;
      fogCtx.drawImage(exploredCanvas, 0, 0);
      fogCtx.globalAlpha = 1;
    }

    // 3. Recortar visión activa actual y revelados manuales al 100%
    for (const area of reveals) {
      const cx = area.x / FOG_SCALE;
      const cy = area.y / FOG_SCALE;
      const cr = area.r / FOG_SCALE;
      const grad = fogCtx.createRadialGradient(cx, cy, cr * 0.7, cx, cy, cr);
      grad.addColorStop(0, 'rgba(0,0,0,1)');
      grad.addColorStop(1, 'rgba(0,0,0,0)');
      fogCtx.fillStyle = grad;
      fogCtx.beginPath();
      fogCtx.arc(cx, cy, cr, 0, Math.PI * 2);
      fogCtx.fill();
    }

    for (const item of polys) {
      const cx = item.tok.x / FOG_SCALE;
      const cy = item.tok.y / FOG_SCALE;
      const cr = item.range / FOG_SCALE;
      const grad = fogCtx.createRadialGradient(cx, cy, cr * 0.65, cx, cy, cr);
      grad.addColorStop(0, 'rgba(0,0,0,1)');
      grad.addColorStop(1, 'rgba(0,0,0,0)');

      fogCtx.fillStyle = grad;
      fogCtx.beginPath();
      fogCtx.moveTo(item.poly[0].x / FOG_SCALE, item.poly[0].y / FOG_SCALE);
      for (let i = 1; i < item.poly.length; i++) {
        fogCtx.lineTo(item.poly[i].x / FOG_SCALE, item.poly[i].y / FOG_SCALE);
      }
      fogCtx.closePath();
      fogCtx.fill();
    }

    fogTexture.source.update();
  }

  function spawnPing(ping: MapPing) {
    if (!vfxLayer) return;

    const group = new Container();
    group.x = ping.x;
    group.y = ping.y;

    const dot = new Graphics();
    dot.circle(0, 0, 5).fill(ping.color);
    group.addChild(dot);

    const ring = new Graphics();
    group.addChild(ring);

    const label = new Text({
      text: ping.sender,
      style: {
        fontFamily: 'system-ui, sans-serif',
        fontSize: 11,
        fill: 0xf8fafc,
        fontWeight: 'bold',
        stroke: { color: 0x020617, width: 3 },
      },
    });
    label.anchor.set(0.5, 1);
    label.y = -12;
    group.addChild(label);

    vfxLayer.addChild(group);
    activePings.push({ group, ring, color: ping.color, elapsed: 0 });
  }

  function measureCells(dxPx: number, dyPx: number, gs: number): number {
    const rule = grid.diagonal_rule ?? 'free';
    const ax = Math.abs(dxPx) / gs;
    const ay = Math.abs(dyPx) / gs;
    if (rule === 'euclidean') {
      return Math.round(Math.hypot(ax, ay) * 2) / 2;
    }
    if (rule === 'manhattan') {
      return Math.round((ax + ay) * 2) / 2;
    }
    if (rule === 'dnd5e') {
      const hi = Math.max(ax, ay);
      const lo = Math.min(ax, ay);
      return Math.round((hi + Math.floor(lo / 2)) * 2) / 2;
    }
    return Math.round(Math.max(ax, ay) * 2) / 2;
  }

  function drawMeasurement(endX: number, endY: number) {
    if (!rulerGraphics || !rulerLabel) return;

    rulerGraphics.clear();

    const dx = endX - rulerStart.x;
    const dy = endY - rulerStart.y;
    const distPx = Math.hypot(dx, dy);

    const gs = Math.max(20, grid.size || 50);
    const cellsChebyshev = measureCells(dx, dy, gs);
    const cellsEuclidean = Math.round((distPx / gs) * 2) / 2;

    if (activeMeasureTool === 'draw_free') {
      if (freehandPoints.length >= 2) {
        rulerGraphics.moveTo(freehandPoints[0].x, freehandPoints[0].y);
        for (let i = 1; i < freehandPoints.length; i++) {
          rulerGraphics.lineTo(freehandPoints[i].x, freehandPoints[i].y);
        }
        rulerGraphics.stroke({ width: 3.5, color: drawColor });
      }
      rulerLabel.visible = false;
      return;
    }

    if (
      activeMeasureTool === 'wall' ||
      activeMeasureTool === 'door' ||
      activeMeasureTool === 'secret_door' ||
      activeMeasureTool === 'window'
    ) {
      const col =
        activeMeasureTool === 'secret_door'
          ? 0xa855f7
          : activeMeasureTool === 'door'
            ? 0xf59e0b
            : activeMeasureTool === 'window'
              ? 0x38bdf8
              : 0xc084fc;
      const name =
        activeMeasureTool === 'secret_door'
          ? 'Puerta secreta'
          : activeMeasureTool === 'door'
            ? 'Puerta'
            : activeMeasureTool === 'window'
              ? 'Ventana'
              : 'Muro';
      rulerGraphics
        .moveTo(rulerStart.x, rulerStart.y)
        .lineTo(endX, endY)
        .stroke({ width: 3.5, color: col });
      rulerGraphics.circle(rulerStart.x, rulerStart.y, 4).fill(col);
      rulerGraphics.circle(endX, endY, 4).fill(col);

      rulerLabel.text = `${name} (${cellsEuclidean} casillas)`;
      rulerLabel.x = endX + 10;
      rulerLabel.y = endY - 22;
      rulerLabel.visible = true;
      return;
    }

    if (activeMeasureTool === 'fog_reveal') {
      const r = Math.max(25, distPx);
      rulerGraphics
        .circle(rulerStart.x, rulerStart.y, r)
        .fill({ color: 0x22c55e, alpha: 0.18 })
        .stroke({ width: 2, color: 0x4ade80 });
      rulerLabel.text = `Revelar niebla (${Math.round((r / gs) * 5)} ft)`;
      rulerLabel.x = endX + 10;
      rulerLabel.y = endY - 22;
      rulerLabel.visible = true;
      return;
    }

    if (activeMeasureTool === 'circle') {
      const feet = Math.round(cellsEuclidean * 5);
      drawAoEGeometry(
        rulerGraphics,
        'circle',
        rulerStart.x,
        rulerStart.y,
        endX,
        endY,
        0x38bdf8,
        0.22
      );
      lastMeasureLabel = `Esfera ${feet} ft`;
      rulerLabel.text = `Radio: ${cellsEuclidean} casillas (${feet} ft)${pinTemplates ? ' 📌' : ''}`;
      rulerLabel.x = endX + 10;
      rulerLabel.y = endY - 22;
      rulerLabel.visible = true;
      return;
    }

    if (activeMeasureTool === 'cone') {
      const feet = Math.round(cellsEuclidean * 5);
      drawAoEGeometry(
        rulerGraphics,
        'cone',
        rulerStart.x,
        rulerStart.y,
        endX,
        endY,
        0xf97316,
        0.28
      );
      lastMeasureLabel = `Cono ${feet} ft`;
      rulerLabel.text = `Cono: ${cellsEuclidean} casillas (${feet} ft)${pinTemplates ? ' 📌' : ''}`;
      rulerLabel.x = endX + 10;
      rulerLabel.y = endY - 22;
      rulerLabel.visible = true;
      return;
    }

    if (activeMeasureTool === 'cube') {
      const feet = Math.round(cellsChebyshev * 5);
      drawAoEGeometry(
        rulerGraphics,
        'cube',
        rulerStart.x,
        rulerStart.y,
        endX,
        endY,
        0xa855f7,
        0.24
      );
      lastMeasureLabel = `Cubo ${feet} ft`;
      rulerLabel.text = `Cubo: ${cellsChebyshev} casillas (${feet} ft)${pinTemplates ? ' 📌' : ''}`;
      rulerLabel.x = endX + 10;
      rulerLabel.y = endY - 22;
      rulerLabel.visible = true;
      return;
    }

    if (activeMeasureTool === 'line_aoe') {
      const feet = Math.round(cellsEuclidean * 5);
      drawAoEGeometry(
        rulerGraphics,
        'line_aoe',
        rulerStart.x,
        rulerStart.y,
        endX,
        endY,
        0xeab308,
        0.26
      );
      lastMeasureLabel = `Línea ${feet}×5 ft`;
      rulerLabel.text = `Línea: ${cellsEuclidean} casillas (${feet}×5 ft)${pinTemplates ? ' 📌' : ''}`;
      rulerLabel.x = endX + 10;
      rulerLabel.y = endY - 22;
      rulerLabel.visible = true;
      return;
    }

    const feet = Math.round(cellsChebyshev * 5);
    rulerGraphics
      .moveTo(rulerStart.x, rulerStart.y)
      .lineTo(endX, endY)
      .stroke({ width: 3, color: 0xfacc15 });
    rulerGraphics.circle(rulerStart.x, rulerStart.y, 4).fill(0xfacc15);
    rulerGraphics.circle(endX, endY, 4).fill(0xfacc15);

    rulerLabel.text = `${cellsChebyshev} casillas (${feet} ft)`;
    rulerLabel.x = (rulerStart.x + endX) / 2 + 8;
    rulerLabel.y = (rulerStart.y + endY) / 2 - 20;
    rulerLabel.visible = true;
  }

  function handleWheel(e: WheelEvent) {
    e.preventDefault();
    if (cameraLocked && !isGm) return;
    if (!worldLayer || !app) return;

    const zoomFactor = e.deltaY < 0 ? 1.1 : 0.9;
    const oldScale = camZoom;
    const newScale = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, oldScale * zoomFactor));
    if (newScale === oldScale) return;

    const rect = containerEl.getBoundingClientRect();
    const mouseX = e.clientX - rect.left;
    const mouseY = e.clientY - rect.top;

    const before = worldLayer.toLocal({ x: mouseX, y: mouseY });
    camZoom = newScale;
    applyCameraTransform();
    const after = worldLayer.toLocal({ x: mouseX, y: mouseY });

    camX -= after.x - before.x;
    camY -= after.y - before.y;
    applyCameraTransform();
    emitViewportCenter();
  }

  function applyMapSize() {
    if (!currentMapSprite) return;
    const gs = Math.max(20, grid.size || 50);
    const cols = grid.map_cols ?? 0;
    const rows = grid.map_rows ?? 0;
    if (cols > 0 && rows > 0) {
      currentMapSprite.width = cols * gs;
      currentMapSprite.height = rows * gs;
    } else {
      currentMapSprite.scale.set(1);
    }
    currentMapSprite.x = 0;
    currentMapSprite.y = 0;
  }

  function syncMap(url: string | null) {
    const safeUrl = sanitizeMediaUrl(url);
    if (!mapLayer || safeUrl === loadedMapUrl) return;
    loadedMapUrl = safeUrl;

    if (currentMapSprite) {
      mapLayer.removeChild(currentMapSprite);
      currentMapSprite.destroy();
      currentMapSprite = null;
    }

    if (!safeUrl) return;

    const img = new Image();
    img.referrerPolicy = 'no-referrer';
    if (!safeUrl.startsWith('data:')) {
      img.crossOrigin = 'anonymous';
    }
    img.onload = () => {
      if (!mapLayer || loadedMapUrl !== safeUrl) return;
      const texture = Texture.from(img);
      const sprite = new Sprite(texture);
      sprite.x = 0;
      sprite.y = 0;
      mapLayer.addChild(sprite);
      currentMapSprite = sprite;
      applyMapSize();
    };
    img.onerror = () => {
      if (loadedMapUrl === safeUrl) {
        onMapError?.(
          'No se pudo cargar la imagen del mapa (verifica la URL o si el servidor externo bloquea CORS; usar "Subir desde carpeta" siempre funciona).'
        );
      }
    };
    img.src = safeUrl;
  }

  function syncTokens(
    list: Token[],
    currentSelectedId: string | null,
    currentSelectedIds: string[],
    currentTurnId: string | null
  ) {
    if (!layerContainers.tokens) return;

    const activeIds = new Set(list.map((t) => t.id));

    for (const [id, entry] of tokenSprites.entries()) {
      if (!activeIds.has(id)) {
        entry.container.parent?.removeChild(entry.container);
        entry.container.destroy({ children: true });
        tokenSprites.delete(id);
      }
    }

    for (const token of list) {
      const targetLayer: TokenLayer = normalizeLayer(token.layer);
      const parentContainer = layerContainers[targetLayer] ?? layerContainers.tokens;
      if (!parentContainer) continue;

      let entry = tokenSprites.get(token.id);
      const disp2d = token.display_2d ?? 'circle';
      const tokSize = token.size || 1;
      const gs = Math.max(20, grid.size || 50);
      const hasAvatar = Boolean(sanitizeMediaUrl(token.avatar));
      if (
        entry &&
        shouldRebuildTokenSprite(
          {
            size: entry.size,
            color: entry.color,
            display2d: entry.display2d,
            gridSize: entry.gridSize,
            hasAvatar: entry.hasAvatar,
          },
          {
            size: tokSize,
            color: token.color,
            display2d: disp2d,
            gridSize: gs,
            hasAvatar,
          }
        )
      ) {
        entry.container.parent?.removeChild(entry.container);
        entry.container.destroy({ children: true });
        tokenSprites.delete(token.id);
        entry = undefined;
      }
      if (!entry) {
        entry = createTokenSprite(token);
        tokenSprites.set(token.id, entry);
        parentContainer.addChild(entry.container);
      } else if (entry.layer !== targetLayer) {
        entry.container.parent?.removeChild(entry.container);
        parentContainer.addChild(entry.container);
        entry.layer = targetLayer;
      }

      if (draggingId !== token.id) {
        entry.container.x = token.x;
        entry.container.y = token.y;
      }

      entry.display3d = token.display_3d ?? 'standee';
      if (entry.labelText.text !== token.label) {
        entry.labelText.text = token.label;
      }
      entry.labelText.visible = token.hide_name ? isGm : true;
      entry.labelText.alpha = token.hide_name && isGm ? 0.55 : 1;
      entry.container.cursor = isLayerLocked(token.layer, layersState) ? 'default' : 'grab';

      updateTokenLight(entry, token);
      updateAura(entry, token);
      updateFacing(entry, token);
      updateHpBar(entry, token);
      updateConditions(entry, token);
      updateTokenAvatar(entry, token.avatar);

      const selRing = entry.container.getChildByName('selection-ring');
      if (selRing) {
        selRing.visible =
          token.id === currentSelectedId || currentSelectedIds.includes(token.id);
      }

      const turnRing = entry.container.getChildByName('turn-ring');
      if (turnRing) {
        turnRing.visible = token.id === currentTurnId;
      }

      updateToken3DTransform(entry);
    }
  }

  function updateToken3DTransform(entry: TokenEntry) {
    entry.baseGraphics.clear();
    const yawRad = view3D ? (yawDeg * Math.PI) / 180 : 0;

    if (view3D && standees3D && entry.display3d !== 'flat') {
      const tiltY = getTiltScaleY();
      // Sombra proyectada y peana 3D sobre el tablero
      entry.baseGraphics
        .ellipse(5, 4, entry.radius * 1.08, entry.radius * 0.92)
        .fill({ color: 0x020617, alpha: 0.45 });
      entry.baseGraphics
        .circle(0, 0, entry.radius * 0.96)
        .fill({ color: 0x1e293b, alpha: 0.9 })
        .stroke({ width: 2, color: 0x475569 });

      // Levantar miniatura verticalmente orientándola hacia la cámara (billboard)
      entry.standeeGroup.rotation = -yawRad;
      entry.standeeGroup.scale.set(1, 1 / tiltY);
      entry.standeeGroup.y = -entry.radius * 0.62;
    } else {
      entry.standeeGroup.rotation = 0;
      entry.standeeGroup.scale.set(1, 1);
      entry.standeeGroup.y = 0;
    }

    // Ordenar profundidad según coordenada Y proyectada en pantalla
    const projectedY = entry.container.x * Math.sin(yawRad) + entry.container.y * Math.cos(yawRad);
    entry.container.zIndex = Math.round(projectedY);
  }

  function updateAllToken3DTransforms() {
    for (const entry of tokenSprites.values()) {
      updateToken3DTransform(entry);
    }
  }

  function updateTokenLight(entry: TokenEntry, token: Token) {
    entry.lightGraphics.clear();
    const lr = token.light_radius ?? 0;
    if (lr > 0) {
      const col = token.light_color || '#f59e0b';
      entry.lightGraphics
        .circle(0, 0, lr)
        .fill({ color: col, alpha: 0.14 });
      if (isGm) {
        entry.lightGraphics
          .circle(0, 0, lr)
          .stroke({ width: 1.5, color: col, alpha: 0.35 });
      }
    }
  }

  function updateAura(entry: TokenEntry, token: Token) {
    entry.auraGraphics.clear();
    if (token.aura_radius > 0) {
      const gs = Math.max(20, grid.size || 50);
      const r = token.aura_radius * gs;
      entry.auraGraphics
        .circle(0, 0, r)
        .fill({ color: token.aura_color, alpha: 0.14 })
        .stroke({ width: 2, color: token.aura_color, alpha: 0.55 });
    }
  }

  function updateConditions(entry: TokenEntry, token: Token) {
    entry.conditionsGraphics.clear();
    const list = token.conditions ?? [];
    if (list.length === 0) return;

    const startAngle = -Math.PI / 4;
    list.slice(0, 6).forEach((cond, i) => {
      const angle = startAngle + i * 0.48;
      const cx = Math.cos(angle) * (entry.radius + 1);
      const cy = Math.sin(angle) * (entry.radius + 1);
      const col = CONDITION_COLORS[cond] ?? 0xe2e8f0;
      entry.conditionsGraphics
        .circle(cx, cy, 4.5)
        .fill(col)
        .stroke({ width: 1.5, color: 0x020617 });
    });
  }

  function updateFacing(entry: TokenEntry, token: Token) {
    entry.facingGraphics.clear();
    const rotDeg = token.rotation ?? 0;
    const angleDeg = token.vision_angle ?? 360;
    if (rotDeg === 0 && angleDeg >= 359) return;
    const rad = -Math.PI / 2 + (rotDeg * Math.PI) / 180;
    const tipR = entry.radius + 9;
    const baseR = entry.radius + 1;
    const tipX = Math.cos(rad) * tipR;
    const tipY = Math.sin(rad) * tipR;
    const lx = Math.cos(rad - 0.25) * baseR;
    const ly = Math.sin(rad - 0.25) * baseR;
    const rx = Math.cos(rad + 0.25) * baseR;
    const ry = Math.sin(rad + 0.25) * baseR;
    entry.facingGraphics
      .poly([tipX, tipY, lx, ly, rx, ry])
      .fill(0xfacc15)
      .stroke({ width: 1, color: 0x020617 });
  }

  function updateHpBar(entry: TokenEntry, token: Token) {
    const barWidth = entry.radius * 2;
    const barHeight = 5;
    const ratio = token.max_hp > 0 ? Math.max(0, Math.min(1, token.hp / token.max_hp)) : 0;
    const color = ratio > 0.5 ? 0x22c55e : ratio > 0.25 ? 0xf59e0b : 0xef4444;

    entry.hpBarFill.clear();
    if (ratio > 0) {
      entry.hpBarFill
        .roundRect(-barWidth / 2, -entry.radius - 10, barWidth * ratio, barHeight, 2)
        .fill(color);
    }
    const tempHp = token.temp_hp ?? 0;
    if (tempHp > 0 && token.max_hp > 0) {
      const tempRatio = Math.max(0.12, Math.min(1, tempHp / token.max_hp));
      entry.hpBarFill
        .roundRect(-barWidth / 2, -entry.radius - 14, barWidth * tempRatio, 3, 1.5)
        .fill(0x22d3ee);
    }
  }

  function updateTokenAvatar(entry: TokenEntry, avatarUrl: string | null) {
    const safeAvatarUrl = sanitizeMediaUrl(avatarUrl);
    if (entry.loadedAvatar === safeAvatarUrl) return;
    entry.loadedAvatar = safeAvatarUrl;

    entry.avatarContainer.removeChildren().forEach((c) => c.destroy());
    if (!safeAvatarUrl) return;

    const img = new Image();
    img.referrerPolicy = 'no-referrer';
    if (!safeAvatarUrl.startsWith('data:')) {
      img.crossOrigin = 'anonymous';
    }
    img.onload = () => {
      if (entry.loadedAvatar !== safeAvatarUrl) return;
      const texture = Texture.from(img);
      const sprite = new Sprite(texture);
      const diameter = entry.radius * 2;
      const scale = Math.max(diameter / texture.width, diameter / texture.height);
      sprite.scale.set(scale);
      sprite.anchor.set(0.5);

      const mask = new Graphics();
      mask.circle(0, 0, entry.radius - 1).fill(0xffffff);
      sprite.mask = mask;

      entry.avatarContainer.addChild(mask, sprite);
    };
    img.src = safeAvatarUrl;
  }

  function createTokenSprite(token: Token): TokenEntry {
    const size = token.size || 1;
    const gs = Math.max(20, grid.size || 50);
    const radius = (gs * size) / 2 - 4;
    const hasAvatar = Boolean(sanitizeMediaUrl(token.avatar));

    const group = new Container();
    group.x = token.x;
    group.y = token.y;
    group.eventMode = 'static';
    group.cursor = 'grab';
    group.hitArea = new Circle(0, 0, radius + 6);

    const lightGraphics = new Graphics();
    group.addChild(lightGraphics);

    const auraGraphics = new Graphics();
    group.addChild(auraGraphics);

    const turnRing = new Graphics();
    turnRing.name = 'turn-ring';
    turnRing.circle(0, 0, radius + 7).stroke({ width: 3, color: 0x22d3ee });
    turnRing.visible = token.id === activeTurnId;
    group.addChild(turnRing);

    const ring = new Graphics();
    ring.name = 'selection-ring';
    ring.circle(0, 0, radius + 3.5).stroke({ width: 2.5, color: 0xfacc15 });
    ring.visible = token.id === selectedTokenId;
    group.addChild(ring);

    const facingGraphics = new Graphics();
    group.addChild(facingGraphics);

    const baseGraphics = new Graphics();
    group.addChild(baseGraphics);

    const standeeGroup = new Container();
    group.addChild(standeeGroup);

    const bgCircle = new Graphics();
    if (!(token.display_2d === 'image' && hasAvatar)) {
      bgCircle.circle(0, 0, radius).fill(token.color);
    }
    standeeGroup.addChild(bgCircle);

    const avatarContainer = new Container();
    standeeGroup.addChild(avatarContainer);

    const borderCircle = new Graphics();
    if (!(token.display_2d === 'image' && hasAvatar)) {
      borderCircle.circle(0, 0, radius).stroke({ width: 2.5, color: 0xf8fafc });
    }
    standeeGroup.addChild(borderCircle);

    const barWidth = radius * 2;
    const hpBarBg = new Graphics();
    hpBarBg
      .roundRect(-barWidth / 2, -radius - 10, barWidth, 5, 2)
      .fill({ color: 0x020617, alpha: 0.85 })
      .stroke({ width: 1, color: 0x475569 });
    standeeGroup.addChild(hpBarBg);

    const hpBarFill = new Graphics();
    standeeGroup.addChild(hpBarFill);

    const conditionsGraphics = new Graphics();
    standeeGroup.addChild(conditionsGraphics);

    const labelText = new Text({
      text: token.label,
      style: {
        fontFamily: 'system-ui, sans-serif',
        fontSize: 12,
        fill: 0xf8fafc,
        fontWeight: 'bold',
        stroke: { color: 0x020617, width: 3 },
      },
    });
    labelText.anchor.set(0.5, 0);
    labelText.y = radius + 5;
    standeeGroup.addChild(labelText);

    group.on('pointerdown', (e) => {
      if (e.button === 2 || e.button === 1) return;
      if (e.button !== 0 || tool !== 'select' || e.altKey || e.ctrlKey) return;
      e.stopPropagation();
      if (!worldLayer) return;

      const latest = tokens.find((t) => t.id === token.id) ?? token;
      if (e.shiftKey) {
        const exists = selectedTokenIds.includes(token.id);
        const nextIds = exists
          ? selectedTokenIds.filter((id) => id !== token.id)
          : [...selectedTokenIds, token.id];
        onSelectTokens?.(nextIds);
        onSelectToken(nextIds[0] ?? null);
        return;
      }

      if (!selectedTokenIds.includes(token.id)) {
        onSelectTokens?.([token.id]);
      }
      onSelectToken(token.id);
      if (!canControlToken(latest)) {
        onUnauthorizedDrag?.(latest.label);
        return;
      }

      draggingId = token.id;
      dragOriginWorld = { x: group.x, y: group.y };
      groupDragOrigins.clear();
      if (selectedTokenIds.length > 1 && selectedTokenIds.includes(token.id)) {
        for (const sid of selectedTokenIds) {
          const sEntry = tokenSprites.get(sid);
          const sTok = tokens.find((t) => t.id === sid);
          if (sEntry && sTok && canControlToken(sTok)) {
            groupDragOrigins.set(sid, { x: sEntry.container.x, y: sEntry.container.y });
          }
        }
      }
      const localPos = worldLayer.toLocal(e.global);
      dragOffset = {
        x: localPos.x - group.x,
        y: localPos.y - group.y,
      };
    });

    const entry: TokenEntry = {
      container: group,
      standeeGroup,
      baseGraphics,
      size,
      color: token.color,
      display2d: token.display_2d ?? 'circle',
      gridSize: gs,
      hasAvatar,
      layer: normalizeLayer(token.layer),
      display3d: token.display_3d ?? 'standee',
      radius,
      lightGraphics,
      auraGraphics,
      facingGraphics,
      hpBarFill,
      conditionsGraphics,
      labelText,
      avatarContainer,
      loadedAvatar: null,
    };

    entry.labelText.visible = token.hide_name ? isGm : true;
    entry.labelText.alpha = token.hide_name && isGm ? 0.55 : 1;
    updateTokenLight(entry, token);
    updateAura(entry, token);
    updateFacing(entry, token);
    updateHpBar(entry, token);
    updateConditions(entry, token);
    updateTokenAvatar(entry, token.avatar);
    updateToken3DTransform(entry);

    return entry;
  }

  $effect(() => {
    redrawGrid(grid);
  });

  $effect(() => {
    void grid.size;
    void grid.map_cols;
    void grid.map_rows;
    applyMapSize();
  });

  $effect(() => {
    syncMap(mapUrl);
  });

  $effect(() => {
    redrawTemplates(templates);
  });

  $effect(() => {
    redrawDrawings(drawings, isGm);
  });

  $effect(() => {
    void grid.size;
    syncTokens(tokens, selectedTokenId, selectedTokenIds, activeTurnId);
  });

  $effect(() => {
    redrawAmbient(ambientLight, ambience);
  });

  $effect(() => {
    if (lightningSeq > 0 && lightningSeq !== lastLightningSeq) {
      lastLightningSeq = lightningSeq;
      lightningAlpha = 0.65;
    }
  });

  $effect(() => {
    if (cameraFocus && cameraFocus.id !== lastCameraFocusId && worldLayer && app) {
      lastCameraFocusId = cameraFocus.id;
      if (cameraFocus.zoom) {
        camZoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, cameraFocus.zoom));
      }
      camX = cameraFocus.x;
      camY = cameraFocus.y;
      applyCameraTransform();
      emitViewportCenter();
    }
  });

  $effect(() => {
    void view3D;
    void tiltDeg;
    void yawDeg;
    void standees3D;
    applyCameraTransform();
    redrawProps(props, isGm);
  });

  $effect(() => {
    void isGm;
    void isPreviewAsPlayer;
    void activeLayer;
    void layersState;
    void fogMemory.sceneId;
    void fogMemory.revision;
    void fogMemory.shapes.length;
    void sceneId;
    void fogResetSeq;
    applyLayersVisibility(isGm, activeLayer, layersState);
    redrawProps(props, isGm);
    syncTokens(tokens, selectedTokenId, selectedTokenIds, activeTurnId);
    redrawFog(
      fogEnabled,
      fogExplorer,
      fogReveals,
      fogMemory,
      walls,
      tokens,
      props,
      isGm,
      isPreviewAsPlayer,
      playerId,
      sceneId,
      fogResetSeq
    );
  });

  $effect(() => {
    redrawWallsAndDoors(walls, isGm, selectedWallId);
  });

  $effect(() => {
    redrawPins(pins, isGm);
  });

  $effect(() => {
    redrawTrails(tokens, showMovementTrail, isGm);
  });

  $effect(() => {
    redrawSpawnZone(spawnZone, isGm);
  });

  $effect(() => {
    if (latestPing && latestPing.id !== lastPingId) {
      lastPingId = latestPing.id;
      spawnPing(latestPing);
    }
  });

  onDestroy(() => {
    isDestroyed = true;
    resizeObserver?.disconnect();
    resizeObserver = null;
    app?.destroy(true, { children: true });
    app = null;
  });
</script>

<div
  class="board-container"
  class:ruler-cursor={tool !== 'select'}
  role="application"
  aria-label="Tablero VTT"
  bind:this={containerEl}
  onwheel={handleWheel}
  oncontextmenu={(e) => e.preventDefault()}
>
  {#if !view3D}
    <div
      class="zoom2d-hud"
      role="group"
      aria-label="Controles de zoom del tablero 2D"
      onpointerdown={(e) => e.stopPropagation()}
      onwheel={(e) => e.stopPropagation()}
    >
      <button
        type="button"
        class="zoom2d-btn"
        onclick={() => zoomBy(1 / BOARD_ZOOM_STEP)}
        disabled={(cameraLocked && !isGm) || camZoomPct <= Math.round(BOARD_MIN_ZOOM * 100)}
        title="Alejar (−)"
        aria-label="Alejar zoom"
      >
        −
      </button>
      <button
        type="button"
        class="zoom2d-pct"
        onclick={resetZoom100}
        disabled={cameraLocked && !isGm}
        title="Restablecer zoom al 100%"
        aria-label="Restablecer zoom al 100%"
      >
        {camZoomPct}%
      </button>
      <button
        type="button"
        class="zoom2d-btn"
        onclick={() => zoomBy(BOARD_ZOOM_STEP)}
        disabled={(cameraLocked && !isGm) || camZoomPct >= Math.round(BOARD_MAX_ZOOM * 100)}
        title="Acercar (+)"
        aria-label="Acercar zoom"
      >
        +
      </button>
      <button
        type="button"
        class="zoom2d-btn zoom2d-fit"
        onclick={fitCameraToMap}
        disabled={cameraLocked && !isGm}
        title="Centrar / ajustar al mapa"
        aria-label="Centrar y ajustar cámara al mapa"
      >
        ⌖
      </button>
    </div>
  {/if}
</div>

<style>
  .board-container {
    width: 100%;
    height: 100%;
    overflow: hidden;
    position: relative;
  }

  .board-container.ruler-cursor {
    cursor: crosshair;
  }

  .board-container :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }

  .zoom2d-hud {
    position: absolute;
    top: 0.7rem;
    right: 0.7rem;
    z-index: 12;
    display: inline-flex;
    align-items: center;
    gap: 0.2rem;
    padding: 0.25rem;
    border-radius: 9px;
    background: rgba(15, 23, 42, 0.88);
    border: 1px solid #334155;
    box-shadow: 0 4px 14px rgba(2, 6, 23, 0.45);
    backdrop-filter: blur(6px);
  }

  .zoom2d-btn,
  .zoom2d-pct {
    background: #1e293b;
    color: #e2e8f0;
    border: 1px solid #334155;
    border-radius: 6px;
    height: 26px;
    font-size: 0.78rem;
    font-weight: 600;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0 0.42rem;
    line-height: 1;
  }

  .zoom2d-btn {
    min-width: 26px;
    font-size: 0.92rem;
  }

  .zoom2d-pct {
    min-width: 46px;
    font-variant-numeric: tabular-nums;
  }

  .zoom2d-btn:hover:not(:disabled),
  .zoom2d-pct:hover:not(:disabled) {
    background: #334155;
    border-color: #60a5fa;
  }

  .zoom2d-btn:disabled,
  .zoom2d-pct:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  :global(.layout.light-theme) .zoom2d-hud {
    background: rgba(255, 255, 255, 0.92);
    border-color: #cbd5e1;
    box-shadow: 0 4px 14px rgba(15, 23, 42, 0.14);
  }

  :global(.layout.light-theme) .zoom2d-btn,
  :global(.layout.light-theme) .zoom2d-pct {
    background: #f1f5f9;
    color: #0f172a;
    border-color: #cbd5e1;
  }

  :global(.layout.light-theme) .zoom2d-btn:hover:not(:disabled),
  :global(.layout.light-theme) .zoom2d-pct:hover:not(:disabled) {
    background: #e2e8f0;
    border-color: #3b82f6;
  }

  @media (max-width: 720px) {
    .zoom2d-hud {
      top: 0.45rem;
      right: 0.45rem;
    }
  }
</style>
