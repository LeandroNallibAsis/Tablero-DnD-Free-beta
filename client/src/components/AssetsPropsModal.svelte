<script lang="ts">
  import { onMount } from 'svelte';
  import type { AssetItem, MapProp } from '../lib/protocol';
  import { getApiBase } from '../lib/ws';

  interface Props {
    propsList: MapProp[];
    isGm: boolean;
    connected: boolean;
    gridSize: number;
    viewportCenter: { x: number; y: number };
    onClose: () => void;
    onAddProp: (prop: MapProp) => void;
    onUpdateProp: (prop: MapProp) => void;
    onRemoveProp: (id: string) => void;
    onClearProps: () => void;
    onUseAssetAsMap: (url: string) => void;
    onUseAssetAsToken: (name: string, url: string) => void;
  }

  let {
    propsList,
    isGm,
    connected,
    gridSize,
    viewportCenter,
    onClose,
    onAddProp,
    onUpdateProp,
    onRemoveProp,
    onClearProps,
    onUseAssetAsMap,
    onUseAssetAsToken,
  }: Props = $props();

  type TabId = 'props' | 'gallery';
  let tab = $state<TabId>('props');
  let assets = $state<AssetItem[]>([]);
  let loading = $state(false);
  let catFilter = $state('all');

  // Form galería
  let assetName = $state('');
  let assetCat = $state<'map' | 'token' | 'prop'>('prop');
  let assetUrl = $state('');
  let fileEl = $state<HTMLInputElement | null>(null);

  const presets = [
    { label: 'Hoguera', icon: '🔥', lightCells: 4, layer: 'tokens' as const },
    { label: 'Antorcha', icon: '🕯️', lightCells: 3, layer: 'tokens' as const },
    { label: 'Cofre', icon: '📦', lightCells: 0, layer: 'tokens' as const },
    { label: 'Árbol', icon: '🌲', lightCells: 0, layer: 'tokens' as const },
    { label: 'Roca', icon: '🪨', lightCells: 0, layer: 'tokens' as const },
    { label: 'Columna', icon: '🏛️', lightCells: 0, layer: 'tokens' as const },
    { label: 'Mesa', icon: '🪑', lightCells: 0, layer: 'tokens' as const },
    { label: 'Trampa DM', icon: '⚠️', lightCells: 0, layer: 'gm' as const },
  ];

  const filteredAssets = $derived(
    assets.filter((a) => catFilter === 'all' || a.category === catFilter)
  );

  async function fetchAssets() {
    loading = true;
    try {
      const res = await fetch(`${getApiBase()}/api/assets`);
      if (res.ok) assets = (await res.json()) as AssetItem[];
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
    });
  }

  function spawnImageProp(name: string, url: string) {
    const gs = Math.max(20, gridSize || 50);
    onAddProp({
      id: '',
      label: name,
      icon: '🖼️',
      image_url: url,
      x: Math.round(viewportCenter.x / gs) * gs + gs / 2,
      y: Math.round(viewportCenter.y / gs) * gs + gs / 2,
      width: gs * 1.5,
      height: gs * 1.5,
      rotation: 0,
      layer: 'tokens',
      locked: false,
      light_radius: 0,
    });
    onClose();
  }

  async function saveAsset() {
    if (!assetName.trim() || !assetUrl.trim()) return;
    loading = true;
    try {
      await fetch(`${getApiBase()}/api/assets`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          id: '',
          name: assetName.trim(),
          category: assetCat,
          url: assetUrl.trim(),
          created_at: 0,
        }),
      });
      assetName = '';
      assetUrl = '';
      await fetchAssets();
    } finally {
      loading = false;
    }
  }

  async function deleteAsset(id: string) {
    await fetch(`${getApiBase()}/api/assets/${encodeURIComponent(id)}`, { method: 'DELETE' });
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
    aria-label="Escenografía y Galería"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-header">
      <div>
        <h2>🌲 Escenografía y Galería de Arte</h2>
        <p class="subtitle">
          Colocá objetos interactivos, luces de antorcha y reutilizá mapas, tokens o props guardados.
        </p>
      </div>
      <button type="button" class="close-btn" onclick={onClose}>✕</button>
    </header>

    <nav class="tabs">
      <button type="button" class:active={tab === 'props'} onclick={() => (tab = 'props')}>
        🌲 Escenografía en escena ({propsList.length})
      </button>
      <button type="button" class:active={tab === 'gallery'} onclick={() => (tab = 'gallery')}>
        🖼️ Galería ({assets.length})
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
                      {pr.layer === 'gm' ? '🔒 Solo DM' : 'Visible'} ·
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
                    <button
                      type="button"
                      onclick={() => onUpdateProp({ ...pr, locked: !pr.locked })}
                      title="Bloquear/Desbloquear arrastre en tablero"
                    >
                      {pr.locked ? '🔒 Bloqueado' : '🔓 Libre'}
                    </button>
                    <button
                      type="button"
                      onclick={() =>
                        onUpdateProp({
                          ...pr,
                          layer: pr.layer === 'gm' ? 'tokens' : 'gm',
                        })}
                    >
                      {pr.layer === 'gm' ? '👁️ Solo DM' : '👁️ Público'}
                    </button>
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
        <div class="gallery-add">
          <input type="text" bind:value={assetName} placeholder="Nombre del recurso..." />
          <select bind:value={assetCat}>
            <option value="prop">Escenografía</option>
            <option value="token">Token / Avatar</option>
            <option value="map">Mapa</option>
          </select>
          <input type="text" bind:value={assetUrl} placeholder="URL o subir archivo..." />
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
            💾 Guardar
          </button>
        </div>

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

        <div class="assets-grid">
          {#each filteredAssets as a (a.id)}
            <div class="asset-card">
              <img src={a.url} alt={a.name} />
              <strong>{a.name}</strong>
              <span class="meta">{a.category}</span>
              <div class="asset-actions">
                {#if a.category === 'map'}
                  <button
                    type="button"
                    onclick={() => {
                      onUseAssetAsMap(a.url);
                      onClose();
                    }}
                  >
                    Usar Mapa
                  </button>
                {:else if a.category === 'token'}
                  <button
                    type="button"
                    onclick={() => {
                      onUseAssetAsToken(a.name, a.url);
                      onClose();
                    }}
                  >
                    + Token
                  </button>
                {:else}
                  <button type="button" onclick={() => spawnImageProp(a.name, a.url)}>
                    + Escena
                  </button>
                {/if}
                <button type="button" class="btn-danger" onclick={() => deleteAsset(a.id)}>
                  🗑️
                </button>
              </div>
            </div>
          {/each}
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
    width: min(980px, 100%);
    height: min(680px, 90vh);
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

  .gallery-add {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .gallery-add input,
  .gallery-add select,
  .mini-field input {
    background: #0b1120;
    border: 1px solid #334155;
    color: #f8fafc;
    border-radius: 7px;
    padding: 6px 8px;
    font-size: 0.78rem;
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
  .assets-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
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
  .asset-card img {
    width: 100%;
    height: 110px;
    object-fit: cover;
    border-radius: 6px;
    background: #020617;
  }
  .asset-actions {
    display: flex;
    gap: 5px;
    justify-content: space-between;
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
</style>
