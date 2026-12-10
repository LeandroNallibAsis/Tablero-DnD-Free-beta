<script lang="ts">
  import { onMount } from 'svelte';
  import { sanitizeMediaUrl } from '../lib/security';

  interface Props {
    imageUrl: string;
    naturalWidth: number;
    naturalHeight: number;
    gridSize: number;
    initialCols: number;
    initialRows: number;
    onConfirm: (cols: number, rows: number) => void;
    onCancel: () => void;
  }

  let {
    imageUrl,
    naturalWidth,
    naturalHeight,
    gridSize,
    initialCols,
    initialRows,
    onConfirm,
    onCancel,
  }: Props = $props();

  let cols = $state(10);
  let rows = $state(10);
  let lockRatio = $state(true);

  const safeW = $derived(Math.max(1, Math.round(naturalWidth || 1)));
  const safeH = $derived(Math.max(1, Math.round(naturalHeight || 1)));
  const safeGs = $derived(Math.max(20, Math.round(gridSize || 50)));

  onMount(() => {
    const w = Math.max(1, naturalWidth || 1);
    const h = Math.max(1, naturalHeight || 1);
    const gs = Math.max(20, gridSize || 50);
    cols = initialCols > 0 ? clampCells(initialCols) : clampCells(Math.round(w / gs));
    rows = initialRows > 0 ? clampCells(initialRows) : clampCells(Math.round(h / gs));
  });

  function clampCells(v: number): number {
    if (!Number.isFinite(v)) return 1;
    return Math.max(1, Math.min(500, Math.round(v)));
  }

  function handleColsChange(raw: number) {
    const next = clampCells(raw);
    cols = next;
    if (lockRatio) {
      rows = clampCells(Math.round((next * safeH) / safeW));
    }
  }

  function handleRowsChange(raw: number) {
    const next = clampCells(raw);
    rows = next;
    if (lockRatio) {
      cols = clampCells(Math.round((next * safeW) / safeH));
    }
  }

  const cellImgW = $derived(Math.round((safeW / Math.max(1, cols)) * 10) / 10);
  const cellImgH = $derived(Math.round((safeH / Math.max(1, rows)) * 10) / 10);
  const boardW = $derived(Math.max(1, cols) * safeGs);
  const boardH = $derived(Math.max(1, rows) * safeGs);
  const isStretched = $derived(
    Math.abs(safeW / Math.max(1, cols) / (safeH / Math.max(1, rows)) - 1) > 0.1
  );
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape') onCancel();
  }}
/>

