<script lang="ts">
  import type { Handout } from '../lib/protocol';
  import { sanitizeMediaUrl } from '../lib/security';

  interface Props {
    handouts: Handout[];
    isGm: boolean;
    connected: boolean;
    onClose: () => void;
    onUpsert: (handout: Handout) => void;
    onDelete: (id: string) => void;
    onShowToPlayers: (id: string) => void;
  }

  let {
    handouts,
    isGm,
    connected,
    onClose,
    onUpsert,
    onDelete,
    onShowToPlayers,
  }: Props = $props();

  const defaultFolders = ['General', 'PNJs', 'Lore / Mundo', 'Misiones', 'Botín'];

  let selectedId = $state<string | null>(null);
  let search = $state('');
  let folderFilter = $state<string>('Todas');

  // Campos de edición
  let editId = $state('');
  let editTitle = $state('');
  let editFolder = $state('General');
  let editContent = $state('');
  let editImageUrl = $state('');
  let editImageError = $state('');
  let editVisible = $state(false);
  let editingMode = $state(false);

  let imageFileEl = $state<HTMLInputElement | null>(null);

  const folders = $derived(
    Array.from(new Set([...defaultFolders, ...handouts.map((h) => h.folder || 'General')]))
  );

  const visibleHandouts = $derived(
    handouts.filter((h) => {
      if (!isGm && !h.visible_to_players) return false;
      if (folderFilter !== 'Todas' && (h.folder || 'General') !== folderFilter) return false;
      if (search.trim()) {
        const q = search.trim().toLowerCase();
        return (
          h.title.toLowerCase().includes(q) ||
          h.content.toLowerCase().includes(q) ||
          (h.folder || '').toLowerCase().includes(q)
        );
      }
      return true;
    })
  );

  const selectedHandout = $derived(
    visibleHandouts.find((h) => h.id === selectedId) ?? visibleHandouts[0] ?? null
  );

  function startNew() {
    editId = '';
    editTitle = 'Nueva nota de campaña';
    editFolder = folderFilter !== 'Todas' ? folderFilter : 'General';
    editContent = '';
    editImageUrl = '';
    editVisible = false;
    editingMode = true;
  }

  function startEdit(h: Handout) {
    editId = h.id;
    editTitle = h.title;
    editFolder = h.folder || 'General';
    editContent = h.content;
    editImageUrl = h.image_url ?? '';
    editVisible = h.visible_to_players;
    editingMode = true;
  }

  function saveEdit() {
    if (!editTitle.trim()) return;
    const rawImg = editImageUrl.trim();
    const safeImg = rawImg ? sanitizeMediaUrl(rawImg) : null;
    if (rawImg && !safeImg) {
      editImageError = 'URL de imagen inválida. Usa https://, http://, ruta relativa o data:image/* (PNG/JPEG/WebP/GIF).';
      return;
    }
    editImageError = '';
    const payload: Handout = {
      id: editId,
      folder: editFolder.trim() || 'General',
      title: editTitle.trim(),
      content: editContent,
      image_url: safeImg,
      visible_to_players: editVisible,
      updated_at: Math.floor(Date.now() / 1000),
    };
    onUpsert(payload);
    editingMode = false;
  }

  function handleImageUpload(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        editImageUrl = reader.result;
      }
    };
    reader.readAsDataURL(file);
    input.value = '';
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="journal-modal"
    role="dialog"
    aria-modal="true"
    aria-label="Diario y Handouts"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-header">
      <div>
        <h2>📜 Diario de Campaña y Handouts</h2>
        <p class="subtitle">
          {isGm
            ? 'Organizá notas secretas, cartas, mapas e ilustraciones para revelar a la mesa.'
            : 'Documentos, pistas e ilustraciones compartidas por el Dungeon Master.'}
        </p>
      </div>
      <button type="button" class="close-btn" onclick={onClose}>✕</button>
    </header>

    <div class="journal-body">
      <aside class="journal-sidebar">
        <div class="sidebar-controls">
          <input
            type="text"
            class="search-input"
            bind:value={search}
            placeholder="Buscar nota o handout..."
          />
          <select bind:value={folderFilter}>
            <option value="Todas">📁 Todas las carpetas</option>
            {#each folders as f}
              <option value={f}>📁 {f}</option>
            {/each}
          </select>
          {#if isGm}
            <button type="button" class="btn-new" disabled={!connected} onclick={startNew}>
              + Nuevo Handout / Nota
            </button>
          {/if}
        </div>

        <div class="handout-list">
          {#if visibleHandouts.length === 0}
            <p class="empty-hint">No hay entradas visibles en esta carpeta.</p>
          {:else}
            {#each visibleHandouts as h (h.id)}
              <button
                type="button"
                class="handout-item"
                class:active={!editingMode && selectedHandout?.id === h.id}
                onclick={() => {
                  selectedId = h.id;
                  editingMode = false;
                }}
              >
                <div class="item-top">
                  <span class="item-title">{h.title}</span>
                  {#if isGm}
                    <span class="vis-badge" class:public={h.visible_to_players}>
                      {h.visible_to_players ? '👁️ Público' : '🔒 DM'}
                    </span>
                  {/if}
                </div>
                <span class="item-folder">{h.folder || 'General'}</span>
              </button>
            {/each}
          {/if}
        </div>
      </aside>

      <main class="journal-main">
        {#if editingMode && isGm}
          <div class="editor-form">
            <h3>{editId ? 'Editar entrada' : 'Crear entrada en Diario'}</h3>
            <div class="form-row">
              <label>
                Título
                <input type="text" bind:value={editTitle} placeholder="Ej: Carta del Conde Strahd" />
              </label>
              <label>
                Carpeta
                <input type="text" list="journal-folders" bind:value={editFolder} />
                <datalist id="journal-folders">
                  {#each folders as f}
                    <option value={f}></option>
                  {/each}
                </datalist>
              </label>
            </div>

            <div class="form-row">
              <label class="grow">
                Imagen / Ilustración (URL o archivo local)
                <input
                  type="text"
                  bind:value={editImageUrl}
                  oninput={() => (editImageError = '')}
                  placeholder="https://... o subir imagen"
                />
              </label>
              <div class="upload-wrap">
                <input
                  bind:this={imageFileEl}
                  type="file"
                  accept="image/*"
                  class="hidden-file"
                  onchange={handleImageUpload}
                />
                <button type="button" onclick={() => imageFileEl?.click()}>🖼️ Subir imagen</button>
              </div>
            </div>

            {#if editImageError}
              <p class="img-url-error">{editImageError}</p>
            {/if}
            {#if sanitizeMediaUrl(editImageUrl)}
              <div class="preview-img-wrap">
                <img
                  src={sanitizeMediaUrl(editImageUrl)}
                  alt="Vista previa"
                  class="preview-img"
                  referrerpolicy="no-referrer"
                />
              </div>
            {/if}

            <label class="content-label">
              Contenido / Texto
              <textarea
                rows="8"
                bind:value={editContent}
                placeholder="Escribí pistas, diálogos, descripciones o secretos de la aventura..."
              ></textarea>
            </label>

            <label class="checkbox-inline">
              <input type="checkbox" bind:checked={editVisible} />
              <span>Visible para jugadores en su Diario</span>
            </label>

            <div class="editor-actions">
              <button type="button" class="btn-primary" onclick={saveEdit}>💾 Guardar</button>
              <button type="button" onclick={() => (editingMode = false)}>Cancelar</button>
            </div>
          </div>
        {:else if selectedHandout}
          <article class="handout-view">
            <div class="view-header">
              <div>
                <span class="folder-pill">📁 {selectedHandout.folder || 'General'}</span>
                <h3>{selectedHandout.title}</h3>
              </div>
              {#if isGm}
                <div class="view-actions">
                  <button
                    type="button"
                    class="btn-present"
                    disabled={!connected}
                    onclick={() => onShowToPlayers(selectedHandout.id)}
                  >
                    👁️ Mostrar a todos
                  </button>
                  <button type="button" onclick={() => startEdit(selectedHandout)}>✏️ Editar</button>
                  <button
                    type="button"
                    class="btn-danger"
                    onclick={() => {
                      onDelete(selectedHandout.id);
                      selectedId = null;
                    }}
                  >
                    🗑️
                  </button>
                </div>
              {/if}
            </div>

            {#if sanitizeMediaUrl(selectedHandout.image_url)}
              <div class="view-image-box">
                <img
                  src={sanitizeMediaUrl(selectedHandout.image_url)}
                  alt={selectedHandout.title}
                  referrerpolicy="no-referrer"
                />
              </div>
            {/if}

            <div class="view-content">
              {#if selectedHandout.content.trim()}
                <p>{selectedHandout.content}</p>
              {:else}
                <p class="muted">Sin texto adicional.</p>
              {/if}
            </div>
          </article>
        {:else}
          <div class="empty-state">
            <p>Seleccioná una entrada del diario o creá una nueva.</p>
          </div>
        {/if}
      </main>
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

  .journal-modal {
    width: min(980px, 100%);
    height: min(680px, 90vh);
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 14px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    color: #e2e8f0;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.6);
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 18px;
    border-bottom: 1px solid #1e293b;
    background: #0b1120;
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

  .journal-body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 280px 1fr;
  }

  .journal-sidebar {
    border-right: 1px solid #1e293b;
    background: #0b1120;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .sidebar-controls {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    border-bottom: 1px solid #1e293b;
  }

  .sidebar-controls input,
  .sidebar-controls select {
    background: #0f172a;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 7px;
    padding: 6px 8px;
    font-size: 0.8rem;
  }

  .btn-new {
    background: #2563eb;
    border: 1px solid #3b82f6;
    color: #fff;
    border-radius: 7px;
    padding: 7px 10px;
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
  }

  .handout-list {
    flex: 1;
    overflow-y: auto;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .handout-item {
    text-align: left;
    background: #0f172a;
    border: 1px solid #1e293b;
    border-radius: 8px;
    padding: 8px 10px;
    color: #e2e8f0;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .handout-item.active {
    border-color: #38bdf8;
    background: #172554;
  }

  .item-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
  }

  .item-title {
    font-size: 0.84rem;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .item-folder {
    font-size: 0.7rem;
    color: #94a3b8;
  }

  .vis-badge {
    font-size: 0.65rem;
    padding: 1px 6px;
    border-radius: 999px;
    background: #334155;
    color: #cbd5e1;
    flex-shrink: 0;
  }

  .vis-badge.public {
    background: #14532d;
    color: #86efac;
  }

  .journal-main {
    padding: 16px 20px;
    overflow-y: auto;
    min-height: 0;
  }

  .editor-form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .editor-form h3 {
    margin: 0;
    font-size: 1rem;
  }

  .form-row {
    display: flex;
    gap: 10px;
    align-items: flex-end;
  }

  .form-row label,
  .content-label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 0.76rem;
    color: #94a3b8;
    flex: 1;
  }

  .form-row input,
  .content-label textarea {
    background: #0b1120;
    border: 1px solid #334155;
    border-radius: 8px;
    color: #f8fafc;
    padding: 7px 10px;
    font-size: 0.84rem;
    font-family: inherit;
  }

  .hidden-file {
    display: none;
  }

  .upload-wrap button,
  .editor-actions button,
  .view-actions button {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 8px;
    padding: 7px 11px;
    font-size: 0.78rem;
    cursor: pointer;
  }

  .btn-primary {
    background: #2563eb !important;
    border-color: #3b82f6 !important;
    color: #fff !important;
    font-weight: 600;
  }

  .btn-present {
    background: #0f766e !important;
    border-color: #14b8a6 !important;
    color: #f0fdfa !important;
    font-weight: 600;
  }

  .btn-danger {
    background: #7f1d1d !important;
    border-color: #ef4444 !important;
  }

  .preview-img-wrap {
    max-height: 180px;
    overflow: hidden;
    border-radius: 8px;
    border: 1px solid #334155;
    background: #020617;
    display: flex;
    justify-content: center;
  }

  .preview-img {
    max-height: 180px;
    object-fit: contain;
  }

  .checkbox-inline {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.82rem;
    color: #e2e8f0;
    cursor: pointer;
  }

  .editor-actions {
    display: flex;
    gap: 8px;
  }

  .handout-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .view-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
    border-bottom: 1px solid #1e293b;
    padding-bottom: 10px;
  }

  .folder-pill {
    font-size: 0.7rem;
    background: #1e293b;
    color: #93c5fd;
    padding: 2px 8px;
    border-radius: 999px;
  }

  .view-header h3 {
    margin: 6px 0 0;
    font-size: 1.2rem;
    color: #f8fafc;
  }

  .view-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .view-image-box {
    background: #020617;
    border: 1px solid #334155;
    border-radius: 10px;
    padding: 8px;
    display: flex;
    justify-content: center;
  }

  .view-image-box img {
    max-width: 100%;
    max-height: 360px;
    object-fit: contain;
    border-radius: 6px;
  }

  .view-content p {
    margin: 0;
    white-space: pre-wrap;
    line-height: 1.58;
    font-size: 0.9rem;
    color: #e2e8f0;
  }

  .muted,
  .empty-hint,
  .empty-state {
    color: #64748b;
    font-size: 0.84rem;
  }
  .img-url-error {
    margin: 0;
    font-size: 0.78rem;
    color: #f87171;
  }

  @media (max-width: 720px) {
    .journal-body {
      grid-template-columns: 1fr;
      grid-template-rows: 220px 1fr;
    }
    .journal-sidebar {
      border-right: none;
      border-bottom: 1px solid #1e293b;
    }
  }
</style>
