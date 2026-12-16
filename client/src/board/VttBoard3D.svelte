<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as THREE from 'three';
  import { buildMiniatureMesh } from '../lib/models3d/miniaturesCatalog';
  import { buildSceneryMesh } from '../lib/models3d/sceneryCatalog';
  import { disposeGroupResources } from '../lib/models3d/thumbnailRenderer';
  import { canControlTokenInClient, canToggleDoorInBoard, getDoorCursor } from '../lib/board2d';
  import { sanitizeMediaUrl } from '../lib/security';
  import {
    DEFAULT_AMBIENCE,
    type AmbientSettings,
    type GridConfig,
    type LayerConfig,
    type MapPing,
    type MapProp,
    type SpawnZone,
    type Token,
    type TokenLayer,
    type Wall,
  } from '../lib/protocol';
  import type { BoardTool } from './VttBoard.svelte';

  interface Props {
    tokens: Token[];
    mapUrl: string | null;
    grid: GridConfig;
    tool: BoardTool;
    activeLayer?: TokenLayer;
    layersState?: Record<string, LayerConfig>;
    isGm: boolean;
    userName: string;
    playerId?: string | null;
    selectedTokenId: string | null;
    activeTurnId: string | null;
    latestPing: MapPing | null;
    fogEnabled: boolean;
    walls: Wall[];
    props?: MapProp[];
    ambience?: AmbientSettings;
    lightningSeq?: number;
    tiltDeg?: number;
    yawDeg?: number;
    standees3D?: boolean;
    cameraFocus?: { id: number; x: number; y: number; zoom?: number } | null;
    showMovementTrail?: boolean;
    cameraLocked?: boolean;
    spawnZone?: SpawnZone | null;
    onSetSpawnZone?: (x: number, y: number) => void;
    onSelectToken: (id: string | null) => void;
    onSelectTokens?: (ids: string[]) => void;
    onMoveToken: (id: string, x: number, y: number) => void;
    onToggleDoor: (id: string) => void;
    onPingMap: (x: number, y: number) => void;
    onViewportCenterChange?: (x: number, y: number, zoom: number) => void;
    onBlockedMove?: () => void;
    onUnauthorizedDrag?: (label: string) => void;
  }

  let {
    tokens,
    mapUrl,
    grid,
    tool,
    activeLayer = 'tokens',
    layersState = {},
    isGm,
    userName,
    playerId = null,
    selectedTokenId,
    activeTurnId,
    latestPing,
    fogEnabled,
    walls,
    props = [],
    ambience = DEFAULT_AMBIENCE,
    lightningSeq = 0,
    tiltDeg = 48,
    yawDeg = 0,
    standees3D = true,
    cameraFocus = null,
    showMovementTrail = false,
    cameraLocked = false,
    spawnZone = null,
    onSetSpawnZone,
    onSelectToken,
    onSelectTokens,
    onMoveToken,
    onToggleDoor,
    onPingMap,
    onViewportCenterChange,
    onBlockedMove,
    onUnauthorizedDrag,
  }: Props = $props();

  let containerEl: HTMLDivElement;
  let renderer: THREE.WebGLRenderer | null = null;
  let scene: THREE.Scene | null = null;
  let camera: THREE.PerspectiveCamera | null = null;
  let resizeObs: ResizeObserver | null = null;
  let animId = 0;

  let groundMesh: THREE.Mesh | null = null;
  let gridLines: THREE.LineSegments | null = null;
  let tokensGroup: THREE.Group | null = null;
  let propsGroup: THREE.Group | null = null;
  let wallsGroup: THREE.Group | null = null;
  let lightsGroup: THREE.Group | null = null;
  let trailGroup: THREE.Group | null = null;
  let pingGroup: THREE.Group | null = null;
  let spawnMarker: THREE.Group | null = null;

  let hemiLight: THREE.HemisphereLight | null = null;
  let dirLight: THREE.DirectionalLight | null = null;
  let flashLight: THREE.DirectionalLight | null = null;

  let weatherPoints: THREE.Points | null = null;
  let weatherVelocities: Float32Array | null = null;

  const WORLD_PX = 3000;
  let camX = 420;
  let camY = 320;
  let camZoom = 1;
  let lastFocusId = 0;
  let lastPingId = 0;
  let lastLightningSeq = 0;
  let lightningBoost = 0;
  let autoLightningTimer = 4.0;
  let currentMapUrl: string | null = '__init__';
  let loadedMapTex: THREE.Texture | null = null;
  let loadedMapImg: HTMLImageElement | null = null;

  const textureLoader = new THREE.TextureLoader();
  const avatarTexCache = new Map<string, THREE.Texture>();

  // Raycast & pointer state
  const raycaster = new THREE.Raycaster();
  const pointerNdc = new THREE.Vector2();
  const groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
  const hitVec = new THREE.Vector3();

  let isPanning = false;
  let panLast = { x: 0, y: 0 };
  let draggingToken: { token: Token; obj: THREE.Object3D; startX: number; startY: number } | null = null;
  let tokenMeshMap = new Map<string, THREE.Object3D>();
  let doorMeshList: THREE.Object3D[] = [];
  let activePings: { mesh: THREE.Mesh; elapsed: number }[] = [];

  function cellScale(): number {
    return Math.max(20, grid.size || 50);
  }

  function to3DX(px: number): number {
    return px / cellScale();
  }
  function to3DZ(py: number): number {
    return py / cellScale();
  }

  function isLayerVisible3D(layer: string): boolean {
    if (layer === 'gm') return isGm;
    const cfg = layersState[layer];
    if (cfg?.hidden) return isGm && activeLayer === layer;
    return true;
  }

  function canControlToken(tok: Token): boolean {
    return canControlTokenInClient(tok, {
      effectiveIsGm: isGm,
      playerId,
      layersState,
      gmBypassesLayerLock: true,
    });
  }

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
      if ((w.kind ?? 'wall') === 'door' && w.open) continue;
      if (segmentsIntersect(x1, y1, x2, y2, w.x1, w.y1, w.x2, w.y2)) return true;
    }
    return false;
  }

  function updateCameraPose() {
    if (!camera) return;
    const gs = cellScale();
    const tx = camX / gs;
    const tz = camY / gs;
    const dist = Math.max(4, Math.min(46, 15 / Math.max(0.25, camZoom)));
    // tiltDeg: 20..62 (higher = closer to horizon/low-angle, lower = top-down)
    const elevRad = (Math.max(18, Math.min(82, 90 - tiltDeg)) * Math.PI) / 180;
    const yawRad = (yawDeg * Math.PI) / 180;

    const horiz = dist * Math.cos(elevRad);
    const height = dist * Math.sin(elevRad);
    camera.position.set(
      tx + Math.sin(yawRad) * horiz,
      height,
      tz + Math.cos(yawRad) * horiz
    );
    camera.lookAt(tx, 0.25, tz);
  }

  function makeLabelSprite(tok: Token): THREE.Sprite {
    const canvas = document.createElement('canvas');
    canvas.width = 256;
    canvas.height = 64;
    const ctx = canvas.getContext('2d');
    if (ctx) {
      const pct = Math.max(0, Math.min(1, tok.hp / Math.max(1, tok.max_hp)));
      ctx.fillStyle = 'rgba(2,6,23,0.82)';
      ctx.fillRect(38, 8, 180, 12);
      ctx.fillStyle = pct > 0.6 ? '#22c55e' : pct > 0.25 ? '#eab308' : '#ef4444';
      ctx.fillRect(40, 10, Math.round(176 * pct), 8);

      const showName = !(tok.hide_name && !isGm);
      if (showName) {
        ctx.font = 'bold 20px system-ui, sans-serif';
        ctx.textAlign = 'center';
        ctx.fillStyle = '#020617';
        ctx.fillText(tok.label.slice(0, 18), 129, 46);
        ctx.fillStyle = tok.hide_name ? '#94a3b8' : '#f8fafc';
        ctx.fillText(tok.label.slice(0, 18), 128, 45);
      }
    }
    const tex = new THREE.CanvasTexture(canvas);
    const mat = new THREE.SpriteMaterial({ map: tex, transparent: true, depthTest: false });
    const spr = new THREE.Sprite(mat);
    spr.scale.set(1.5, 0.38, 1);
    return spr;
  }

  function getCachedTexture(url: string): THREE.Texture | null {
    const safeUrl = sanitizeMediaUrl(url);
    if (!safeUrl) return null;
    const found = avatarTexCache.get(safeUrl);
    if (found) return found;
    const tex = new THREE.Texture();
    tex.colorSpace = THREE.SRGBColorSpace;
    const img = new Image();
    img.referrerPolicy = 'no-referrer';
    if (!safeUrl.startsWith('data:')) img.crossOrigin = 'anonymous';
    img.onload = () => {
      tex.image = img;
      tex.needsUpdate = true;
    };
    img.src = safeUrl;
    avatarTexCache.set(safeUrl, tex);
    return tex;
  }

  function clearGroup(grp: THREE.Group | null) {
    if (!grp) return;
    while (grp.children.length > 0) {
      const ch = grp.children[0];
      grp.remove(ch);
      disposeGroupResources(ch);
    }
  }

  function rebuildGrid() {
    if (!scene) return;
    if (gridLines) {
      scene.remove(gridLines);
      gridLines.geometry.dispose();
      (gridLines.material as THREE.Material).dispose();
      gridLines = null;
    }
    const alpha = Math.max(0, Math.min(1, grid.alpha ?? 0.45));
    if (alpha <= 0.01) return;

    const gs = cellScale();
    const cells = Math.ceil(WORLD_PX / gs);
    const ox = (((grid.offset_x % gs) + gs) % gs) / gs;
    const oy = (((grid.offset_y % gs) + gs) % gs) / gs;
    const verts: number[] = [];
    for (let i = 0; i <= cells; i++) {
      const x = i + ox;
      verts.push(x, 0.012, 0, x, 0.012, cells);
      const z = i + oy;
      verts.push(0, 0.012, z, cells, 0.012, z);
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.Float32BufferAttribute(verts, 3));
    const mat = new THREE.LineBasicMaterial({ color: 0x475569, transparent: true, opacity: alpha });
    gridLines = new THREE.LineSegments(geo, mat);
    scene.add(gridLines);
  }

  function applyMapTexScale() {
    if (!loadedMapTex || !loadedMapImg) return;
    const gs = cellScale();
    const cols = grid.map_cols ?? 0;
    const rows = grid.map_rows ?? 0;
    const dispW = cols > 0 && rows > 0 ? cols * gs : Math.max(1, loadedMapImg.width);
    const dispH = cols > 0 && rows > 0 ? rows * gs : Math.max(1, loadedMapImg.height);
    loadedMapTex.repeat.set(WORLD_PX / dispW, WORLD_PX / dispH);
    loadedMapTex.offset.set(0, 1 - WORLD_PX / dispH);
    loadedMapTex.needsUpdate = true;
  }

  function rebuildMap() {
    const safeMapUrl = sanitizeMediaUrl(mapUrl);
    if (!groundMesh || safeMapUrl === currentMapUrl) return;
    currentMapUrl = safeMapUrl;
    const mat = groundMesh.material as THREE.MeshStandardMaterial;
    if (loadedMapTex) {
      loadedMapTex.dispose();
      loadedMapTex = null;
    }
    loadedMapImg = null;
    if (!safeMapUrl) {
      mat.map = null;
      mat.color.set('#1e293b');
      mat.needsUpdate = true;
      return;
    }
    const img = new Image();
    img.referrerPolicy = 'no-referrer';
    if (!safeMapUrl.startsWith('data:')) img.crossOrigin = 'anonymous';
    img.onload = () => {
      if (!groundMesh || currentMapUrl !== safeMapUrl) return;
      const tex = new THREE.Texture(img);
      tex.colorSpace = THREE.SRGBColorSpace;
      loadedMapImg = img;
      loadedMapTex = tex;
      applyMapTexScale();
      mat.map = tex;
      mat.color.set('#ffffff');
      mat.needsUpdate = true;
    };
    img.src = safeMapUrl;
  }

  function rebuildWalls() {
    clearGroup(wallsGroup);
    doorMeshList = [];
    if (!wallsGroup) return;

    const wallMat = new THREE.MeshStandardMaterial({ color: 0x475569, roughness: 0.85, flatShading: true });
    const glassMat = new THREE.MeshStandardMaterial({
      color: 0x38bdf8,
      transparent: true,
      opacity: 0.45,
      roughness: 0.2,
    });
    const doorMat = new THREE.MeshStandardMaterial({ color: 0x92400e, roughness: 0.7 });
    const lockedDoorMat = new THREE.MeshStandardMaterial({ color: 0x7f1d1d, roughness: 0.65 });
    const secretDoorMat = new THREE.MeshStandardMaterial({
      color: 0x9333ea,
      transparent: true,
      opacity: 0.65,
      roughness: 0.5,
    });

    for (const w of walls) {
      const x1 = to3DX(w.x1);
      const z1 = to3DZ(w.y1);
      const x2 = to3DX(w.x2);
      const z2 = to3DZ(w.y2);
      const len = Math.hypot(x2 - x1, z2 - z1);
      if (len < 0.05) continue;
      const angle = Math.atan2(z2 - z1, x2 - x1);
      const kind = w.kind ?? 'wall';
      const isSecretHidden = Boolean(w.secret && !w.revealed);
      if (!isGm && isSecretHidden) continue;

      const holder = new THREE.Group();
      holder.position.set((x1 + x2) / 2, 0, (z1 + z2) / 2);
      holder.rotation.y = -angle;

      if (kind === 'door') {
        const mat = isSecretHidden
          ? secretDoorMat.clone()
          : w.locked
            ? lockedDoorMat.clone()
            : doorMat.clone();
        const mesh = new THREE.Mesh(new THREE.BoxGeometry(len, 1.35, 0.14), mat);
        mesh.position.y = 0.675;
        if (w.open) {
          mesh.rotation.y = Math.PI / 2.3;
          mesh.position.z = len * 0.35;
        }
        mesh.userData.doorId = w.id;
        mesh.userData.locked = Boolean(w.locked);
        doorMeshList.push(mesh);
        holder.add(mesh);
      } else if (kind === 'window') {
        const sill = new THREE.Mesh(new THREE.BoxGeometry(len, 0.45, 0.16), wallMat.clone());
        sill.position.y = 0.225;
        const pane = new THREE.Mesh(new THREE.BoxGeometry(len, 0.7, 0.06), glassMat.clone());
        pane.position.y = 0.8;
        const top = new THREE.Mesh(new THREE.BoxGeometry(len, 0.25, 0.16), wallMat.clone());
        top.position.y = 1.275;
        holder.add(sill, pane, top);
      } else {
        const wallMesh = new THREE.Mesh(new THREE.BoxGeometry(len, 1.4, 0.18), wallMat.clone());
        wallMesh.position.y = 0.7;
        wallMesh.castShadow = true;
        wallMesh.receiveShadow = true;
        holder.add(wallMesh);
      }
      wallsGroup.add(holder);
    }

    wallMat.dispose();
    glassMat.dispose();
    doorMat.dispose();
    lockedDoorMat.dispose();
    secretDoorMat.dispose();
  }

  function rebuildProps() {
    clearGroup(propsGroup);
    if (!propsGroup) return;
    const gs = cellScale();

    for (const p of props) {
      if (!isLayerVisible3D(p.layer)) continue;
      const g = new THREE.Group();
      g.position.set(to3DX(p.x), 0, to3DZ(p.y));
      g.rotation.y = -((p.rotation ?? 0) * Math.PI) / 180;

      if (p.model_id) {
        const mesh = buildSceneryMesh(p.model_id);
        const s = Math.max(0.45, (Math.max(p.width, p.height) / gs) * 0.7);
        mesh.scale.setScalar(s);
        g.add(mesh);
      } else if (p.image_url) {
        const tex = getCachedTexture(p.image_url);
        const plane = new THREE.Mesh(
          new THREE.PlaneGeometry(p.width / gs, p.height / gs),
          new THREE.MeshStandardMaterial({ map: tex, transparent: true, side: THREE.DoubleSide })
        );
        plane.rotation.x = -Math.PI / 2;
        plane.position.y = 0.04;
        g.add(plane);
      } else {
        const box = new THREE.Mesh(
          new THREE.BoxGeometry((p.width / gs) * 0.75, 0.65, (p.height / gs) * 0.75),
          new THREE.MeshStandardMaterial({ color: p.light_radius > 0 ? '#f59e0b' : '#64748b' })
        );
        box.position.y = 0.32;
        g.add(box);
      }
      propsGroup.add(g);
    }
  }

  function tokenTeamColor(tok: Token): string {
    const t = tok.team ?? (tok.layer === 'rivals' ? 'rivals' : 'players');
    if (t === 'rivals') return '#ef4444';
    if (t === 'allies') return '#22c55e';
    if (t === 'neutral') return '#eab308';
    return '#3b82f6';
  }

  function rebuildTokens() {
    clearGroup(tokensGroup);
    tokenMeshMap.clear();
    if (!tokensGroup) return;

    const allyPositions = tokens
      .filter((t) => (t.team ?? 'players') === 'players')
      .map((t) => ({ x: t.x, y: t.y, r: Math.max(120, t.vision_range || 250) }));

    for (const tok of tokens) {
      if (!isLayerVisible3D(tok.layer)) continue;

      if (!isGm && fogEnabled && allyPositions.length > 0 && (tok.team ?? 'players') !== 'players') {
        const seen = allyPositions.some((a) => Math.hypot(a.x - tok.x, a.y - tok.y) <= a.r);
        if (!seen) continue;
      }

      const grp = new THREE.Group();
      grp.position.set(to3DX(tok.x), 0, to3DZ(tok.y));
      grp.userData.tokenId = tok.id;

      const rad = Math.max(0.36, (tok.size || 1) * 0.44);
      const isSelected = tok.id === selectedTokenId;
      const isTurn = tok.id === activeTurnId;

      // Peana circular 3D
      const base = new THREE.Mesh(
        new THREE.CylinderGeometry(rad, rad * 1.05, 0.08, 24),
        new THREE.MeshStandardMaterial({
          color: tokenTeamColor(tok),
          roughness: 0.45,
          metalness: 0.2,
        })
      );
      base.position.y = 0.04;
      base.userData.tokenId = tok.id;
      grp.add(base);

      if (isSelected || isTurn) {
        const ring = new THREE.Mesh(
          new THREE.RingGeometry(rad + 0.03, rad + 0.1, 24),
          new THREE.MeshBasicMaterial({
            color: isTurn ? 0x22d3ee : 0xfacc15,
            side: THREE.DoubleSide,
          })
        );
        ring.rotation.x = -Math.PI / 2;
        ring.position.y = 0.02;
        grp.add(ring);
      }

      const mode = tok.display_3d ?? 'standee';
      let topY = 0.35;

      if (mode === 'flat' || !standees3D) {
        const flatTex = tok.avatar ? getCachedTexture(tok.avatar) : null;
        const discMat = flatTex
          ? new THREE.MeshStandardMaterial({ map: flatTex, roughness: 0.6 })
          : new THREE.MeshStandardMaterial({ color: tok.color, roughness: 0.6 });
        const disc = new THREE.Mesh(new THREE.CylinderGeometry(rad * 0.88, rad * 0.88, 0.03, 24), discMat);
        disc.position.y = 0.095;
        disc.userData.tokenId = tok.id;
        grp.add(disc);
        topY = 0.55;
      } else if (mode === 'model3d' && tok.model_id) {
        const model = buildMiniatureMesh(tok.model_id, tok.color);
        model.scale.setScalar(Math.max(0.85, (tok.size || 1) * 0.85));
        model.position.y = 0.08;
        model.rotation.y = -((tok.rotation ?? 0) * Math.PI) / 180;
        model.traverse((obj) => {
          obj.userData.tokenId = tok.id;
        });
        grp.add(model);
        topY = 1.35 * (tok.size || 1);
      } else {
        // Standee vertical con textura de avatar o color
        const standH = 1.15 * Math.max(0.85, tok.size || 1);
        const standW = rad * 1.5;
        const standTex = tok.avatar ? getCachedTexture(tok.avatar) : null;
        const standMat = standTex
          ? new THREE.MeshStandardMaterial({
              map: standTex,
              transparent: true,
              side: THREE.DoubleSide,
              roughness: 0.55,
            })
          : new THREE.MeshStandardMaterial({ color: tok.color, side: THREE.DoubleSide, roughness: 0.55 });
        const stand = new THREE.Mesh(new THREE.PlaneGeometry(standW, standH), standMat);
        stand.position.y = 0.08 + standH / 2;
        stand.rotation.y = (yawDeg * Math.PI) / 180;
        stand.userData.tokenId = tok.id;
        grp.add(stand);
        topY = standH + 0.25;
      }

      const labelSpr = makeLabelSprite(tok);
      labelSpr.position.y = topY + 0.28;
      grp.add(labelSpr);

      tokensGroup.add(grp);
      tokenMeshMap.set(tok.id, grp);
    }
  }

  function rebuildLightsAndAmbience() {
    if (!scene) return;
    clearGroup(lightsGroup);

    const skyColors: Record<AmbientSettings['sky_preset'], number> = {
      default: 0x090d16,
      twilight: 0x1e1b4b,
      starry: 0x020617,
      crimson: 0x2c0b0e,
      cavern: 0x050507,
    };
    const bgHex = skyColors[ambience.sky_preset] ?? 0x090d16;
    scene.background = new THREE.Color(bgHex);
    scene.fog =
      ambience.fog_density > 0.01
        ? new THREE.FogExp2(bgHex, ambience.fog_density * 0.07)
        : null;

    const tint = new THREE.Color(ambience.light_color || '#ffffff');
    const intensity = Math.max(0.1, ambience.light_intensity ?? 1);

    if (hemiLight) {
      hemiLight.color.copy(tint);
      hemiLight.intensity = 0.45 * intensity;
    }
    if (dirLight) {
      dirLight.color.copy(tint);
      dirLight.intensity = 1.05 * intensity + lightningBoost;
      const sunRad = (ambience.sun_angle * Math.PI) / 180;
      const gs = cellScale();
      const cx = camX / gs;
      const cz = camY / gs;
      dirLight.position.set(cx + Math.cos(sunRad) * 20, 18, cz + Math.sin(sunRad) * 20);
      dirLight.target.position.set(cx, 0, cz);
      dirLight.target.updateMatrixWorld();
    }

    if (!lightsGroup) return;
    // Reunir todas las fuentes puntuales (Tokens + Props) y tomar las 12 más cercanas a la cámara
    const gs = cellScale();
    const sources: { x: number; z: number; range: number; color: string; dist: number; y: number }[] = [];

    for (const tok of tokens) {
      if ((tok.light_radius ?? 0) > 0 && isLayerVisible3D(tok.layer)) {
        sources.push({
          x: tok.x / gs,
          z: tok.y / gs,
          range: Math.max(2, (tok.light_radius ?? 0) / gs),
          color: tok.light_color ?? '#f59e0b',
          dist: Math.hypot(tok.x - camX, tok.y - camY),
          y: 0.75,
        });
      }
    }
    for (const p of props) {
      if (p.light_radius > 0 && isLayerVisible3D(p.layer)) {
        sources.push({
          x: p.x / gs,
          z: p.y / gs,
          range: Math.max(2, p.light_radius / gs),
          color: p.light_color ?? '#f59e0b',
          dist: Math.hypot(p.x - camX, p.y - camY),
          y: 0.9,
        });
      }
    }
    sources.sort((a, b) => a.dist - b.dist);
    for (const s of sources.slice(0, 12)) {
      const pl = new THREE.PointLight(s.color, 3.2, s.range * 1.6, 1.4);
      pl.position.set(s.x, s.y, s.z);
      lightsGroup.add(pl);
    }
  }

  function rebuildTrailsAndSpawn() {
    clearGroup(trailGroup);
    if (trailGroup && showMovementTrail) {
      for (const tok of tokens) {
        if (!isLayerVisible3D(tok.layer)) continue;
        const pts = tok.last_trail ?? [];
        if (pts.length < 2) continue;
        const vecs = pts.map((pt) => new THREE.Vector3(to3DX(pt.x), 0.05, to3DZ(pt.y)));
        const geo = new THREE.BufferGeometry().setFromPoints(vecs);
        const line = new THREE.Line(
          geo,
          new THREE.LineBasicMaterial({ color: tok.color || '#38bdf8', transparent: true, opacity: 0.85 })
        );
        trailGroup.add(line);
      }
    }

    clearGroup(spawnMarker);
    if (spawnMarker && spawnZone && isGm) {
      const ring = new THREE.Mesh(
        new THREE.RingGeometry(0.42, 0.55, 24),
        new THREE.MeshBasicMaterial({ color: 0x34d399, side: THREE.DoubleSide })
      );
      ring.rotation.x = -Math.PI / 2;
      ring.position.set(to3DX(spawnZone.x), 0.03, to3DZ(spawnZone.y));
      spawnMarker.add(ring);
    }
  }

  function rebuildWeatherParticles() {
    if (!scene) return;
    if (weatherPoints) {
      scene.remove(weatherPoints);
      weatherPoints.geometry.dispose();
      (weatherPoints.material as THREE.Material).dispose();
      weatherPoints = null;
      weatherVelocities = null;
    }

    const totalAmt = Math.max(ambience.rain_pct, ambience.snow_pct, ambience.wind_speed * 6);
    if (totalAmt <= 1) return;

    const count = Math.min(450, Math.max(80, Math.round(totalAmt * 4)));
    const positions = new Float32Array(count * 3);
    const velocities = new Float32Array(count * 3);
    const isRain = ambience.rain_pct >= ambience.snow_pct && ambience.rain_pct > 0;
    const isSnow = ambience.snow_pct > ambience.rain_pct;

    const gs = cellScale();
    const cx = camX / gs;
    const cz = camY / gs;

    for (let i = 0; i < count; i++) {
      positions[i * 3] = cx + (Math.random() - 0.5) * 28;
      positions[i * 3 + 1] = Math.random() * 14;
      positions[i * 3 + 2] = cz + (Math.random() - 0.5) * 28;

      velocities[i * 3] = (ambience.wind_speed * 0.45) + (Math.random() - 0.5) * 0.8;
      velocities[i * 3 + 1] = isRain ? -(11 + Math.random() * 5) : isSnow ? -(1.8 + Math.random()) : -(0.4 + Math.random() * 0.4);
      velocities[i * 3 + 2] = (Math.random() - 0.5) * 0.8;
    }

    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    const color = isRain ? 0x93c5fd : isSnow ? 0xf8fafc : 0xfbbf24;
    const mat = new THREE.PointsMaterial({
      color,
      size: isRain ? 0.08 : 0.14,
      transparent: true,
      opacity: 0.78,
    });
    weatherPoints = new THREE.Points(geo, mat);
    weatherVelocities = velocities;
    scene.add(weatherPoints);
  }

  function updateNdc(e: PointerEvent) {
    const rect = containerEl.getBoundingClientRect();
    pointerNdc.x = ((e.clientX - rect.left) / rect.width) * 2 - 1;
    pointerNdc.y = -((e.clientY - rect.top) / rect.height) * 2 + 1;
  }

  function handlePointerDown(e: PointerEvent) {
    if (!camera || !renderer) return;
    updateNdc(e);
    raycaster.setFromCamera(pointerNdc, camera);

    if (e.button === 2 || e.button === 1) {
      if (cameraLocked && !isGm) return;
      isPanning = true;
      panLast = { x: e.clientX, y: e.clientY };
      return;
    }
    if (e.button !== 0) return;

    if (e.altKey || tool === 'ping') {
      if (raycaster.ray.intersectPlane(groundPlane, hitVec)) {
        const gs = cellScale();
        onPingMap(hitVec.x * gs, hitVec.z * gs);
      }
      return;
    }

    if (tool === 'spawn_zone') {
      if (raycaster.ray.intersectPlane(groundPlane, hitVec)) {
        const gs = cellScale();
        const sx = Math.round((hitVec.x * gs - grid.offset_x - gs / 2) / gs) * gs + gs / 2 + grid.offset_x;
        const sy = Math.round((hitVec.z * gs - grid.offset_y - gs / 2) / gs) * gs + gs / 2 + grid.offset_y;
        onSetSpawnZone?.(sx, sy);
      }
      return;
    }

    // 1. Puertas clicables
    const doorHits = raycaster.intersectObjects(doorMeshList, false);
    if (doorHits.length > 0) {
      const hitObj = doorHits[0].object;
      const did = hitObj.userData.doorId as string | undefined;
      if (did) {
        if (!canToggleDoorInBoard(isGm, Boolean(hitObj.userData.locked))) {
          return;
        }
        onToggleDoor(did);
        return;
      }
    }

    // 2. Tokens
    const tokObjs = Array.from(tokenMeshMap.values());
    const tokHits = raycaster.intersectObjects(tokObjs, true);
    if (tokHits.length > 0) {
      let cur: THREE.Object3D | null = tokHits[0].object;
      let tid: string | undefined;
      while (cur && !tid) {
        tid = cur.userData.tokenId as string | undefined;
        cur = cur.parent;
      }
      if (tid) {
        const tok = tokens.find((t) => t.id === tid);
        if (tok) {
          onSelectTokens?.([tok.id]);
          onSelectToken(tok.id);
          if (!canControlToken(tok)) {
            onUnauthorizedDrag?.(tok.label);
            return;
          }
          const grp = tokenMeshMap.get(tok.id);
          if (grp) {
            draggingToken = { token: tok, obj: grp, startX: tok.x, startY: tok.y };
          }
          return;
        }
      }
    }

    onSelectToken(null);
    if (!cameraLocked || isGm) {
      isPanning = true;
      panLast = { x: e.clientX, y: e.clientY };
    }
  }

  function handlePointerMove(e: PointerEvent) {
    if (!camera) return;
    if (draggingToken) {
      updateNdc(e);
      raycaster.setFromCamera(pointerNdc, camera);
      if (raycaster.ray.intersectPlane(groundPlane, hitVec)) {
        draggingToken.obj.position.set(hitVec.x, 0, hitVec.z);
      }
      return;
    }
    if (isPanning) {
      const dx = e.clientX - panLast.x;
      const dy = e.clientY - panLast.y;
      panLast = { x: e.clientX, y: e.clientY };
      const yawRad = (yawDeg * Math.PI) / 180;
      const cosY = Math.cos(yawRad);
      const sinY = Math.sin(yawRad);
      const speed = 1 / Math.max(0.25, camZoom);
      const wx = -(dx * cosY + dy * sinY) * speed;
      const wy = -(-dx * sinY + dy * cosY) * speed;
      camX = Math.max(0, Math.min(WORLD_PX, camX + wx));
      camY = Math.max(0, Math.min(WORLD_PX, camY + wy));
      updateCameraPose();
      onViewportCenterChange?.(camX, camY, camZoom);
      return;
    }
    if (renderer) {
      updateNdc(e);
      raycaster.setFromCamera(pointerNdc, camera);
      const hoverDoors = raycaster.intersectObjects(doorMeshList, false);
      if (hoverDoors.length > 0) {
        const locked = Boolean(hoverDoors[0].object.userData.locked);
        renderer.domElement.style.cursor = getDoorCursor(isGm, locked);
      } else {
        renderer.domElement.style.cursor = 'grab';
      }
    }
  }

  function handlePointerUp() {
    isPanning = false;
    if (!draggingToken) return;
    const { token, obj, startX, startY } = draggingToken;
    draggingToken = null;
    const gs = cellScale();
    const halfSpan = ((token.size || 1) * gs) / 2;
    const rawX = obj.position.x * gs;
    const rawY = obj.position.z * gs;
    const snappedX = Math.round((rawX - grid.offset_x - halfSpan) / gs) * gs + halfSpan + grid.offset_x;
    const snappedY = Math.round((rawY - grid.offset_y - halfSpan) / gs) * gs + halfSpan + grid.offset_y;

    if (!isGm && isMovementBlocked(startX, startY, snappedX, snappedY)) {
      obj.position.set(to3DX(startX), 0, to3DZ(startY));
      onBlockedMove?.();
      return;
    }
    obj.position.set(to3DX(snappedX), 0, to3DZ(snappedY));
    onMoveToken(token.id, snappedX, snappedY);
  }

  function handleWheel(e: WheelEvent) {
    e.preventDefault();
    if (cameraLocked && !isGm) return;
    const factor = e.deltaY < 0 ? 1.1 : 0.9;
    camZoom = Math.max(0.3, Math.min(2.8, camZoom * factor));
    updateCameraPose();
    onViewportCenterChange?.(camX, camY, camZoom);
  }

  onMount(() => {
    const w = Math.max(320, containerEl.clientWidth);
    const h = Math.max(240, containerEl.clientHeight);
    renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setSize(w, h);
    renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    containerEl.appendChild(renderer.domElement);

    scene = new THREE.Scene();
    camera = new THREE.PerspectiveCamera(44, w / h, 0.1, 180);

    hemiLight = new THREE.HemisphereLight(0xffffff, 0x0f172a, 0.5);
    scene.add(hemiLight);

    dirLight = new THREE.DirectionalLight(0xffffff, 1.0);
    dirLight.castShadow = true;
    scene.add(dirLight, dirLight.target);

    flashLight = new THREE.DirectionalLight(0xe0f2fe, 0);
    flashLight.position.set(15, 25, 15);
    scene.add(flashLight);

    const gs = cellScale();
    const cells = WORLD_PX / gs;
    const groundGeo = new THREE.PlaneGeometry(cells, cells);
    groundGeo.rotateX(-Math.PI / 2);
    const groundMat = new THREE.MeshStandardMaterial({ color: 0x1e293b, roughness: 0.9 });
    groundMesh = new THREE.Mesh(groundGeo, groundMat);
    groundMesh.position.set(cells / 2, 0, cells / 2);
    groundMesh.receiveShadow = true;
    scene.add(groundMesh);

    tokensGroup = new THREE.Group();
    propsGroup = new THREE.Group();
    wallsGroup = new THREE.Group();
    lightsGroup = new THREE.Group();
    trailGroup = new THREE.Group();
    pingGroup = new THREE.Group();
    spawnMarker = new THREE.Group();
    scene.add(propsGroup, wallsGroup, tokensGroup, lightsGroup, trailGroup, pingGroup, spawnMarker);

    rebuildMap();
    rebuildGrid();
    rebuildWalls();
    rebuildProps();
    rebuildTokens();
    rebuildLightsAndAmbience();
    rebuildTrailsAndSpawn();
    rebuildWeatherParticles();
    updateCameraPose();

    resizeObs = new ResizeObserver(() => {
      if (!renderer || !camera || !containerEl) return;
      const rw = Math.max(100, containerEl.clientWidth);
      const rh = Math.max(100, containerEl.clientHeight);
      camera.aspect = rw / rh;
      camera.updateProjectionMatrix();
      renderer.setSize(rw, rh);
    });
    resizeObs.observe(containerEl);

    let lastTime = performance.now();
    const tick = (now: number) => {
      const dt = Math.min(0.1, (now - lastTime) / 1000);
      lastTime = now;

      if (ambience.auto_lightning) {
        autoLightningTimer -= dt;
        if (autoLightningTimer <= 0) {
          lightningBoost = 3.5;
          autoLightningTimer = 4 + Math.random() * 7;
        }
      }
      if (lightningBoost > 0.01) {
        lightningBoost = Math.max(0, lightningBoost - dt * 7);
        if (flashLight) flashLight.intensity = lightningBoost;
      } else if (flashLight && flashLight.intensity > 0) {
        flashLight.intensity = 0;
      }

      if (weatherPoints && weatherVelocities) {
        const attr = weatherPoints.geometry.getAttribute('position') as THREE.BufferAttribute;
        const arr = attr.array as Float32Array;
        const cx = camX / cellScale();
        const cz = camY / cellScale();
        for (let i = 0; i < arr.length; i += 3) {
          arr[i] += weatherVelocities[i] * dt;
          arr[i + 1] += weatherVelocities[i + 1] * dt;
          arr[i + 2] += weatherVelocities[i + 2] * dt;
          if (arr[i + 1] < 0) {
            arr[i] = cx + (Math.random() - 0.5) * 28;
            arr[i + 1] = 12 + Math.random() * 4;
            arr[i + 2] = cz + (Math.random() - 0.5) * 28;
          }
        }
        attr.needsUpdate = true;
      }

      for (let i = activePings.length - 1; i >= 0; i--) {
        const p = activePings[i];
        p.elapsed += dt;
        const prog = p.elapsed / 1.2;
        if (prog >= 1) {
          pingGroup?.remove(p.mesh);
          p.mesh.geometry.dispose();
          (p.mesh.material as THREE.Material).dispose();
          activePings.splice(i, 1);
        } else {
          p.mesh.scale.setScalar(1 + prog * 3.5);
          (p.mesh.material as THREE.MeshBasicMaterial).opacity = 1 - prog;
        }
      }

      if (renderer && scene && camera) {
        renderer.render(scene, camera);
      }
      animId = requestAnimationFrame(tick);
    };
    animId = requestAnimationFrame(tick);
  });

  $effect(() => {
    void mapUrl;
    rebuildMap();
  });

  $effect(() => {
    void grid;
    rebuildGrid();
  });

  $effect(() => {
    void grid.size;
    void grid.map_cols;
    void grid.map_rows;
    applyMapTexScale();
  });

  $effect(() => {
    void walls;
    void isGm;
    rebuildWalls();
  });

  $effect(() => {
    void props;
    void isGm;
    void activeLayer;
    void layersState;
    rebuildProps();
  });

  $effect(() => {
    void tokens;
    void selectedTokenId;
    void activeTurnId;
    void standees3D;
    void yawDeg;
    void isGm;
    void fogEnabled;
    void activeLayer;
    void layersState;
    rebuildTokens();
    rebuildLightsAndAmbience();
    rebuildTrailsAndSpawn();
  });

  $effect(() => {
    void ambience;
    rebuildLightsAndAmbience();
    rebuildWeatherParticles();
  });

  $effect(() => {
    void showMovementTrail;
    void spawnZone;
    rebuildTrailsAndSpawn();
  });

  $effect(() => {
    void tiltDeg;
    void yawDeg;
    updateCameraPose();
  });

  $effect(() => {
    if (cameraFocus && cameraFocus.id !== lastFocusId) {
      lastFocusId = cameraFocus.id;
      camX = cameraFocus.x;
      camY = cameraFocus.y;
      if (cameraFocus.zoom) camZoom = cameraFocus.zoom;
      updateCameraPose();
    }
  });

  $effect(() => {
    if (lightningSeq !== lastLightningSeq) {
      lastLightningSeq = lightningSeq;
      lightningBoost = 4.0;
    }
  });

  $effect(() => {
    if (latestPing && latestPing.id !== lastPingId && pingGroup) {
      lastPingId = latestPing.id;
      const ring = new THREE.Mesh(
        new THREE.RingGeometry(0.18, 0.34, 24),
        new THREE.MeshBasicMaterial({ color: latestPing.color, transparent: true, side: THREE.DoubleSide })
      );
      ring.rotation.x = -Math.PI / 2;
      ring.position.set(to3DX(latestPing.x), 0.08, to3DZ(latestPing.y));
      pingGroup.add(ring);
      activePings.push({ mesh: ring, elapsed: 0 });
    }
  });

  onDestroy(() => {
    if (animId) cancelAnimationFrame(animId);
    resizeObs?.disconnect();
    if (loadedMapTex) loadedMapTex.dispose();
    for (const tex of avatarTexCache.values()) tex.dispose();
    avatarTexCache.clear();
    if (scene) disposeGroupResources(scene);
    renderer?.dispose();
    renderer = null;
  });
</script>

<div
  class="board3d-container"
  role="application"
  aria-label="Tablero 3D"
  bind:this={containerEl}
  onpointerdown={handlePointerDown}
  onpointermove={handlePointerMove}
  onpointerup={handlePointerUp}
  onwheel={handleWheel}
  oncontextmenu={(e) => e.preventDefault()}
></div>

<style>
  .board3d-container {
    width: 100%;
    height: 100%;
    position: relative;
    overflow: hidden;
    background: #090d16;
  }
</style>
