<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import {
    SCENERY_CATALOG,
    buildSceneryMesh,
    type SceneryGroup,
    type ScenerySpec,
  } from '../lib/models3d/sceneryCatalog';
  import { renderModelThumbnail } from '../lib/models3d/thumbnailRenderer';
  import { LAYER_MENU_ORDER, type MapProp, type TokenLayer } from '../lib/protocol';

  interface Props {
    isGm: boolean;
    connected: boolean;
    gridSize: number;
    viewportCenter: { x: number; y: number };
    onClose: () => void;
    onAddProp: (prop: MapProp) => void;
  }

  let { isGm: _isGm, connected, gridSize, viewportCenter, onClose, onAddProp }: Props = $props();

  let searchQ = $state('');
  let filterGroup = $state<'all' | SceneryGroup>('all');
  let spawnRotation = $state(0);
  let spawnScale = $state(1);
  let layerOverride = $state<'auto' | TokenLayer>('auto');
  let thumbs = $state<Record<string, string>>({});
  let placedNotice = $state<string | null>(null);
  let placedTimer: ReturnType<typeof setTimeout> | null = null;
  let rafId = 0;

  const filtered = $derived(
    SCENERY_CATALOG.filter((s) => {
      if (filterGroup !== 'all' && s.group !== filterGroup) return false;
      const q = searchQ.trim().toLowerCase();
      if (q && !s.name.toLowerCase().includes(q)) return false;
      return true;
    })
  );

  const grouped = $derived.by(() => {
    const groups: { id: SceneryGroup; label: string; items: ScenerySpec[] }[] = [
      { id: 'environment', label: 'Entorno', items: [] },
      { id: 'objects', label: 'Objetos', items: [] },
      { id: 'structures', label: 'Construcciones', items: [] },
    ];
    for (const s of filtered) {
      groups.find((g) => g.id === s.group)?.items.push(s);
    }
    return groups.filter((g) => g.items.length > 0);
  });

  onMount(() => {
    let idx = 0;
    const step = () => {
      const end = Math.min(idx + 8, SCENERY_CATALOG.length);
      if (idx < end) {
        const next: Record<string, string> = {};
        for (let i = idx; i < end; i++) {
          const s = SCENERY_CATALOG[i];
          next[s.id] = renderModelThumbnail(
            `scenery:${s.id}`,
            () => buildSceneryMesh(s.id),
            s.name,
            s.primaryColor
          );
        }
        thumbs = { ...thumbs, ...next };
        idx = end;
      }
      if (idx < SCENERY_CATALOG.length) {
        rafId = requestAnimationFrame(step);
      }
    };
    rafId = requestAnimationFrame(step);
  });

  onDestroy(() => {
    if (rafId) cancelAnimationFrame(rafId);
    if (placedTimer) clearTimeout(placedTimer);
  });

  function spawnPiece(spec: ScenerySpec) {
    if (!connected) return;
    const gs = Math.max(20, gridSize || 50);
    const thumb =
      thumbs[spec.id] ??
      renderModelThumbnail(
        `scenery:${spec.id}`,
        () => buildSceneryMesh(spec.id),
        spec.name,
        spec.primaryColor
      );
    onAddProp({
      id: '',
      label: spec.name,
      icon: spec.group === 'environment' ? '🌲' : spec.group === 'objects' ? '🕯️' : '🏛️',
      image_url: thumb,
      x: Math.round(viewportCenter.x / gs) * gs + gs / 2,
      y: Math.round(viewportCenter.y / gs) * gs + gs / 2,
      width: Math.max(24, spec.gridW * gs * spawnScale),
      height: Math.max(24, spec.gridH * gs * spawnScale),
      rotation: spawnRotation,
      layer: layerOverride === 'auto' ? spec.defaultLayer : layerOverride,
      locked: false,
      light_radius: spec.lightFeet > 0 ? (spec.lightFeet / 5) * gs : 0,
      light_color: spec.lightColor,
      model_id: spec.id,
    });
    placedNotice = `✓ "${spec.name}" colocado en el mapa`;
    if (placedTimer) clearTimeout(placedTimer);
    placedTimer = setTimeout(() => {
      placedNotice = null;
    }, 2200);
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="gallery-modal"
    role="dialog"
    aria-modal="true"
    aria-label="Galería de escenografía"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-head">
      <div>
        <h2>🏛️ Galería de escenografía y construcciones</h2>
        <p class="subtitle">
          Haz clic en cualquier pieza de entorno, objeto o estructura para colocarla en el centro del mapa.
        </p>
      </div>
      <button type="button" class="close-btn" onclick={onClose}>✕</button>
    </header>

    <div class="toolbar">
      <div class="search-box">
        <span>🔍</span>
        <input type="search" bind:value={searchQ} placeholder="Buscar modelos..." />
      </div>
      <div class="filter-tabs">
        <button type="button" class:active={filterGroup === 'all'} onclick={() => (filterGroup = 'all')}>
          Todos
        </button>
        <button
          type="button"
          class:active={filterGroup === 'environment'}
          onclick={() => (filterGroup = 'environment')}
        >
          Entorno
        </button>
        <button
          type="button"
          class:active={filterGroup === 'objects'}
          onclick={() => (filterGroup = 'objects')}
        >
          Objetos
        </button>
        <button
          type="button"
          class:active={filterGroup === 'structures'}
          onclick={() => (filterGroup = 'structures')}
        >
          Construcciones
        </button>
      </div>
    </div>

    <div class="options-strip">
      <span>{filtered.length} modelos</span>
      {#if placedNotice}
        <span class="placed-toast">{placedNotice}</span>
      {/if}
      <div class="spawn-opts">
        <label>
          <span>Rotación:</span>
          <select bind:value={spawnRotation}>
            <option value={0}>0°</option>
            <option value={90}>90°</option>
            <option value={180}>180°</option>
            <option value={270}>270°</option>
          </select>
        </label>
        <label>
          <span>Escala:</span>
          <select bind:value={spawnScale}>
            <option value={0.75}>0.75×</option>
            <option value={1}>1×</option>
            <option value={1.5}>1.5×</option>
            <option value={2}>2×</option>
          </select>
        </label>
        <label>
          <span>Capa:</span>
          <select bind:value={layerOverride}>
            <option value="auto">Automática</option>
            {#each LAYER_MENU_ORDER as l (l.id)}
              <option value={l.id}>{l.icon} {l.label}</option>
            {/each}
          </select>
        </label>
      </div>
    </div>

    <div class="modal-body">
      {#each grouped as sec (sec.id)}
        <section class="group-section">
          <div class="group-head">
            <h3>{sec.label}</h3>
            <span>{sec.items.length}</span>
          </div>
          <div class="cards-grid">
            {#each sec.items as spec (spec.id)}
              <button
                type="button"
                class="model-card"
                disabled={!connected}
                onclick={() => spawnPiece(spec)}
                title={connected ? `Colocar ${spec.name}` : 'Conéctate a una sala para colocar escenografía'}
              >
                <div class="thumb-wrap">
                  {#if thumbs[spec.id]}
                    <img src={thumbs[spec.id]} alt={spec.name} />
                  {:else}
                    <div class="thumb-loading" style:background={spec.primaryColor}></div>
                  {/if}
                  {#if spec.lightFeet > 0}
                    <span class="light-tag">💡 {spec.lightFeet}ft</span>
                  {/if}
                </div>
                <span class="model-name">{spec.name}</span>
              </button>
            {/each}
          </div>
        </section>
      {/each}
    </div>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(2, 6, 23, 0.8);
    backdrop-filter: blur(4px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 130;
    padding: 16px;
  }
  .gallery-modal {
    width: min(1060px, 100%);
    height: min(740px, 92vh);
    background: #18181b;
    border: 1px solid #3f3f46;
    border-radius: 12px;
    color: #f4f4f5;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .modal-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 14px 18px;
    border-bottom: 1px solid #27272a;
    background: #141417;
  }
  .modal-head h2 {
    margin: 0;
    font-size: 1.05rem;
  }
  .subtitle {
    margin: 2px 0 0;
    font-size: 0.78rem;
    color: #a1a1aa;
  }
  .close-btn {
    background: transparent;
    border: none;
    color: #a1a1aa;
    font-size: 1.15rem;
    cursor: pointer;
  }
  .toolbar {
    display: flex;
    gap: 10px;
    padding: 12px 18px 6px;
    align-items: center;
    flex-wrap: wrap;
  }
  .search-box {
    flex: 1;
    min-width: 220px;
    display: flex;
    align-items: center;
    gap: 8px;
    background: #09090b;
    border: 1px solid #27272a;
    border-radius: 8px;
    padding: 6px 10px;
  }
  .search-box input {
    flex: 1;
    background: transparent;
    border: none;
    color: #f4f4f5;
    font-size: 0.85rem;
    outline: none;
  }
  .filter-tabs {
    display: flex;
    gap: 4px;
    background: #09090b;
    border: 1px solid #27272a;
    border-radius: 8px;
    padding: 3px;
  }
  .filter-tabs button {
    background: transparent;
    border: 1px solid transparent;
    color: #a1a1aa;
    border-radius: 6px;
    padding: 5px 10px;
    font-size: 0.8rem;
    cursor: pointer;
  }
  .filter-tabs button.active {
    background: #27272a;
    border-color: #c2410c;
    color: #fff;
  }
  .options-strip {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    padding: 2px 18px 8px;
    font-size: 0.75rem;
    color: #a1a1aa;
  }
  .spawn-opts {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .spawn-opts label {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .spawn-opts select {
    background: #09090b;
    border: 1px solid #3f3f46;
    color: #f4f4f5;
    border-radius: 5px;
    padding: 3px 6px;
    font-size: 0.74rem;
  }
  .modal-body {
    flex: 1;
    overflow-y: auto;
    padding: 6px 18px 18px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .group-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 8px;
  }
  .group-head h3 {
    margin: 0;
    font-size: 0.9rem;
    color: #e4e4e7;
  }
  .group-head span {
    font-size: 0.75rem;
    color: #a1a1aa;
  }
  .cards-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    gap: 10px;
  }
  .model-card {
    background: #27272a;
    border: 1px solid #3f3f46;
    border-radius: 9px;
    padding: 0;
    overflow: hidden;
    color: #f4f4f5;
    display: flex;
    flex-direction: column;
    cursor: pointer;
    transition: transform 0.12s, border-color 0.12s;
  }
  .model-card:hover:not(:disabled) {
    transform: translateY(-2px);
    border-color: #ea580c;
  }
  .model-card:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .thumb-wrap {
    position: relative;
    width: 100%;
    height: 120px;
    background: radial-gradient(circle at 50% 42%, #52525b 0%, #27272a 85%);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .thumb-wrap img {
    width: 112px;
    height: 112px;
    object-fit: contain;
  }
  .thumb-loading {
    width: 48px;
    height: 48px;
    border-radius: 8px;
    opacity: 0.6;
  }
  .light-tag {
    position: absolute;
    top: 6px;
    right: 6px;
    background: rgba(9, 9, 11, 0.8);
    border-radius: 999px;
    padding: 1px 6px;
    font-size: 0.65rem;
    color: #fbbf24;
  }
  .model-name {
    padding: 7px 8px;
    font-size: 0.78rem;
    text-align: left;
    background: #1f1f23;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .placed-toast {
    color: #4ade80;
    font-size: 0.78rem;
    font-weight: 600;
  }
</style>
