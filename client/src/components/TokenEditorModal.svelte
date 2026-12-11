<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { buildAuthHeaders, readApiErrorMessage } from '../lib/campaignSession';
  import {
    LAYER_MENU_ORDER,
    type AssetFolder,
    type AssetItem,
    type RoomUser,
    type Token,
    type TokenLayer,
  } from '../lib/protocol';
  import { getApiBase } from '../lib/ws';
  import { sanitizeMediaUrl } from '../lib/security';

  interface Props {
    token: Token;
    isGm: boolean;
    sessionToken?: string | null;
    gridSize: number;
    roomUsers: RoomUser[];
    onAuthError?: (status: number, message?: string) => void;
    onClose: () => void;
    onSave: (fields: Record<string, unknown>) => void;
    onOpenMiniaturesGallery?: (tokenId: string) => void;
  }

  let {
    token,
    isGm,
    sessionToken = null,
    gridSize,
    roomUsers,
    onAuthError,
    onClose,
    onSave,
    onOpenMiniaturesGallery,
  }: Props = $props();

  type EditorTab = 'identity' | 'appearance' | 'vision' | 'library';
  let activeTab = $state<EditorTab>('identity');

  let label = $state('');
  let color = $state('#3b82f6');
  let size = $state(1);
  let avatar = $state<string | null>(null);
  let team = $state('players');
  let hideName = $state(false);
  let display2d = $state<'circle' | 'image'>('circle');
  let display3d = $state<'standee' | 'flat' | 'model3d'>('standee');
  let modelId = $state<string | null>(null);
  let visionFt = $state(25);
  let visionAngle = $state(360);
  let rotation = $state(0);
  let lightFt = $state(0);
  let lightColor = $state('#f59e0b');
  let auraFt = $state(0);
  let auraColor = $state('#38bdf8');
  let layer = $state<TokenLayer>('tokens');
  let owner = $state('');

  // Biblioteca
  let folders = $state<AssetFolder[]>([]);
  let libFolder = $state('General');
  let libVisibility = $state<'private' | 'public'>('private');
  let libTags = $state('');
  let libSavedMsg = $state('');
  let libError = $state(false);
  let libSaving = $state(false);
  let savedAssetId = $state<string | null>(null);
  let savedAssetUrl = $state<string | null>(null);
  let savedAssetSignature = $state<string | null>(null);
  let savedAssetCreatedAt = $state(0);
  let libMetadataDirty = false;
  let knownTokenAssets: AssetItem[] = [];
  let assetsLoaded = false;
  let avatarLookupTimer: ReturnType<typeof setTimeout> | null = null;
  let avatarLookupSeq = 0;
  let fileInputEl = $state<HTMLInputElement | null>(null);

  const TEAM_LABELS: Record<string, string> = {
    players: 'Personajes',
    allies: 'Aliados',
    rivals: 'Rivales',
    neutral: 'Neutral',
  };

  const layerMeta = $derived(
    LAYER_MENU_ORDER.find((l) => l.id === layer) ?? LAYER_MENU_ORDER[2]
  );
  const safeAvatar = $derived(sanitizeMediaUrl(avatar));
  const avatarUrlError = $derived(Boolean(avatar && avatar.trim() && !safeAvatar));

  onMount(async () => {
    const gs = Math.max(20, gridSize || 50);
    label = token.label;
    color = token.color;
    size = token.size || 1;
    avatar = token.avatar;
    team = token.team ?? (token.layer === 'rivals' || token.layer === 'gm' ? 'rivals' : 'players');
    hideName = Boolean(token.hide_name);
    display2d = token.display_2d ?? 'circle';
    display3d = token.display_3d ?? 'standee';
    modelId = token.model_id ?? null;
    visionFt = Math.round(((token.vision_range ?? 250) / gs) * 5);
    visionAngle = token.vision_angle ?? 360;
    rotation = token.rotation ?? 0;
    lightFt = Math.round(((token.light_radius ?? 0) / gs) * 5);
    lightColor = token.light_color ?? '#f59e0b';
    auraFt = (token.aura_radius ?? 0) * 5;
    auraColor = token.aura_color ?? '#38bdf8';
    layer = token.layer;
    owner = token.owner ?? '';

    try {
      const [foldersRes, assets] = await Promise.all([
        fetch(`${getApiBase()}/api/asset-folders`, { headers: buildAuthHeaders(sessionToken) }),
        fetchTokenAssets(),
      ]);
      if (foldersRes.ok) folders = (await foldersRes.json()) as AssetFolder[];
      const existing = findTokenAssetByUrl(assets, avatar);
      if (existing) {
        applyExistingAsset(existing, libMetadataDirty);
      }
    } catch {
      // ignorar si no hay carpetas o recursos personalizados
    }
  });

  onDestroy(() => {
    if (avatarLookupTimer) {
      clearTimeout(avatarLookupTimer);
      avatarLookupTimer = null;
    }
  });

  function findTokenAssetByUrl(assets: AssetItem[], url: string | null): AssetItem | undefined {
    const clean = url?.trim();
    if (!clean) return undefined;
    return assets.find((a) => a.category === 'token' && (a.url === url || a.url.trim() === clean));
  }

  async function fetchTokenAssets(): Promise<AssetItem[]> {
    const res = await fetch(`${getApiBase()}/api/assets`, {
      headers: buildAuthHeaders(sessionToken),
    });
    if (!res.ok) return knownTokenAssets;
    const assets = (await res.json()) as AssetItem[];
    knownTokenAssets = assets.filter((a) => a.category === 'token');
    assetsLoaded = true;
    return knownTokenAssets;
  }

  function upsertKnownAsset(saved: AssetItem) {
    if (saved.category !== 'token') return;
    const idx = knownTokenAssets.findIndex((a) => a.id === saved.id);
    if (idx >= 0) {
      knownTokenAssets[idx] = saved;
    } else {
      knownTokenAssets = [...knownTokenAssets, saved];
    }
  }

  function applyExistingAsset(existing: AssetItem, preserveUserEdits = false) {
    const folderVal = existing.folder?.trim() || 'General';
    const visibilityVal: 'private' | 'public' =
      existing.visibility === 'public' ? 'public' : 'private';
    const tagsList = (existing.tags ?? []).map((t) => t.trim()).filter(Boolean);

    savedAssetId = existing.id;
    savedAssetUrl = existing.url;
    savedAssetCreatedAt = existing.created_at ?? 0;
    savedAssetSignature = buildAssetSignature(
      existing.name,
      existing.url,
      folderVal,
      visibilityVal,
      tagsList
    );

    if (!preserveUserEdits) {
      libFolder = folderVal;
      libVisibility = visibilityVal;
      libTags = tagsList.join(', ');
      libMetadataDirty = false;
    }
  }

  function clearSavedAsset() {
    savedAssetId = null;
    savedAssetUrl = null;
    savedAssetSignature = null;
    savedAssetCreatedAt = 0;
  }

  function buildAssetSignature(
    name: string,
    url: string,
    folder: string,
    visibility: string,
    tags: string[]
  ): string {
    return JSON.stringify({ name, url, folder, visibility, tags });
  }

  function updateAvatar(nextAvatar: string | null) {
    avatar = nextAvatar;
    libSavedMsg = '';
    libError = false;

    if (avatarLookupTimer) {
      clearTimeout(avatarLookupTimer);
      avatarLookupTimer = null;
    }
    const seq = ++avatarLookupSeq;

    if (!nextAvatar || !nextAvatar.trim()) {
      clearSavedAsset();
      return;
    }

    if (savedAssetId !== null && savedAssetUrl === nextAvatar) {
      return;
    }

    const cachedMatch = findTokenAssetByUrl(knownTokenAssets, nextAvatar);
    if (cachedMatch) {
      applyExistingAsset(cachedMatch, false);
    } else {
      clearSavedAsset();
    }

    const runLookup = async () => {
      try {
        const list = await fetchTokenAssets();
        if (seq !== avatarLookupSeq || avatar !== nextAvatar) return;
        const match = findTokenAssetByUrl(list, nextAvatar);
        if (match) {
          if (savedAssetId !== match.id || savedAssetUrl !== match.url) {
            applyExistingAsset(match, libMetadataDirty);
          }
        } else if (savedAssetId !== null || savedAssetUrl !== null) {
          clearSavedAsset();
        }
      } catch {
        // ignorar si falla la consulta de recursos
      }
    };

    if (!assetsLoaded) {
      void runLookup();
    } else {
      avatarLookupTimer = setTimeout(() => {
        avatarLookupTimer = null;
        void runLookup();
      }, 180);
    }
  }

  function getInitials(name: string): string {
    const clean = name.trim();
    if (!clean) return '?';
    const parts = clean.split(/\s+/);
    return parts.length >= 2
      ? `${parts[0][0]}${parts[1][0]}`.toUpperCase()
      : clean.slice(0, 2).toUpperCase();
  }

  function handleAvatarUpload(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== 'string') return;
      const img = new Image();
      img.onload = () => {
        const MAX = 256;
        let { width, height } = img;
        if (width > MAX || height > MAX) {
          const r = Math.min(MAX / width, MAX / height);
          width = Math.round(width * r);
          height = Math.round(height * r);
        }
        const canvas = document.createElement('canvas');
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext('2d');
        if (ctx) {
          ctx.drawImage(img, 0, 0, width, height);
          updateAvatar(canvas.toDataURL('image/webp', 0.85));
        }
      };
      img.src = reader.result;
    };
    reader.readAsDataURL(file);
    input.value = '';
  }

  function applySave() {
    if (avatarUrlError) {
      activeTab = 'appearance';
      return;
    }
    const gs = Math.max(20, gridSize || 50);
    onSave({
      label: label.trim() || token.label,
      color,
      size: Math.max(1, Math.min(6, Number(size) || 1)),
      avatar: safeAvatar,
      team,
      hide_name: hideName,
      display_2d: display2d,
      display_3d: display3d,
      model_id: modelId,
      vision_range: Math.max(0, (Number(visionFt) || 0) / 5) * gs,
      vision_angle: Math.max(15, Math.min(360, Number(visionAngle) || 360)),
      rotation: Number(rotation) || 0,
      light_radius: Math.max(0, (Number(lightFt) || 0) / 5) * gs,
      light_color: lightColor,
      aura_radius: Math.max(0, Math.round((Number(auraFt) || 0) / 5)),
      aura_color: auraColor,
      layer: isGm ? layer : token.layer,
      owner: isGm ? (owner ? owner : null) : token.owner,
    });
    onClose();
  }

  async function saveToLibrary() {
    const validAvatar = safeAvatar;
    if (!validAvatar || libSaving) {
      if (!avatar || !avatar.trim()) {
        libError = true;
        libSavedMsg = 'Añade primero una imagen/avatar para guardar en la biblioteca.';
      } else if (avatarUrlError) {
        libError = true;
        libSavedMsg =
          'URL de avatar inválida. Usa https://, http://, ruta relativa o data:image/* (PNG/JPEG/WebP/GIF).';
      }
      return;
    }

    if (avatarLookupTimer) {
      clearTimeout(avatarLookupTimer);
      avatarLookupTimer = null;
    }

    libSaving = true;
    libError = false;
    libSavedMsg = '';
    try {
      if (savedAssetId === null || savedAssetUrl !== validAvatar) {
        const list = await fetchTokenAssets();
        const existing = findTokenAssetByUrl(list, validAvatar);
        if (existing) {
          applyExistingAsset(existing, libMetadataDirty);
        }
      }

      const effectiveName = label.trim() || token.label;
      const effectiveFolder = libFolder || 'General';
      const tags = libTags
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean);
      const sig = buildAssetSignature(effectiveName, validAvatar, effectiveFolder, libVisibility, tags);
      const isSameUrl = savedAssetId !== null && savedAssetUrl === validAvatar;

      if (isSameUrl && savedAssetSignature === sig) {
        libError = false;
        libSavedMsg = '✓ Este retrato ya está guardado en la Biblioteca.';
        return;
      }

      const res = await fetch(`${getApiBase()}/api/assets`, {
        method: 'POST',
        headers: buildAuthHeaders(sessionToken, { 'Content-Type': 'application/json' }),
        body: JSON.stringify({
          id: isSameUrl && savedAssetId ? savedAssetId : '',
          name: effectiveName,
          category: 'token',
          url: validAvatar,
          folder: effectiveFolder,
          visibility: libVisibility,
          tags,
          created_at: isSameUrl ? savedAssetCreatedAt : 0,
        }),
      });
      if (!res.ok) {
        const msg = await readApiErrorMessage(res, 'Error al guardar');
        if (res.status === 401 || res.status === 403) {
          onAuthError?.(res.status, msg);
        }
        throw new Error(msg);
      }
      const saved = (await res.json()) as AssetItem;
      upsertKnownAsset(saved);
      applyExistingAsset(saved, false);
      libSavedMsg = isSameUrl
        ? '✓ Retrato actualizado en la Biblioteca.'
        : '✓ Retrato guardado en la Biblioteca.';
    } catch (err) {
      libError = true;
      libSavedMsg = err instanceof Error ? err.message : 'No se pudo guardar el retrato en la Biblioteca.';
    } finally {
      libSaving = false;
    }
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="editor-modal"
    role="dialog"
    aria-modal="true"
    aria-label="Editar Token"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-head">
      <div class="head-title">
        <span class="head-ico">⚙️</span>
        <div>
          <h3>Configuración de {token.label}</h3>
          <span class="head-sub">Token en tablero · {layerMeta.icon} {layerMeta.label}</span>
        </div>
      </div>
      <button type="button" class="close-btn" aria-label="Cerrar editor" onclick={onClose}>✕</button>
    </header>

    <!-- Previsualización persistente -->
    <div class="preview-banner">
      <div
        class="preview-token"
        class:clean-img={display2d === 'image' && Boolean(safeAvatar)}
        style:border-color={display2d === 'circle' ? color : 'transparent'}
        style:background={safeAvatar ? 'transparent' : color}
        style:box-shadow={auraFt > 0
          ? `0 0 0 3px ${auraColor}55, 0 0 14px ${auraColor}88`
          : lightFt > 0
            ? `0 0 14px ${lightColor}88`
            : 'none'}
      >
        {#if safeAvatar}
          <img src={safeAvatar} alt="Previsualización de {label || token.label}" referrerpolicy="no-referrer" />
        {:else}
          <span>{getInitials(label || token.label)}</span>
        {/if}
      </div>

      <div class="preview-meta">
        <div class="preview-title-row">
          <strong>{label.trim() || token.label}</strong>
          {#if hideName}
            <span class="preview-badge muted">👁️‍🗨️ Nombre oculto</span>
          {/if}
          {#if owner === '__GM__'}
            <span class="preview-badge gm">Solo DM</span>
          {:else if owner}
            <span class="preview-badge owner">👤 {roomUsers.find((u) => u.user_id === owner)?.user_name ?? owner}</span>
          {/if}
        </div>
        <div class="preview-pills">
          <span class="pv-pill">{TEAM_LABELS[team] ?? team}</span>
          <span class="pv-pill">{size}×{size}</span>
          <span class="pv-pill">2D: {display2d === 'circle' ? 'Círculo' : 'Imagen'}</span>
          <span class="pv-pill">
            3D: {display3d === 'standee' ? 'Peón' : display3d === 'flat' ? 'Plana' : 'Modelo 3D'}
          </span>
          <span class="pv-pill">👁️ {visionFt} ft ({visionAngle}°)</span>
          {#if lightFt > 0}
            <span class="pv-pill" style:border-color={lightColor}>💡 {lightFt} ft</span>
          {/if}
          {#if auraFt > 0}
            <span class="pv-pill" style:border-color={auraColor}>🌀 {auraFt} ft</span>
          {/if}
        </div>
      </div>
    </div>

    <!-- Navegación por categorías -->
    <div class="editor-tabs" role="tablist" aria-label="Secciones del editor de token">
      <button
        type="button"
        role="tab"
        class="editor-tab"
        class:active={activeTab === 'identity'}
        aria-selected={activeTab === 'identity'}
        onclick={() => (activeTab = 'identity')}
      >
        🪪 Identidad y Permisos
      </button>
      <button
        type="button"
        role="tab"
        class="editor-tab"
        class:active={activeTab === 'appearance'}
        aria-selected={activeTab === 'appearance'}
        onclick={() => (activeTab = 'appearance')}
      >
        🎨 Apariencia 2D/3D
      </button>
      <button
        type="button"
        role="tab"
        class="editor-tab"
        class:active={activeTab === 'vision'}
        aria-selected={activeTab === 'vision'}
        onclick={() => (activeTab = 'vision')}
      >
        👁️ Visión, Luz y Aura
      </button>
      <button
        type="button"
        role="tab"
        class="editor-tab"
        class:active={activeTab === 'library'}
        aria-selected={activeTab === 'library'}
        onclick={() => (activeTab = 'library')}
      >
        📚 Biblioteca
      </button>
    </div>

    <div class="modal-body">
      {#if activeTab === 'identity'}
        <section class="editor-card">
          <h4 class="card-title">Identidad y clasificación</h4>
          <div class="grid2">
            <label class="field">
              <span>Nombre</span>
              <input type="text" bind:value={label} placeholder="Nombre del token" />
            </label>
            <label class="field">
              <span>Equipo (visión compartida)</span>
              <select bind:value={team}>
                <option value="players">Personajes (Jugadores)</option>
                <option value="allies">Aliados</option>
                <option value="rivals">Rivales / Enemigos</option>
                <option value="neutral">Neutral</option>
              </select>
            </label>
            <label class="field span2">
              <span>Tamaño en cuadrícula</span>
              <div class="size-row">
                <select bind:value={size}>
                  <option value={1}>1×1 (Mediano / Pequeño)</option>
                  <option value={2}>2×2 (Grande)</option>
                  <option value={3}>3×3 (Enorme)</option>
                  <option value={4}>4×4 (Gargantuesco)</option>
                </select>
                <div class="preset-group" aria-label="Tamaños rápidos">
                  {#each [1, 2, 3, 4] as s}
                    <button
                      type="button"
                      class="preset-btn"
                      class:active={Number(size) === s}
                      onclick={() => (size = s)}
                    >
                      {s}×{s}
                    </button>
                  {/each}
                </div>
              </div>
            </label>
          </div>
        </section>

        <section class="editor-card">
          <h4 class="card-title">Visibilidad, capa y propietario</h4>
          <div class="grid2">
            <label class="field">
              <span>Capa del tablero</span>
              <select bind:value={layer} disabled={!isGm}>
                {#each LAYER_MENU_ORDER as l (l.id)}
                  <option value={l.id}>{l.icon} {l.label}</option>
                {/each}
              </select>
              {#if !isGm}
                <small class="field-hint">Solo el Director de Juego puede cambiar la capa.</small>
              {/if}
            </label>
            <label class="field">
              <span>Propietario</span>
              <select bind:value={owner} disabled={!isGm}>
                <option value="">Todos (libre)</option>
                <option value="__GM__">Solo DM</option>
                {#each roomUsers.filter((u) => !u.is_gm) as u (u.user_id)}
                  <option value={u.user_id}>{u.user_name}</option>
                {/each}
              </select>
              {#if !isGm}
                <small class="field-hint">Solo el Director de Juego puede asignar propietario.</small>
              {/if}
            </label>
            <label class="check-row span2">
              <input type="checkbox" bind:checked={hideName} />
              <span>Ocultar nombre a los jugadores en el tablero</span>
            </label>
          </div>
        </section>
      {:else if activeTab === 'appearance'}
        <section class="editor-card">
          <h4 class="card-title">Retrato y color</h4>
          <div class="grid2">
            <label class="field">
              <span>Color base</span>
              <div class="color-row">
                <input type="color" class="color-box" bind:value={color} />
                <span class="hex-readout">{color}</span>
              </div>
            </label>
            <div class="field span2">
              <span class="field-lbl">Avatar / URL de imagen</span>
              <div class="row">
                {#if safeAvatar}
                  <img src={safeAvatar} alt="Avatar" class="mini-preview" referrerpolicy="no-referrer" />
                {/if}
                <input
                  type="text"
                  placeholder="URL de imagen o dataURL..."
                  value={avatar ?? ''}
                  oninput={(e) => updateAvatar((e.currentTarget as HTMLInputElement).value || null)}
                />
                <input
                  bind:this={fileInputEl}
                  type="file"
                  accept="image/*"
                  class="hidden"
                  onchange={handleAvatarUpload}
                />
                <button type="button" onclick={() => fileInputEl?.click()}>📂 Subir</button>
                {#if avatar}
                  <button type="button" class="btn-danger-ghost" onclick={() => updateAvatar(null)}>
                    Quitar
                  </button>
                {/if}
              </div>
              {#if avatarUrlError}
                <small class="saved-msg error">
                  URL rechazada: usa https://, http://, ruta relativa o imagen raster data: (PNG/JPEG/WebP/GIF).
                </small>
              {/if}
            </div>
          </div>
        </section>

        <section class="editor-card">
          <h4 class="card-title">Representación 2D y 3D</h4>
          <div class="grid2">
            <label class="field">
              <span>Ficha 2D</span>
              <select bind:value={display2d}>
                <option value="circle">Círculo con borde</option>
                <option value="image">Solo imagen limpia</option>
              </select>
            </label>
            <label class="field">
              <span>Representación en 3D</span>
              <select bind:value={display3d}>
                <option value="standee">Peón vertical 3D</option>
                <option value="flat">Ficha plana en el suelo</option>
                <option value="model3d">Miniatura 3D de Galería</option>
              </select>
            </label>
            <div class="field span2">
              <span class="field-lbl">
                Modelo 3D asignado: <strong>{modelId ?? 'Ninguno'}</strong>
              </span>
              <div class="row">
                {#if onOpenMiniaturesGallery}
                  <button
                    type="button"
                    class="btn-accent"
                    onclick={() => {
                      const targetId = token.id;
                      onOpenMiniaturesGallery(targetId);
                      onClose();
                    }}
                  >
                    🧙 Elegir miniatura 3D de la Galería
                  </button>
                {/if}
                {#if modelId}
                  <button type="button" class="btn-danger-ghost" onclick={() => (modelId = null)}>
                    Quitar modelo 3D
                  </button>
                {/if}
              </div>
            </div>
          </div>
        </section>
      {:else if activeTab === 'vision'}
        <section class="editor-card">
          <h4 class="card-title">Visión y orientación</h4>
          <div class="grid3">
            <label class="field">
              <span>Alcance visión (ft)</span>
              <input type="number" min="0" step="5" bind:value={visionFt} />
            </label>
            <label class="field">
              <span>Cono de visión (°)</span>
              <select bind:value={visionAngle}>
                <option value={360}>360° (Completa)</option>
                <option value={180}>180°</option>
                <option value={120}>120°</option>
                <option value={90}>90°</option>
                <option value={60}>60°</option>
              </select>
            </label>
            <label class="field">
              <span>Orientación (°)</span>
              <div class="rot-row">
                <input type="number" step="15" bind:value={rotation} />
                <div class="preset-group">
                  <button
                    type="button"
                    class="preset-btn"
                    onclick={() => (rotation = (((Number(rotation) || 0) - 45) % 360 + 360) % 360)}
                    title="Girar -45°"
                  >
                    ↺
                  </button>
                  <button
                    type="button"
                    class="preset-btn"
                    onclick={() => (rotation = 0)}
                    title="Reiniciar a 0°"
                  >
                    0°
                  </button>
                  <button
                    type="button"
                    class="preset-btn"
                    onclick={() => (rotation = ((Number(rotation) || 0) + 45) % 360)}
                    title="Girar +45°"
                  >
                    ↻
                  </button>
                </div>
              </div>
            </label>
          </div>
        </section>

        <section class="editor-card">
          <h4 class="card-title">Iluminación y aura</h4>
          <div class="grid2">
            <label class="field">
              <span>Luz propia (ft, 0 = apagada)</span>
              <input type="number" min="0" step="5" bind:value={lightFt} />
              <div class="preset-group">
                {#each [0, 10, 20, 30, 60] as ft}
                  <button
                    type="button"
                    class="preset-btn"
                    class:active={Number(lightFt) === ft}
                    onclick={() => (lightFt = ft)}
                  >
                    {ft === 0 ? 'Off' : `${ft}ft`}
                  </button>
                {/each}
              </div>
            </label>
            <label class="field">
              <span>Color de luz emitida</span>
              <div class="color-row">
                <input type="color" class="color-box" bind:value={lightColor} />
                <span class="hex-readout">{lightColor}</span>
              </div>
            </label>
            <label class="field">
              <span>Radio de aura (ft)</span>
              <input type="number" min="0" step="5" bind:value={auraFt} />
              <div class="preset-group">
                {#each [0, 10, 15, 30] as ft}
                  <button
                    type="button"
                    class="preset-btn"
                    class:active={Number(auraFt) === ft}
                    onclick={() => (auraFt = ft)}
                  >
                    {ft === 0 ? 'Sin aura' : `${ft}ft`}
                  </button>
                {/each}
              </div>
            </label>
            <label class="field">
              <span>Color de aura</span>
              <div class="color-row">
                <input type="color" class="color-box" bind:value={auraColor} />
                <span class="hex-readout">{auraColor}</span>
              </div>
            </label>
          </div>
        </section>
      {:else}
        <section class="editor-card">
          <h4 class="card-title">Guardar retrato en Biblioteca</h4>
          <div class="grid2">
            <label class="field">
              <span>Carpeta</span>
              <select bind:value={libFolder} onchange={() => (libMetadataDirty = true)}>
                <option value="General">General</option>
                {#each folders as f (f.id)}
                  <option value={f.name}>{f.name}</option>
                {/each}
                {#if libFolder && libFolder !== 'General' && !folders.some((f) => f.name === libFolder)}
                  <option value={libFolder}>{libFolder}</option>
                {/if}
              </select>
            </label>
            <label class="field">
              <span>Visibilidad</span>
              <select bind:value={libVisibility} onchange={() => (libMetadataDirty = true)}>
                <option value="private">🔒 Privada</option>
                <option value="public">🌐 Pública</option>
              </select>
            </label>
            <label class="field span2">
              <span>Etiquetas (separadas por coma)</span>
              <input
                type="text"
                placeholder="héroe, pnj, guerrero"
                bind:value={libTags}
                oninput={() => (libMetadataDirty = true)}
              />
            </label>
            <div class="span2 row">
              <button
                type="button"
                class="btn-accent"
                disabled={!avatar || libSaving}
                onclick={saveToLibrary}
              >
                {libSaving
                  ? 'Guardando...'
                  : savedAssetId && savedAssetUrl === avatar
                    ? '💾 Actualizar en Biblioteca'
                    : '💾 Guardar retrato en Biblioteca'}
              </button>
              {#if !avatar}
                <small class="field-hint">Asigna primero un avatar en Apariencia 2D/3D.</small>
              {/if}
              {#if libSavedMsg}
                <small class="saved-msg" class:error={libError}>{libSavedMsg}</small>
              {/if}
            </div>
          </div>
        </section>
      {/if}
    </div>

    <footer class="modal-foot">
      <button type="button" onclick={onClose}>Cancelar</button>
      <button type="button" class="btn-primary" onclick={applySave}>✓ Guardar cambios</button>
    </footer>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(2, 6, 23, 0.78);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 125;
    padding: 1rem;
  }
  .editor-modal {
    width: min(680px, 100%);
    max-height: 90vh;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 12px;
    color: #f8fafc;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-shadow: 0 22px 50px rgba(0, 0, 0, 0.65);
  }
  .modal-head,
  .modal-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.75rem 1rem;
    background: #172033;
    border-bottom: 1px solid #293548;
  }
  .modal-foot {
    border-bottom: none;
    border-top: 1px solid #293548;
    justify-content: flex-end;
    gap: 0.5rem;
  }
  .head-title {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    min-width: 0;
  }
  .head-ico {
    font-size: 1.1rem;
  }
  .modal-head h3 {
    margin: 0;
    font-size: 0.96rem;
    line-height: 1.2;
  }
  .head-sub {
    font-size: 0.72rem;
    color: #94a3b8;
  }
  .close-btn {
    background: transparent;
    border: 1px solid transparent;
    color: #94a3b8;
    font-size: 1rem;
    cursor: pointer;
    padding: 0.2rem 0.45rem;
    border-radius: 6px;
  }
  .close-btn:hover {
    background: #1e293b;
    color: #f8fafc;
  }

  .preview-banner {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    padding: 0.75rem 1rem;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
  }
  .preview-token {
    width: 52px;
    height: 52px;
    border-radius: 50%;
    border: 3px solid #3b82f6;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    flex-shrink: 0;
    font-weight: 800;
    font-size: 0.95rem;
    color: #ffffff;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.6);
  }
  .preview-token.clean-img {
    border-radius: 8px;
    border-width: 0;
  }
  .preview-token img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .preview-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .preview-title-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
  }
  .preview-title-row strong {
    font-size: 0.94rem;
    color: #f8fafc;
  }
  .preview-badge {
    font-size: 0.66rem;
    font-weight: 700;
    padding: 0.08rem 0.38rem;
    border-radius: 999px;
  }
  .preview-badge.muted {
    background: #1e293b;
    color: #94a3b8;
    border: 1px solid #334155;
  }
  .preview-badge.gm {
    background: #7e22ce;
    color: #f3e8ff;
  }
  .preview-badge.owner {
    background: #1e3a8a;
    color: #dbeafe;
  }
  .preview-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .pv-pill {
    font-size: 0.69rem;
    color: #cbd5e1;
    background: #172033;
    border: 1px solid #293548;
    border-radius: 5px;
    padding: 0.08rem 0.38rem;
  }

  .editor-tabs {
    display: flex;
    gap: 0.25rem;
    padding: 0.45rem 0.85rem;
    background: #111c33;
    border-bottom: 1px solid #1e293b;
    overflow-x: auto;
    flex-shrink: 0;
  }
  .editor-tab {
    background: transparent;
    border: 1px solid transparent;
    color: #94a3b8;
    padding: 0.35rem 0.65rem;
    border-radius: 6px;
    font-size: 0.77rem;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }
  .editor-tab:hover {
    background: #1e293b;
    color: #e2e8f0;
  }
  .editor-tab.active {
    background: #2563eb;
    border-color: #3b82f6;
    color: #ffffff;
  }

  .modal-body {
    flex: 1;
    overflow-y: auto;
    padding: 0.85rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
  .editor-card {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 9px;
    padding: 0.8rem 0.85rem;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }
  .card-title {
    margin: 0;
    font-size: 0.78rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #93c5fd;
    padding-bottom: 0.35rem;
    border-bottom: 1px solid #1e293b;
  }
  .grid2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.65rem;
  }
  .grid3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.65rem;
  }
  .span2 {
    grid-column: span 2;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.28rem;
    font-size: 0.76rem;
    color: #cbd5e1;
  }
  .field-lbl {
    font-size: 0.76rem;
    color: #cbd5e1;
  }
  .field-hint {
    font-size: 0.69rem;
    color: #64748b;
  }
  .field input,
  .field select {
    background: #020617;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #f8fafc;
    padding: 0.42rem 0.55rem;
    font-size: 0.8rem;
    min-width: 0;
  }
  .field input:disabled,
  .field select:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
  .size-row,
  .rot-row,
  .color-row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }
  .size-row select {
    flex: 1;
    min-width: 170px;
  }
  .rot-row input {
    width: 72px;
  }
  .hex-readout {
    font-family: monospace;
    font-size: 0.76rem;
    color: #94a3b8;
  }
  .preset-group {
    display: flex;
    gap: 0.25rem;
    flex-wrap: wrap;
  }
  .preset-btn {
    padding: 0.24rem 0.45rem;
    font-size: 0.72rem;
    background: #172033;
    border: 1px solid #334155;
    border-radius: 5px;
    color: #cbd5e1;
  }
  .preset-btn.active {
    background: #1d4ed8;
    border-color: #3b82f6;
    color: #ffffff;
    font-weight: 600;
  }
  .color-box {
    width: 44px;
    height: 32px;
    padding: 2px;
    cursor: pointer;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }
  .row input[type='text'] {
    flex: 1;
    min-width: 160px;
  }
  .mini-preview {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    object-fit: cover;
    border: 1px solid #475569;
  }
  .check-row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.8rem;
    cursor: pointer;
    padding-top: 0.2rem;
  }
  button {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 7px;
    padding: 0.42rem 0.72rem;
    font-size: 0.78rem;
    cursor: pointer;
  }
  button:hover:not(:disabled) {
    background: #334155;
  }
  button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  button:focus-visible,
  input:focus-visible,
  select:focus-visible {
    outline: 2px solid #3b82f6;
    outline-offset: 1px;
  }
  .btn-primary {
    background: #2563eb;
    border-color: #3b82f6;
    color: #fff;
    font-weight: 600;
  }
  .btn-primary:hover:not(:disabled) {
    background: #1d4ed8;
  }
  .btn-accent {
    background: #0284c7;
    border-color: #38bdf8;
    color: #fff;
  }
  .btn-accent:hover:not(:disabled) {
    background: #0369a1;
  }
  .btn-danger-ghost {
    border-color: #7f1d1d;
    color: #fca5a5;
  }
  .saved-msg {
    color: #4ade80;
    font-size: 0.75rem;
  }
  .saved-msg.error {
    color: #f87171;
  }
  .hidden {
    display: none;
  }

  @media (max-width: 600px) {
    .grid2,
    .grid3 {
      grid-template-columns: 1fr;
    }
    .span2 {
      grid-column: span 1;
    }
    .preview-banner {
      flex-direction: column;
      align-items: flex-start;
    }
  }
</style>
