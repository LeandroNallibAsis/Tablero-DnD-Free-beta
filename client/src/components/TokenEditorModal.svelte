<script lang="ts">
  import { onMount } from 'svelte';
  import {
    LAYER_MENU_ORDER,
    type AssetFolder,
    type RoomUser,
    type Token,
    type TokenLayer,
  } from '../lib/protocol';
  import { getApiBase } from '../lib/ws';

  interface Props {
    token: Token;
    isGm: boolean;
    gridSize: number;
    roomUsers: RoomUser[];
    onClose: () => void;
    onSave: (fields: Record<string, unknown>) => void;
    onOpenMiniaturesGallery?: () => void;
  }

  let {
    token,
    isGm,
    gridSize,
    roomUsers,
    onClose,
    onSave,
    onOpenMiniaturesGallery,
  }: Props = $props();

  let openSec = $state<Record<string, boolean>>({
    essential: true,
    appearance: true,
    vision: false,
    lighting: false,
    visibility: false,
    library: false,
  });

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
  let fileInputEl = $state<HTMLInputElement | null>(null);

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
      const res = await fetch(`${getApiBase()}/api/asset-folders`);
      if (res.ok) folders = (await res.json()) as AssetFolder[];
    } catch {
      // ignorar si no hay carpetas personalizadas
    }
  });

  function toggleSec(key: string) {
    openSec = { ...openSec, [key]: !openSec[key] };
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
          avatar = canvas.toDataURL('image/webp', 0.85);
        }
      };
      img.src = reader.result;
    };
    reader.readAsDataURL(file);
    input.value = '';
  }

  function applySave() {
    const gs = Math.max(20, gridSize || 50);
    onSave({
      label: label.trim() || token.label,
      color,
      size: Math.max(1, Math.min(6, Number(size) || 1)),
      avatar,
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
    if (!avatar) {
      libSavedMsg = 'Añade primero una imagen/avatar para guardar en la biblioteca.';
      return;
    }
    const tags = libTags
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);
    await fetch(`${getApiBase()}/api/assets`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        id: '',
        name: label.trim() || token.label,
        category: 'token',
        url: avatar,
        folder: libFolder || 'General',
        visibility: libVisibility,
        tags,
        created_at: 0,
      }),
    });
    libSavedMsg = '✓ Token guardado en la Biblioteca.';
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
      <h3>⚙️ Configuración avanzada de {token.label}</h3>
      <button type="button" class="close-btn" onclick={onClose}>✕</button>
    </header>

    <div class="modal-body">
      <!-- 1. Lo esencial -->
      <section class="acc-section">
        <button type="button" class="acc-head" onclick={() => toggleSec('essential')}>
          <span>1. Lo esencial</span>
          <span>{openSec.essential ? '▾' : '▸'}</span>
        </button>
        {#if openSec.essential}
          <div class="acc-body grid2">
            <label class="field">
              <span>Nombre</span>
              <input type="text" bind:value={label} />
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
            <label class="field">
              <span>Tamaño en cuadrícula</span>
              <select bind:value={size}>
                <option value={1}>1×1 (Mediano / Pequeño)</option>
                <option value={2}>2×2 (Grande)</option>
                <option value={3}>3×3 (Enorme)</option>
                <option value={4}>4×4 (Gargantuesco)</option>
              </select>
            </label>
            <label class="field">
              <span>Color base</span>
              <input type="color" class="color-box" bind:value={color} />
            </label>
            <div class="field span2">
              <span class="field-lbl">Avatar / URL de imagen</span>
              <div class="row">
                {#if avatar}
                  <img src={avatar} alt="Avatar" class="mini-preview" />
                {/if}
                <input
                  type="text"
                  placeholder="URL de imagen o dataURL..."
                  value={avatar ?? ''}
                  oninput={(e) => (avatar = (e.currentTarget as HTMLInputElement).value || null)}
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
                  <button type="button" onclick={() => (avatar = null)}>Quitar</button>
                {/if}
              </div>
            </div>
            <label class="check-row span2">
              <input type="checkbox" bind:checked={hideName} />
              <span>Ocultar nombre a los jugadores</span>
            </label>
          </div>
        {/if}
      </section>

      <!-- 2. Aspecto -->
      <section class="acc-section">
        <button type="button" class="acc-head" onclick={() => toggleSec('appearance')}>
          <span>2. Aspecto 2D y Miniatura 3D</span>
          <span>{openSec.appearance ? '▾' : '▸'}</span>
        </button>
        {#if openSec.appearance}
          <div class="acc-body grid2">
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
              <span class="field-lbl">Modelo 3D asignado: <strong>{modelId ?? 'Ninguno'}</strong></span>
              <div class="row">
                {#if onOpenMiniaturesGallery}
                  <button
                    type="button"
                    class="btn-accent"
                    onclick={() => {
                      onClose();
                      onOpenMiniaturesGallery();
                    }}
                  >
                    🧙 Elegir miniatura 3D de la Galería
                  </button>
                {/if}
                {#if modelId}
                  <button type="button" onclick={() => (modelId = null)}>Quitar modelo 3D</button>
                {/if}
              </div>
            </div>
          </div>
        {/if}
      </section>

      <!-- 3. Visión y niebla -->
      <section class="acc-section">
        <button type="button" class="acc-head" onclick={() => toggleSec('vision')}>
          <span>3. Visión y Niebla</span>
          <span>{openSec.vision ? '▾' : '▸'}</span>
        </button>
        {#if openSec.vision}
          <div class="acc-body grid3">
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
              <input type="number" step="15" bind:value={rotation} />
            </label>
          </div>
        {/if}
      </section>

      <!-- 4. Iluminación -->
      <section class="acc-section">
        <button type="button" class="acc-head" onclick={() => toggleSec('lighting')}>
          <span>4. Iluminación y Aura</span>
          <span>{openSec.lighting ? '▾' : '▸'}</span>
        </button>
        {#if openSec.lighting}
          <div class="acc-body grid2">
            <label class="field">
              <span>Luz propia (ft, 0 = apagada)</span>
              <input type="number" min="0" step="5" bind:value={lightFt} />
            </label>
            <label class="field">
              <span>Color de luz emitida</span>
              <input type="color" class="color-box" bind:value={lightColor} />
            </label>
            <label class="field">
              <span>Radio de aura (ft)</span>
              <input type="number" min="0" step="5" bind:value={auraFt} />
            </label>
            <label class="field">
              <span>Color de aura</span>
              <input type="color" class="color-box" bind:value={auraColor} />
            </label>
          </div>
        {/if}
      </section>

      <!-- 5. Visibilidad y movimiento -->
      <section class="acc-section">
        <button type="button" class="acc-head" onclick={() => toggleSec('visibility')}>
          <span>5. Visibilidad y Permisos</span>
          <span>{openSec.visibility ? '▾' : '▸'}</span>
        </button>
        {#if openSec.visibility}
          <div class="acc-body grid2">
            <label class="field">
              <span>Capa del tablero</span>
              <select bind:value={layer} disabled={!isGm}>
                {#each LAYER_MENU_ORDER as l (l.id)}
                  <option value={l.id}>{l.icon} {l.label}</option>
                {/each}
              </select>
            </label>
            <label class="field">
              <span>Propietario</span>
              <select bind:value={owner} disabled={!isGm}>
                <option value="">Todos (libre)</option>
                <option value="__GM__">Solo DM</option>
                {#each roomUsers.filter((u) => !u.is_gm) as u (u.user_id)}
                  <option value={u.user_name}>{u.user_name}</option>
                {/each}
              </select>
            </label>
          </div>
        {/if}
      </section>

      <!-- 6. Biblioteca -->
      <section class="acc-section">
        <button type="button" class="acc-head" onclick={() => toggleSec('library')}>
          <span>6. Guardar en Biblioteca</span>
          <span>{openSec.library ? '▾' : '▸'}</span>
        </button>
        {#if openSec.library}
          <div class="acc-body grid2">
            <label class="field">
              <span>Carpeta</span>
              <select bind:value={libFolder}>
                <option value="General">General</option>
                {#each folders as f (f.id)}
                  <option value={f.name}>{f.name}</option>
                {/each}
              </select>
            </label>
            <label class="field">
              <span>Visibilidad</span>
              <select bind:value={libVisibility}>
                <option value="private">🔒 Privada</option>
                <option value="public">🌐 Pública</option>
              </select>
            </label>
            <label class="field span2">
              <span>Etiquetas (separadas por coma)</span>
              <input type="text" placeholder="héroe, pnj, guerrero" bind:value={libTags} />
            </label>
            <div class="span2 row">
              <button type="button" class="btn-accent" onclick={saveToLibrary}>
                💾 Guardar retrato en Biblioteca
              </button>
              {#if libSavedMsg}
                <small class="saved-msg">{libSavedMsg}</small>
              {/if}
            </div>
          </div>
        {/if}
      </section>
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
    width: min(640px, 100%);
    max-height: 90vh;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 12px;
    color: #f8fafc;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .modal-head,
  .modal-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.8rem 1rem;
    background: #1e293b;
    border-bottom: 1px solid #334155;
  }
  .modal-foot {
    border-bottom: none;
    border-top: 1px solid #334155;
    justify-content: flex-end;
    gap: 0.5rem;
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
    flex: 1;
    overflow-y: auto;
    padding: 0.85rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
  }
  .acc-section {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 9px;
    overflow: hidden;
  }
  .acc-head {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #131c31;
    border: none;
    color: #e2e8f0;
    padding: 0.55rem 0.8rem;
    font-size: 0.84rem;
    font-weight: 600;
    cursor: pointer;
    text-align: left;
  }
  .acc-body {
    padding: 0.75rem 0.8rem;
    gap: 0.65rem;
  }
  .grid2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .grid3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
  .span2 {
    grid-column: span 2;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.76rem;
    color: #cbd5e1;
  }
  .field-lbl {
    font-size: 0.76rem;
    color: #cbd5e1;
  }
  .field input,
  .field select {
    background: #020617;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #f8fafc;
    padding: 0.42rem 0.55rem;
    font-size: 0.8rem;
  }
  .color-box {
    height: 34px;
    padding: 2px;
    cursor: pointer;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .row input[type='text'] {
    flex: 1;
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
  }
  button {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 7px;
    padding: 0.42rem 0.7rem;
    font-size: 0.78rem;
    cursor: pointer;
  }
  .btn-primary {
    background: #2563eb;
    border-color: #3b82f6;
    color: #fff;
    font-weight: 600;
  }
  .btn-accent {
    background: #0284c7;
    border-color: #38bdf8;
    color: #fff;
  }
  .saved-msg {
    color: #4ade80;
    font-size: 0.75rem;
  }
  .hidden {
    display: none;
  }
</style>
