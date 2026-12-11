<script lang="ts">
  import { onMount } from 'svelte';
  import { buildAuthHeaders, readApiErrorMessage } from '../lib/campaignSession';
  import {
    LAYER_MENU_ORDER,
    type AssetFolder,
    type AssetItem,
    type MapProp,
    type TokenLayer,
  } from '../lib/protocol';
  import { getApiBase } from '../lib/ws';
  import { sanitizeMediaUrl } from '../lib/security';

  interface Props {
    propsList: MapProp[];
    isGm: boolean;
    sessionToken?: string | null;
    connected: boolean;
    gridSize: number;
    viewportCenter: { x: number; y: number };
    onAuthError?: (status: number, message?: string) => void;
    onClose: () => void;
    onAddProp: (prop: MapProp) => void;
    onUpdateProp: (prop: MapProp) => void;
    onRemoveProp: (id: string) => void;
    onClearProps: () => void;
    onUseAssetAsMap: (url: string) => void;
    onUseAssetAsToken: (name: string, url: string) => void;
    onOpenSceneryGallery?: () => void;
  }

  let {
    propsList,
    isGm,
    sessionToken = null,
    connected,
    gridSize,
    viewportCenter,
    onAuthError,
    onClose,
    onAddProp,
    onUpdateProp,
    onRemoveProp,
    onClearProps,
    onUseAssetAsMap,
    onUseAssetAsToken,
    onOpenSceneryGallery,
  }: Props = $props();

  type TabId = 'props' | 'gallery';
  let tab = $state<TabId>('props');
  let assets = $state<AssetItem[]>([]);
  let folders = $state<AssetFolder[]>([]);
  let loading = $state(false);
  let catFilter = $state('all');
  let folderFilter = $state<'__all' | '__public' | '__private' | string>('__all');
  let tagFilter = $state<string | null>(null);
  let searchQ = $state('');

  // Form carpeta nueva
  let newFolderName = $state('');
  let newFolderVis = $state<'private' | 'public'>('private');
  let editingFolderId = $state<string | null>(null);
  let editingFolderName = $state('');

  // Form galería
  let assetName = $state('');
  let assetCat = $state<'map' | 'token' | 'prop'>('prop');
  let assetUrl = $state('');
  let assetFolder = $state('General');
  let assetVisibility = $state<'private' | 'public'>('private');
  let assetTagsInput = $state('');
  let editingAssetId = $state<string | null>(null);
  let assetUrlError = $state('');
  let fileEl = $state<HTMLInputElement | null>(null);

  const presets = [
    { label: 'Hoguera', icon: '🔥', lightCells: 4, layer: 'environment' as const },
    { label: 'Antorcha', icon: '🕯️', lightCells: 3, layer: 'furniture' as const },
    { label: 'Cofre', icon: '📦', lightCells: 0, layer: 'furniture' as const },
    { label: 'Árbol', icon: '🌲', lightCells: 0, layer: 'environment' as const },
    { label: 'Roca', icon: '🪨', lightCells: 0, layer: 'environment' as const },
    { label: 'Columna', icon: '🏛️', lightCells: 0, layer: 'environment' as const },
    { label: 'Mesa', icon: '🪑', lightCells: 0, layer: 'furniture' as const },
    { label: 'Trampa DM', icon: '⚠️', lightCells: 0, layer: 'gm' as const },
  ];

  const folderNames = $derived(
    Array.from(
      new Set([
        'General',
        ...folders.map((f) => f.name),
        ...assets.map((a) => a.folder || 'General'),
      ])
    )
  );

  const allTags = $derived(
    Array.from(new Set(assets.flatMap((a) => a.tags ?? []).filter(Boolean))).sort()
  );

  const filteredAssets = $derived(
    assets.filter((a) => {
      if (catFilter !== 'all' && a.category !== catFilter) return false;
      const vis = a.visibility ?? 'private';
      if (!isGm && vis === 'private') return false;
      if (folderFilter === '__public' && vis !== 'public') return false;
      if (folderFilter === '__private' && vis !== 'private') return false;
      if (
        folderFilter !== '__all' &&
        folderFilter !== '__public' &&
        folderFilter !== '__private' &&
        (a.folder || 'General') !== folderFilter
      ) {
        return false;
      }
      if (tagFilter && !(a.tags ?? []).includes(tagFilter)) return false;
      const q = searchQ.trim().toLowerCase();
      if (q) {
        const hay = `${a.name} ${a.folder ?? ''} ${(a.tags ?? []).join(' ')}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    })
  );

  async function fetchAssets() {
    loading = true;
    try {
      const [resAssets, resFolders] = await Promise.all([
        fetch(`${getApiBase()}/api/assets`, { headers: buildAuthHeaders(sessionToken) }),
        fetch(`${getApiBase()}/api/asset-folders`, { headers: buildAuthHeaders(sessionToken) }),
      ]);
      if (resAssets.ok) assets = (await resAssets.json()) as AssetItem[];
      if (resFolders.ok) folders = (await resFolders.json()) as AssetFolder[];
    } finally {
      loading = false;
    }
  }

  function spawnPreset(p: (typeof presets)[number]) {
    const gs = Math.max(20, gridSize || 50);
    onAddProp({
      id: '',
      label: p.label,
      icon: p.icon,
      image_url: null,
      x: Math.round(viewportCenter.x / gs) * gs + gs / 2,
      y: Math.round(viewportCenter.y / gs) * gs + gs / 2,
      width: gs,
      height: gs,
      rotation: 0,
      layer: p.layer,
      locked: false,
      light_radius: p.lightCells * gs,
      light_color: '#f59e0b',
    });
  }

  function spawnImageProp(name: string, url: string) {
    const safeUrl = sanitizeMediaUrl(url);
    if (!safeUrl) return;
    const gs = Math.max(20, gridSize || 50);
    onAddProp({
      id: '',
      label: name,
      icon: '🖼️',
      image_url: safeUrl,
      x: Math.round(viewportCenter.x / gs) * gs + gs / 2,
      y: Math.round(viewportCenter.y / gs) * gs + gs / 2,
      width: gs * 1.5,
      height: gs * 1.5,
      rotation: 0,
      layer: 'furniture',
      locked: false,
      light_radius: 0,
      light_color: '#f59e0b',
    });
    onClose();
  }

  function parseTags(raw: string): string[] {
    return raw
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);
  }

  async function handleAssetMutationError(res: Response, fallback: string): Promise<boolean> {
    if (res.ok) return true;
    const msg = await readApiErrorMessage(res, fallback);
    assetUrlError = msg;
    if (res.status === 401 || res.status === 403) {
      onAuthError?.(res.status, msg);
    }
    return false;
  }

  async function saveAsset() {
    if (!assetName.trim() || !assetUrl.trim()) return;
    const safeUrl = sanitizeMediaUrl(assetUrl);
    if (!safeUrl) {
      assetUrlError = 'URL rechazada: usa https://, http://, ruta relativa o data:image/* (PNG/JPEG/WebP/GIF).';
      return;
    }
    assetUrlError = '';
    loading = true;
    try {
      const res = await fetch(`${getApiBase()}/api/assets`, {
        method: 'POST',
        headers: buildAuthHeaders(sessionToken, { 'Content-Type': 'application/json' }),
        body: JSON.stringify({
          id: editingAssetId ?? '',
          name: assetName.trim(),
          category: assetCat,
          url: safeUrl,
          folder: assetFolder.trim() || 'General',
          visibility: assetVisibility,
          tags: parseTags(assetTagsInput),
          created_at: 0,
        }),
      });
      if (!(await handleAssetMutationError(res, 'No se pudo guardar el recurso'))) return;
      assetName = '';
      assetUrl = '';
      assetTagsInput = '';
      editingAssetId = null;
      await fetchAssets();
    } finally {
      loading = false;
    }
  }

  function startEditAsset(a: AssetItem) {
    editingAssetId = a.id;
    assetName = a.name;
    assetCat = (a.category as 'map' | 'token' | 'prop') || 'prop';
    assetUrl = a.url;
    assetFolder = a.folder || 'General';
    assetVisibility = a.visibility ?? 'private';
    assetTagsInput = (a.tags ?? []).join(', ');
  }

  function cancelEditAsset() {
    editingAssetId = null;
    assetName = '';
    assetUrl = '';
    assetTagsInput = '';
  }

  async function deleteAsset(id: string) {
    const res = await fetch(`${getApiBase()}/api/assets/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: buildAuthHeaders(sessionToken),
    });
    if (!(await handleAssetMutationError(res, 'No se pudo eliminar el recurso'))) return;
    await fetchAssets();
  }

  async function createFolder() {
    const clean = newFolderName.trim();
    if (!clean) return;
    const res = await fetch(`${getApiBase()}/api/asset-folders`, {
      method: 'POST',
      headers: buildAuthHeaders(sessionToken, { 'Content-Type': 'application/json' }),
      body: JSON.stringify({
        id: '',
        name: clean,
        category: catFilter,
        visibility: newFolderVis,
      }),
    });
    if (!(await handleAssetMutationError(res, 'No se pudo crear la carpeta'))) return;
    newFolderName = '';
    assetFolder = clean;
    await fetchAssets();
  }

  async function saveRenameFolder(f: AssetFolder) {
    const clean = editingFolderName.trim();
    if (!clean) return;
    const res = await fetch(`${getApiBase()}/api/asset-folders`, {
      method: 'POST',
      headers: buildAuthHeaders(sessionToken, { 'Content-Type': 'application/json' }),
      body: JSON.stringify({ ...f, name: clean }),
    });
    if (!(await handleAssetMutationError(res, 'No se pudo renombrar la carpeta'))) return;
    if (folderFilter === f.name) folderFilter = clean;
    editingFolderId = null;
    await fetchAssets();
  }

  async function toggleFolderVisibility(f: AssetFolder) {
    const nextVis = f.visibility === 'public' ? 'private' : 'public';
    const res = await fetch(`${getApiBase()}/api/asset-folders`, {
      method: 'POST',
      headers: buildAuthHeaders(sessionToken, { 'Content-Type': 'application/json' }),
      body: JSON.stringify({ ...f, visibility: nextVis }),
    });
    if (!(await handleAssetMutationError(res, 'No se pudo cambiar la visibilidad'))) return;
    await fetchAssets();
  }

  async function deleteFolder(id: string, name: string) {
    const res = await fetch(`${getApiBase()}/api/asset-folders/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: buildAuthHeaders(sessionToken),
    });
    if (!(await handleAssetMutationError(res, 'No se pudo eliminar la carpeta'))) return;
    if (folderFilter === name) folderFilter = '__all';
    await fetchAssets();
  }

  function handleFileUpload(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    if (!assetName.trim()) {
      assetName = file.name.replace(/\.[^.]+$/, '');
    }
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== 'string') return;
      const img = new Image();
      img.onload = () => {
        const MAX = assetCat === 'map' ? 2000 : 512;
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
          assetUrl = canvas.toDataURL('image/webp', 0.85);
        }
      };
      img.src = reader.result;
    };
    reader.readAsDataURL(file);
    input.value = '';
  }

  onMount(() => {
    fetchAssets();
  });
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="ap-modal"
    role="dialog"
    aria-modal="true"
    aria-label="Escenografía y Biblioteca"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-header">
      <div>
        <h2>🌲 Escenografía y Biblioteca de Recursos</h2>
        <p class="subtitle">
          Organizá mapas, tokens y escenografía por carpetas privadas o públicas, etiquetas y luces.
        </p>
      </div>
      <div class="head-actions">
        {#if onOpenSceneryGallery && isGm}
          <button
            type="button"
            class="btn-primary"
            onclick={() => {
              onClose();
              onOpenSceneryGallery();
            }}
          >
            🏛️ Catálogo 3D de Escenografía
          </button>
        {/if}
        <button type="button" class="close-btn" onclick={onClose}>✕</button>
      </div>
    </header>

    <nav class="tabs">
      <button type="button" class:active={tab === 'props'} onclick={() => (tab = 'props')}>
        🌲 En escena ({propsList.length})
      </button>
      <button type="button" class:active={tab === 'gallery'} onclick={() => (tab = 'gallery')}>
        🗂️ Biblioteca con Carpetas ({assets.length})
      </button>
    </nav>

    <div class="modal-body">
      {#if tab === 'props'}
        {#if isGm}
          <div class="presets-box">
            <div class="section-head">
              <strong>Colocar rápido en el centro de tu vista</strong>
              {#if propsList.length > 0}
                <button type="button" class="btn-danger" onclick={onClearProps}>
                  🗑️ Vaciar escena
                </button>
              {/if}
            </div>
            <div class="presets-grid">
              {#each presets as p}
                <button
                  type="button"
                  class="preset-btn"
                  disabled={!connected}
                  onclick={() => spawnPreset(p)}
                >
                  <span class="p-ico">{p.icon}</span>
                  <span>{p.label}</span>
                  {#if p.lightCells > 0}
                    <small>Luz {p.lightCells * 5}ft</small>
                  {/if}
                </button>
              {/each}
            </div>
          </div>
        {/if}

        <div class="props-list">
          {#if propsList.length === 0}
            <p class="muted">No hay objetos de escenografía en esta escena todavía.</p>
          {:else}
            {#each propsList as pr (pr.id)}
              <div class="prop-row">
                <div class="prop-id">
                  <span class="prop-ico">{pr.icon || '📦'}</span>
                  <div>
                    <strong>{pr.label}</strong>
                    <span class="meta">
                      {LAYER_MENU_ORDER.find((l) => l.id === pr.layer)?.label ?? pr.layer} ·
                      {pr.light_radius > 0 ? `💡 ${Math.round((pr.light_radius / Math.max(20, gridSize)) * 5)} ft` : 'Sin luz'}
                    </span>
                  </div>
                </div>
                {#if isGm}
                  <div class="prop-controls">
                    <label class="mini-field">
                      <span>Luz (ft)</span>
                      <input
                        type="number"
                        min="0"
                        step="5"
                        value={Math.round((pr.light_radius / Math.max(20, gridSize)) * 5)}
                        onchange={(e) => {
                          const ft = Math.max(0, Number((e.currentTarget as HTMLInputElement).value) || 0);
                          onUpdateProp({
                            ...pr,
                            light_radius: (ft / 5) * Math.max(20, gridSize),
                          });
                        }}
                      />
                    </label>
                    <input
                      type="color"
                      class="mini-color"
                      value={pr.light_color ?? '#f59e0b'}
                      onchange={(e) =>
                        onUpdateProp({
                          ...pr,
                          light_color: (e.currentTarget as HTMLInputElement).value,
                        })}
                      title="Color de la luz"
                    />
                    <button
                      type="button"
                      onclick={() => onUpdateProp({ ...pr, locked: !pr.locked })}
                      title="Bloquear/Desbloquear arrastre en tablero"
                    >
                      {pr.locked ? '🔒 Bloqueado' : '🔓 Libre'}
                    </button>
                    <select
                      value={pr.layer}
                      onchange={(e) =>
                        onUpdateProp({
                          ...pr,
                          layer: (e.currentTarget as HTMLSelectElement).value as TokenLayer,
                        })}
                      title="Capa de la escenografía"
                    >
                      {#each LAYER_MENU_ORDER as l (l.id)}
                        <option value={l.id}>{l.icon} {l.label}</option>
                      {/each}
                    </select>
                    <button type="button" class="btn-danger" onclick={() => onRemoveProp(pr.id)}>
                      🗑️
                    </button>
                  </div>
                {/if}
              </div>
            {/each}
          {/if}
        </div>
      {:else}
        <div class="library-layout">
          <aside class="folders-pane">
            <div class="pane-title">Carpetas</div>
            <button
              type="button"
              class="folder-btn"
              class:active={folderFilter === '__all'}
              onclick={() => (folderFilter = '__all')}
            >
              <span>📚 Todas</span>
              <small>{assets.length}</small>
            </button>
            <button
              type="button"
              class="folder-btn"
              class:active={folderFilter === '__public'}
              onclick={() => (folderFilter = '__public')}
            >
              <span>🌐 Públicas</span>
            </button>
            {#if isGm}
              <button
                type="button"
                class="folder-btn"
                class:active={folderFilter === '__private'}
                onclick={() => (folderFilter = '__private')}
              >
                <span>🔒 Privadas DM</span>
              </button>
            {/if}
            <button
              type="button"
              class="folder-btn"
              class:active={folderFilter === 'General'}
              onclick={() => (folderFilter = 'General')}
            >
              <span>📁 General</span>
            </button>

            {#each folders as f (f.id)}
              <div class="folder-item" class:active={folderFilter === f.name}>
                {#if editingFolderId === f.id}
                  <input
                    type="text"
                    class="folder-edit-input"
                    bind:value={editingFolderName}
                    onkeydown={(e) => {
                      if (e.key === 'Enter') saveRenameFolder(f);
                      if (e.key === 'Escape') editingFolderId = null;
                    }}
                  />
                  <button type="button" class="ico-btn" onclick={() => saveRenameFolder(f)}>✓</button>
                {:else}
                  <button
                    type="button"
                    class="folder-btn flex1"
                    class:active={folderFilter === f.name}
                    onclick={() => {
                      folderFilter = f.name;
                      assetFolder = f.name;
                    }}
                  >
                    <span>{f.visibility === 'public' ? '🌐' : '🔒'} {f.name}</span>
                  </button>
                  {#if isGm}
                    <button
                      type="button"
                      class="ico-btn"
                      title="Cambiar privacidad"
                      onclick={() => toggleFolderVisibility(f)}
                    >
                      {f.visibility === 'public' ? '🌐' : '🔒'}
                    </button>
                    <button
                      type="button"
                      class="ico-btn"
                      title="Renombrar carpeta"
                      onclick={() => {
                        editingFolderId = f.id;
                        editingFolderName = f.name;
                      }}
                    >
                      ✏️
                    </button>
                    <button
                      type="button"
                      class="ico-btn danger"
                      title="Eliminar carpeta"
                      onclick={() => deleteFolder(f.id, f.name)}
                    >
                      ✕
                    </button>
                  {/if}
                {/if}
              </div>
            {/each}

            {#if isGm}
              <div class="folder-create">
                <input type="text" placeholder="Nueva carpeta..." bind:value={newFolderName} />
                <div class="folder-create-row">
                  <select bind:value={newFolderVis}>
                    <option value="private">🔒 Privada</option>
                    <option value="public">🌐 Pública</option>
                  </select>
                  <button type="button" onclick={createFolder}>+ Crear</button>
                </div>
              </div>
            {/if}
          </aside>

          <div class="library-main">
            <div class="gallery-add">
              <input type="text" bind:value={assetName} placeholder="Nombre del recurso..." />
              <select bind:value={assetCat}>
                <option value="prop">Escenografía</option>
                <option value="token">Token / Avatar</option>
                <option value="map">Mapa</option>
              </select>
              <select bind:value={assetFolder} title="Carpeta destino">
                {#each folderNames as fname (fname)}
                  <option value={fname}>📁 {fname}</option>
                {/each}
              </select>
              <select bind:value={assetVisibility} title="Visibilidad">
                <option value="private">🔒 Privado</option>
                <option value="public">🌐 Público</option>
              </select>
              <input
                type="text"
                bind:value={assetTagsInput}
                placeholder="Etiquetas (ej. bosque, taberna)"
              />
              <input
                type="text"
                bind:value={assetUrl}
                oninput={() => (assetUrlError = '')}
                placeholder="URL o subir archivo..."
              />
              <input
                bind:this={fileEl}
                type="file"
                accept="image/*"
                class="hidden-file"
                onchange={handleFileUpload}
              />
              <button type="button" onclick={() => fileEl?.click()}>📂 Subir</button>
              <button
                type="button"
                class="btn-primary"
                disabled={loading || !assetName.trim() || !assetUrl.trim()}
                onclick={saveAsset}
              >
                {editingAssetId ? '💾 Actualizar' : '💾 Guardar'}
              </button>
              {#if editingAssetId}
                <button type="button" onclick={cancelEditAsset}>Cancelar</button>
              {/if}
            </div>
            {#if assetUrlError}
              <p class="asset-url-error">{assetUrlError}</p>
            {/if}

            <div class="gallery-toolbar">
              <div class="gallery-filter">
                <button type="button" class:active={catFilter === 'all'} onclick={() => (catFilter = 'all')}>
                  Todos
                </button>
                <button type="button" class:active={catFilter === 'prop'} onclick={() => (catFilter = 'prop')}>
                  Escenografía
                </button>
                <button type="button" class:active={catFilter === 'token'} onclick={() => (catFilter = 'token')}>
                  Tokens
                </button>
                <button type="button" class:active={catFilter === 'map'} onclick={() => (catFilter = 'map')}>
                  Mapas
                </button>
              </div>
              <input
                type="search"
                class="lib-search"
                placeholder="🔍 Buscar por nombre o etiqueta..."
                bind:value={searchQ}
              />
            </div>

            {#if allTags.length > 0}
              <div class="tags-bar">
                <button
                  type="button"
                  class="tag-pill"
                  class:active={tagFilter === null}
                  onclick={() => (tagFilter = null)}
                >
                  Todas las etiquetas
                </button>
                {#each allTags as tg (tg)}
                  <button
                    type="button"
                    class="tag-pill"
                    class:active={tagFilter === tg}
                    onclick={() => (tagFilter = tagFilter === tg ? null : tg)}
                  >
                    #{tg}
                  </button>
                {/each}
              </div>
            {/if}

            <div class="assets-grid">
              {#if filteredAssets.length === 0}
                <p class="muted">No hay recursos que coincidan con este filtro.</p>
              {:else}
                {#each filteredAssets as a (a.id)}
                  {@const safeAssetUrl = sanitizeMediaUrl(a.url)}
                  <div class="asset-card">
                    <div class="asset-thumb">
                      {#if safeAssetUrl}
                        <img src={safeAssetUrl} alt={a.name} referrerpolicy="no-referrer" />
                      {:else}
                        <span class="meta">URL inválida</span>
                      {/if}
                      <span class="vis-badge">
                        {(a.visibility ?? 'private') === 'public' ? '🌐' : '🔒'}
                      </span>
                    </div>
                    <strong>{a.name}</strong>
                    <span class="meta">📁 {a.folder || 'General'} · {a.category}</span>
                    {#if (a.tags?.length ?? 0) > 0}
                      <div class="card-tags">
                        {#each a.tags ?? [] as t (t)}
                          <span>#{t}</span>
                        {/each}
                      </div>
                    {/if}
                    <div class="asset-actions">
                      {#if a.category === 'map'}
                        <button
                          type="button"
                          disabled={!safeAssetUrl}
                          onclick={() => {
                            if (!safeAssetUrl) return;
                            onUseAssetAsMap(safeAssetUrl);
                            onClose();
                          }}
                        >
                          Usar Mapa
                        </button>
                      {:else if a.category === 'token'}
                        <button
                          type="button"
                          disabled={!safeAssetUrl}
                          onclick={() => {
                            if (!safeAssetUrl) return;
                            onUseAssetAsToken(a.name, safeAssetUrl);
                            onClose();
                          }}
                        >
                          + Token
                        </button>
                      {:else}
                        <button
                          type="button"
                          disabled={!safeAssetUrl}
                          onclick={() => safeAssetUrl && spawnImageProp(a.name, safeAssetUrl)}
                        >
                          + Escena
                        </button>
                      {/if}
                      <div class="mini-btns">
                        <button type="button" title="Editar carpeta/etiquetas" onclick={() => startEditAsset(a)}>
                          ✏️
                        </button>
                        <button type="button" class="btn-danger" onclick={() => deleteAsset(a.id)}>
                          🗑️
                        </button>
                      </div>
                    </div>
                  </div>
                {/each}
              {/if}
            </div>
          </div>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(2, 6, 23, 0.78);
    backdrop-filter: blur(4px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 60;
    padding: 16px;
  }

  .ap-modal {
    width: min(1080px, 100%);
    height: min(720px, 92vh);
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 14px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    color: #e2e8f0;
  }

  .modal-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 14px 18px;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
  }
  .modal-header h2 {
    margin: 0;
    font-size: 1.05rem;
  }
  .head-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .subtitle {
    margin: 2px 0 0;
    font-size: 0.78rem;
    color: #94a3b8;
  }
  .close-btn {
    background: #1e293b;
    border: 1px solid #334155;
    color: #cbd5e1;
    border-radius: 8px;
    padding: 5px 10px;
    cursor: pointer;
  }

  .tabs {
    display: flex;
    gap: 6px;
    padding: 10px 16px 0;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
  }
  .tabs button {
    background: transparent;
    border: 1px solid transparent;
    border-bottom: none;
    color: #94a3b8;
    padding: 7px 12px;
    border-radius: 8px 8px 0 0;
    cursor: pointer;
  }
  .tabs button.active {
    background: #0f172a;
    border-color: #334155;
    color: #f8fafc;
    font-weight: 600;
  }

  .modal-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .presets-box {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .section-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .presets-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(110px, 1fr));
    gap: 8px;
  }
  .preset-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 8px;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 8px;
    color: #e2e8f0;
    cursor: pointer;
    font-size: 0.78rem;
  }
  .p-ico {
    font-size: 1.35rem;
  }
  .preset-btn small {
    color: #fbbf24;
    font-size: 0.68rem;
  }

  .props-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .prop-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 8px;
    padding: 8px 10px;
  }
  .prop-id {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .prop-ico {
    font-size: 1.35rem;
  }
  .meta {
    display: block;
    font-size: 0.72rem;
    color: #94a3b8;
  }
  .prop-controls {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .mini-field {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 0.72rem;
    color: #94a3b8;
  }
  .mini-field input {
    width: 56px;
  }
  .mini-color {
    width: 28px;
    height: 26px;
    padding: 1px;
    background: #0b1120;
    border: 1px solid #334155;
    border-radius: 5px;
    cursor: pointer;
  }

  .library-layout {
    display: grid;
    grid-template-columns: 220px 1fr;
    gap: 14px;
    min-height: 0;
    flex: 1;
  }
  .folders-pane {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 5px;
    overflow-y: auto;
  }
  .pane-title {
    font-size: 0.72rem;
    text-transform: uppercase;
    color: #94a3b8;
    letter-spacing: 0.05em;
    margin-bottom: 4px;
  }
  .folder-btn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    text-align: left;
    background: transparent;
    border: 1px solid transparent;
    color: #cbd5e1;
    padding: 6px 8px;
    border-radius: 6px;
    font-size: 0.78rem;
  }
  .folder-btn:hover {
    background: #1e293b;
  }
  .folder-btn.active {
    background: #1e3a8a;
    border-color: #3b82f6;
    color: #fff;
  }
  .folder-btn.flex1 {
    flex: 1;
    min-width: 0;
  }
  .folder-item {
    display: flex;
    align-items: center;
    gap: 3px;
  }
  .folder-edit-input {
    flex: 1;
    min-width: 0;
    background: #020617;
    border: 1px solid #38bdf8;
    color: #fff;
    border-radius: 5px;
    padding: 4px 6px;
    font-size: 0.76rem;
  }
  .ico-btn {
    padding: 3px 5px;
    font-size: 0.7rem;
    background: transparent;
    border-color: transparent;
  }
  .ico-btn.danger:hover {
    color: #fca5a5;
  }
  .folder-create {
    margin-top: auto;
    padding-top: 8px;
    border-top: 1px solid #1e293b;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .folder-create input,
  .folder-create select {
    background: #020617;
    border: 1px solid #334155;
    color: #f8fafc;
    border-radius: 6px;
    padding: 5px 7px;
    font-size: 0.75rem;
  }
  .folder-create-row {
    display: flex;
    gap: 5px;
  }
  .folder-create-row select {
    flex: 1;
  }

  .library-main {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    overflow-y: auto;
  }
  .gallery-add {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 9px;
  }
  .gallery-add input,
  .gallery-add select,
  .mini-field input,
  .lib-search {
    background: #020617;
    border: 1px solid #334155;
    color: #f8fafc;
    border-radius: 7px;
    padding: 6px 8px;
    font-size: 0.78rem;
  }
  .gallery-toolbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .lib-search {
    min-width: 210px;
  }
  .gallery-filter {
    display: flex;
    gap: 6px;
  }
  .gallery-filter button.active {
    background: #2563eb;
    border-color: #3b82f6;
    color: #fff;
  }
  .tags-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .tag-pill {
    font-size: 0.72rem;
    padding: 3px 8px;
    border-radius: 999px;
    background: #0b1120;
    border-color: #334155;
    color: #94a3b8;
  }
  .tag-pill.active {
    background: #0284c7;
    border-color: #38bdf8;
    color: #fff;
  }
  .assets-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    gap: 10px;
  }
  .asset-card {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 9px;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .asset-thumb {
    position: relative;
  }
  .asset-card img {
    width: 100%;
    height: 110px;
    object-fit: cover;
    border-radius: 6px;
    background: #020617;
  }
  .vis-badge {
    position: absolute;
    top: 5px;
    right: 5px;
    background: rgba(2, 6, 23, 0.78);
    border-radius: 5px;
    padding: 2px 5px;
    font-size: 0.7rem;
  }
  .card-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .card-tags span {
    background: #1e293b;
    color: #7dd3fc;
    border-radius: 4px;
    padding: 1px 5px;
    font-size: 0.67rem;
  }
  .asset-actions {
    margin-top: auto;
    display: flex;
    gap: 5px;
    justify-content: space-between;
    align-items: center;
  }
  .mini-btns {
    display: flex;
    gap: 4px;
  }
  .asset-url-error {
    margin: 0;
    font-size: 0.78rem;
    color: #f87171;
  }
  button {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 7px;
    padding: 5px 9px;
    font-size: 0.76rem;
    cursor: pointer;
  }
  .btn-primary {
    background: #2563eb;
    border-color: #3b82f6;
    color: #fff;
    font-weight: 600;
  }
  .btn-danger {
    background: #7f1d1d;
    border-color: #ef4444;
  }
  .hidden-file {
    display: none;
  }
  .muted {
    color: #64748b;
    font-size: 0.84rem;
  }
  @media (max-width: 760px) {
    .library-layout {
      grid-template-columns: 1fr;
    }
  }
</style>
