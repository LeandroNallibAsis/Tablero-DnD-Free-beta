<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import {
    MINIATURES_CATALOG,
    buildMiniatureMesh,
    type MiniatureGroup,
    type MiniatureSpec,
  } from '../lib/models3d/miniaturesCatalog';
  import { renderModelThumbnail } from '../lib/models3d/thumbnailRenderer';
  import type { Token } from '../lib/protocol';

  interface Props {
    targetToken?: Token | null;
    isGm: boolean;
    connected: boolean;
    onClose: () => void;
    onAssignToToken?: (token: Token, modelId: string, thumbUrl: string) => void;
    onSpawnMiniature?: (spec: MiniatureSpec, thumbUrl: string) => void;
  }

  let {
    targetToken = null,
    isGm,
    connected,
    onClose,
    onAssignToToken,
    onSpawnMiniature,
  }: Props = $props();

  let searchQ = $state('');
  let filterGroup = $state<'all' | MiniatureGroup>('all');
  let thumbs = $state<Record<string, string>>({});
  let rafId = 0;

  const filtered = $derived(
    MINIATURES_CATALOG.filter((m) => {
      if (filterGroup !== 'all' && m.group !== filterGroup) return false;
      const q = searchQ.trim().toLowerCase();
      if (q && !m.name.toLowerCase().includes(q)) return false;
      return true;
    })
  );

  const grouped = $derived.by(() => {
    const groups: { id: MiniatureGroup; label: string; items: MiniatureSpec[] }[] = [
      { id: 'characters', label: 'Personajes', items: [] },
      { id: 'creatures', label: 'Criaturas', items: [] },
      { id: 'rivals', label: 'Rivales', items: [] },
    ];
    for (const m of filtered) {
      groups.find((g) => g.id === m.group)?.items.push(m);
    }
    return groups.filter((g) => g.items.length > 0);
  });

  onMount(() => {
    let idx = 0;
    const step = () => {
      const end = Math.min(idx + 8, MINIATURES_CATALOG.length);
      if (idx < end) {
        const next: Record<string, string> = {};
        for (let i = idx; i < end; i++) {
          const m = MINIATURES_CATALOG[i];
          next[m.id] = renderModelThumbnail(
            `mini:${m.id}`,
            () => buildMiniatureMesh(m.id),
            m.name,
            m.primaryColor
          );
        }
        thumbs = { ...thumbs, ...next };
        idx = end;
      }
      if (idx < MINIATURES_CATALOG.length) {
        rafId = requestAnimationFrame(step);
      }
    };
    rafId = requestAnimationFrame(step);
  });

  onDestroy(() => {
    if (rafId) cancelAnimationFrame(rafId);
  });

  function pickMiniature(spec: MiniatureSpec) {
    const thumb =
      thumbs[spec.id] ??
      renderModelThumbnail(`mini:${spec.id}`, () => buildMiniatureMesh(spec.id), spec.name, spec.primaryColor);
    if (targetToken && onAssignToToken) {
      onAssignToToken(targetToken, spec.id, thumb);
    } else if (onSpawnMiniature) {
      onSpawnMiniature(spec, thumb);
    }
    onClose();
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="gallery-modal"
    role="dialog"
    aria-modal="true"
    aria-label="Galería de miniaturas"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-head">
      <div>
        <h2>🧙 Galería de miniaturas</h2>
        <p class="subtitle">
          {#if targetToken}
            Selecciona un modelo 3D para asignar a <strong>{targetToken.label}</strong>
          {:else}
            Haz clic en cualquier miniatura para desplegarla en el tablero 2D/3D
          {/if}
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
          class:active={filterGroup === 'characters'}
          onclick={() => (filterGroup = 'characters')}
        >
          Personajes
        </button>
        <button
          type="button"
          class:active={filterGroup === 'creatures'}
          onclick={() => (filterGroup = 'creatures')}
        >
          Criaturas
        </button>
        <button
          type="button"
          class:active={filterGroup === 'rivals'}
          onclick={() => (filterGroup = 'rivals')}
        >
          Rivales
        </button>
      </div>
    </div>

    <div class="count-strip">{filtered.length} modelos</div>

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
                disabled={!connected || (!targetToken && !isGm && spec.group !== 'characters')}
                onclick={() => pickMiniature(spec)}
              >
                <div class="thumb-wrap">
                  {#if thumbs[spec.id]}
                    <img src={thumbs[spec.id]} alt={spec.name} />
                  {:else}
                    <div class="thumb-loading" style:background={spec.primaryColor}></div>
                  {/if}
                  <span class="size-tag">{spec.defaultSize}×{spec.defaultSize}</span>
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
  .count-strip {
    padding: 0 18px 8px;
    font-size: 0.75rem;
    color: #a1a1aa;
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
    border-radius: 50%;
    opacity: 0.6;
  }
  .size-tag {
    position: absolute;
    top: 6px;
    right: 6px;
    background: rgba(9, 9, 11, 0.75);
    border-radius: 999px;
    padding: 1px 6px;
    font-size: 0.65rem;
    color: #d4d4d8;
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
</style>