<div class="modal-backdrop" role="presentation" onclick={onCancel}>
  <div
    class="map-size-modal"
    role="dialog"
    aria-modal="true"
    aria-label="Dimensiones del mapa"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onCancel();
    }}
  >
    <header class="modal-head">
      <h3>📐 Dimensiones del mapa</h3>
      <button type="button" class="close-btn" onclick={onCancel} aria-label="Cerrar">✕</button>
    </header>

    <div class="modal-body">
      <p class="subtitle">¿Cuántas casillas ocupa la imagen?</p>

      <div class="inputs-row">
        <label class="field">
          <span>Casillas de ancho</span>
          <input
            type="number"
            min="1"
            max="500"
            step="1"
            value={cols}
            oninput={(e) => handleColsChange(Number((e.currentTarget as HTMLInputElement).value))}
          />
        </label>
        <label class="field">
          <span>Casillas de alto</span>
          <input
            type="number"
            min="1"
            max="500"
            step="1"
            value={rows}
            oninput={(e) => handleRowsChange(Number((e.currentTarget as HTMLInputElement).value))}
          />
        </label>
      </div>

      <label class="ratio-check">
        <input type="checkbox" bind:checked={lockRatio} />
        <span>🔗 Mantener proporción</span>
      </label>

      <div class="preview-box">
        <div class="preview-stage">
          {#if sanitizeMediaUrl(imageUrl)}
            <img
              src={sanitizeMediaUrl(imageUrl)}
              alt="Vista previa del mapa"
              referrerpolicy="no-referrer"
            />
          {/if}
          <div
            class="grid-overlay"
            style={`background-size: calc(100% / ${Math.max(1, cols)}) calc(100% / ${Math.max(1, rows)});`}
          ></div>
        </div>
      </div>

      <div class="info-line">
        Imagen: {safeW}×{safeH} px · Casilla en imagen: {cellImgW}×{cellImgH} px · En el tablero: {boardW}×{boardH} px
      </div>

      {#if isStretched}
        <div class="stretch-warn">
          ⚠️ Las casillas quedarán estiradas (no son cuadradas)
        </div>
      {/if}

      <div class="actions-row">
        <button type="button" class="btn-secondary" onclick={() => onConfirm(0, 0)}>
          Usar tamaño original
        </button>
        <button type="button" class="btn-secondary" onclick={onCancel}>
          Cancelar
        </button>
        <button type="button" class="btn-primary" onclick={() => onConfirm(cols, rows)}>
          Aplicar
        </button>
      </div>
    </div>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(2, 6, 23, 0.72);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 120;
    padding: 1rem;
  }
  .map-size-modal {
    width: 100%;
    max-width: 500px;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 12px;
    color: #f8fafc;
    overflow: hidden;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.7);
  }
  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.85rem 1rem;
    background: #1e293b;
    border-bottom: 1px solid #334155;
  }
  .modal-head h3 {
    margin: 0;
    font-size: 0.98rem;
  }
  .close-btn {
    background: transparent;
    border: none;
    color: #94a3b8;
    font-size: 1.05rem;
    cursor: pointer;
  }
  .modal-body {
    padding: 0.95rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
  }
  .subtitle {
    margin: 0;
    font-size: 0.85rem;
    color: #cbd5e1;
  }
  .inputs-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.65rem;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.78rem;
    color: #cbd5e1;
  }
  .field input {
    background: #020617;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #f8fafc;
    padding: 0.45rem 0.6rem;
    font-size: 0.88rem;
  }
  .ratio-check {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.8rem;
    color: #cbd5e1;
    cursor: pointer;
    user-select: none;
  }
  .preview-box {
    display: flex;
    align-items: center;
    justify-content: center;
    background: #020617;
    border: 1px solid #1e293b;
    border-radius: 8px;
    padding: 0.5rem;
    min-height: 140px;
  }
  .preview-stage {
    position: relative;
    display: inline-block;
    line-height: 0;
    border-radius: 4px;
    overflow: hidden;
  }
  .preview-stage img {
    display: block;
    max-width: 420px;
    max-height: 300px;
    width: auto;
    height: auto;
    object-fit: contain;
  }
  .grid-overlay {
    position: absolute;
    inset: 0;
    pointer-events: none;
    background-image:
      linear-gradient(to right, rgba(255, 255, 255, 0.35) 1px, transparent 1px),
      linear-gradient(to bottom, rgba(255, 255, 255, 0.35) 1px, transparent 1px);
    border-right: 1px solid rgba(255, 255, 255, 0.35);
    border-bottom: 1px solid rgba(255, 255, 255, 0.35);
  }
  .info-line {
    font-size: 0.76rem;
    color: #94a3b8;
    line-height: 1.35;
  }
  .stretch-warn {
    font-size: 0.78rem;
    color: #fbbf24;
    background: rgba(245, 158, 11, 0.14);
    border: 1px solid rgba(245, 158, 11, 0.35);
    border-radius: 6px;
    padding: 0.4rem 0.6rem;
  }
  .actions-row {
    display: flex;
    gap: 0.5rem;
    justify-content: flex-end;
    margin-top: 0.15rem;
  }
  .actions-row button {
    border-radius: 7px;
    padding: 0.5rem 0.85rem;
    font-size: 0.82rem;
    font-weight: 600;
    cursor: pointer;
    border: 1px solid transparent;
  }
  .btn-secondary {
    background: #1e293b;
    border-color: #334155 !important;
    color: #e2e8f0;
  }
  .btn-secondary:hover {
    background: #334155;
  }
  .btn-primary {
    background: #2563eb;
    color: #ffffff;
  }
  .btn-primary:hover {
    background: #1d4ed8;
  }

  :global(.layout.light-theme) .map-size-modal {
    background: #ffffff;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .modal-head {
    background: #f1f5f9;
    border-color: #cbd5e1;
  }
  :global(.layout.light-theme) .subtitle,
  :global(.layout.light-theme) .field,
  :global(.layout.light-theme) .ratio-check {
    color: #334155;
  }
  :global(.layout.light-theme) .field input {
    background: #f8fafc;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .preview-box {
    background: #f1f5f9;
    border-color: #cbd5e1;
  }
  :global(.layout.light-theme) .btn-secondary {
    background: #e2e8f0;
    border-color: #cbd5e1 !important;
    color: #0f172a;
  }
</style>
