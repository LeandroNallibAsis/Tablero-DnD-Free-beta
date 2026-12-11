<script lang="ts">
  import { onMount } from 'svelte';
  import {
    buildAuthHeaders,
    loadRoomSessionToken,
    readApiErrorMessage,
  } from '../lib/campaignSession';
  import type {
    CampaignInfo,
    CreateCampaignResponse,
    ManualInfo,
    RoomUser,
  } from '../lib/protocol';
  import { getApiBase } from '../lib/ws';

  interface Props {
    currentCampaign: CampaignInfo;
    users: RoomUser[];
    isGm: boolean;
    sessionToken?: string | null;
    connected: boolean;
    onAuthError?: (status: number, message?: string) => void;
    onClose: () => void;
    onSelectCampaign: (roomId: string) => void;
    onCampaignCreated?: (created: CreateCampaignResponse) => void;
    onUpdateCampaign: (
      name: string,
      description: string,
      gmSecret?: string,
      privateNotes?: string,
      allowGuest?: boolean,
      disabledManuals?: string[]
    ) => void;
  }

  let {
    currentCampaign,
    users,
    isGm,
    sessionToken = null,
    connected,
    onAuthError,
    onClose,
    onSelectCampaign,
    onCampaignCreated,
    onUpdateCampaign,
  }: Props = $props();

  let campaigns = $state<CampaignInfo[]>([]);
  let loading = $state(false);
  let errorMsg = $state<string | null>(null);

  // Crear nueva campaña
  let newName = $state('');
  let newDesc = $state('');
  let newPin = $state('');

  // Editar campaña actual
  let editName = $state('');
  let editDesc = $state('');
  let editPin = $state('');
  let updatePin = $state(false);
  let editPrivateNotes = $state('');
  let editAllowGuest = $state(false);
  let editDisabledManuals = $state<string[]>([]);
  let manualsList = $state<ManualInfo[]>([]);

  $effect(() => {
    editName = currentCampaign.name;
    editDesc = currentCampaign.description;
    editPrivateNotes = currentCampaign.private_notes ?? '';
    editAllowGuest = Boolean(currentCampaign.allow_guest);
    editDisabledManuals = [...(currentCampaign.disabled_manuals ?? [])];
  });

  async function fetchManuals() {
    try {
      const res = await fetch(`${getApiBase()}/api/manuals`);
      if (res.ok) manualsList = (await res.json()) as ManualInfo[];
    } catch {
      // ignore
    }
  }

  function toggleCampaignManual(manualId: string) {
    if (editDisabledManuals.includes(manualId)) {
      editDisabledManuals = editDisabledManuals.filter((id) => id !== manualId);
    } else {
      editDisabledManuals = [...editDisabledManuals, manualId];
    }
  }

  async function fetchCampaigns() {
    loading = true;
    errorMsg = null;
    try {
      const res = await fetch(`${getApiBase()}/api/campaigns`);
      if (!res.ok) throw new Error('No se pudo cargar la lista de campañas');
      campaigns = (await res.json()) as CampaignInfo[];
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : 'Error cargando campañas';
    } finally {
      loading = false;
    }
  }

  async function createCampaign() {
    if (!newName.trim()) return;
    loading = true;
    errorMsg = null;
    try {
      const res = await fetch(`${getApiBase()}/api/campaigns`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: newName.trim(),
          description: newDesc.trim(),
          gm_secret: newPin.trim(),
        }),
      });
      if (!res.ok) {
        const msg = await readApiErrorMessage(res, 'No se pudo crear la campaña');
        throw new Error(msg);
      }
      const created = (await res.json()) as CreateCampaignResponse;
      newName = '';
      newDesc = '';
      newPin = '';
      await fetchCampaigns();
      if (onCampaignCreated) {
        onCampaignCreated(created);
      } else {
        onSelectCampaign(created.id);
      }
      onClose();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : 'Error creando campaña';
    } finally {
      loading = false;
    }
  }

  async function deleteCampaign(id: string) {
    if (id === currentCampaign.id) return;
    loading = true;
    errorMsg = null;
    try {
      const targetToken = loadRoomSessionToken(id) ?? sessionToken;
      const res = await fetch(`${getApiBase()}/api/campaigns/${encodeURIComponent(id)}`, {
        method: 'DELETE',
        headers: buildAuthHeaders(targetToken),
      });
      if (!res.ok) {
        const msg = await readApiErrorMessage(
          res,
          res.status === 401 || res.status === 403
            ? 'Necesitas una sesión DM activa de esa campaña para eliminarla.'
            : 'No se pudo eliminar la campaña.'
        );
        errorMsg = msg;
        if (res.status === 403) {
          onAuthError?.(403, msg);
        }
        return;
      }
      await fetchCampaigns();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : 'Error eliminando campaña';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    fetchCampaigns();
    fetchManuals();
  });
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="campaigns-modal"
    role="dialog"
    aria-modal="true"
    aria-label="Gestor de Campañas"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-header">
      <div>
        <h2>🏰 Campañas y Jugadores en Mesa</h2>
        <p class="subtitle">
          Creá campañas aisladas con su propio PIN de DM, escenas y diario, o cambiá de mesa al instante.
        </p>
      </div>
      <button type="button" class="close-btn" onclick={onClose}>✕</button>
    </header>

    <div class="modal-grid">
      <section class="panel">
        <h3>Campaña actual: <span>{currentCampaign.name}</span></h3>
        <div class="code-box">
          <span>Código de invitación / Sala:</span>
          <code>{currentCampaign.id}</code>
        </div>

        <div class="users-box">
          <h4>Jugadores conectados ({users.length})</h4>
          {#if users.length === 0}
            <p class="muted">Sin información de usuarios todavía.</p>
          {:else}
            <ul>
              {#each users as u (u.user_id)}
                <li>
                  <span>{u.is_gm ? '👑' : '🛡️'} {u.user_name}</span>
                  <span class="role-tag" class:gm={u.is_gm}>{u.is_gm ? 'DM' : 'Jugador'}</span>
                </li>
              {/each}
            </ul>
          {/if}
        </div>

        {#if isGm && connected}
          <div class="edit-box">
            <h4>Configuración de esta campaña</h4>
            <label>
              Nombre
              <input type="text" bind:value={editName} />
            </label>
            <label>
              Descripción
              <textarea rows="2" bind:value={editDesc}></textarea>
            </label>
            <label>
              🗒️ Notas privadas (solo DM)
              <textarea rows="2" bind:value={editPrivateNotes} placeholder="Secretos, tramas, pistas ocultas..."></textarea>
            </label>
            <label class="check-row">
              <input type="checkbox" bind:checked={editAllowGuest} />
              <span>👁️ Permitir acceso invitado (solo lectura)</span>
            </label>
            {#if manualsList.length > 0}
              <div class="manuals-filter">
                <span>📘 Libros de reglas activos en campaña</span>
                <div class="manuals-checks">
                  {#each manualsList as m (m.id)}
                    <label class="check-row">
                      <input
                        type="checkbox"
                        checked={!editDisabledManuals.includes(m.id)}
                        onchange={() => toggleCampaignManual(m.id)}
                      />
                      <span>{m.title} ({m.entry_count})</span>
                    </label>
                  {/each}
                </div>
              </div>
            {/if}
            <label class="check-row">
              <input type="checkbox" bind:checked={updatePin} />
              <span>Cambiar PIN de DM (actual: {currentCampaign.has_gm_pin ? '🔒 Protegido' : '🔓 Abierto'})</span>
            </label>
            {#if updatePin}
              <input
                type="password"
                bind:value={editPin}
                placeholder="Nuevo PIN (vacío = sin PIN)"
              />
            {/if}
            <button
              type="button"
              class="btn-primary"
              onclick={() =>
                onUpdateCampaign(
                  editName.trim() || currentCampaign.id,
                  editDesc,
                  updatePin ? editPin : undefined,
                  editPrivateNotes,
                  editAllowGuest,
                  editDisabledManuals
                )
              }
            >
              💾 Guardar campaña
            </button>
          </div>
        {/if}
      </section>

      <section class="panel">
        <div class="panel-top">
          <h3>Todas las Campañas ({campaigns.length})</h3>
          <button type="button" onclick={fetchCampaigns} disabled={loading}>🔄</button>
        </div>

        {#if errorMsg}
          <p class="err">{errorMsg}</p>
        {/if}

        <div class="campaign-list">
          {#each campaigns as c (c.id)}
            <div class="camp-card" class:active={c.id === currentCampaign.id}>
              <div class="camp-info">
                <div class="camp-title-row">
                  <strong>{c.name}</strong>
                  {#if c.has_gm_pin}
                    <span class="pin-tag" title="Requiere PIN para entrar como DM">🔒 PIN</span>
                  {/if}
                </div>
                <span class="camp-meta">Sala: {c.id} · {c.scene_count} escena(s)</span>
                {#if c.description}
                  <p class="camp-desc">{c.description}</p>
                {/if}
              </div>
              <div class="camp-actions">
                {#if c.id === currentCampaign.id}
                  <span class="active-badge">Activa</span>
                {:else}
                  <button
                    type="button"
                    class="btn-enter"
                    onclick={() => {
                      onSelectCampaign(c.id);
                      onClose();
                    }}
                  >
                    Entrar
                  </button>
                  <button
                    type="button"
                    class="btn-del"
                    title="Eliminar campaña"
                    onclick={() => deleteCampaign(c.id)}
                  >
                    🗑️
                  </button>
                {/if}
              </div>
            </div>
          {/each}
        </div>

        <div class="create-box">
          <h4>+ Nueva Campaña</h4>
          <input type="text" bind:value={newName} placeholder="Nombre (ej: La Maldición de Strahd)" />
          <input type="text" bind:value={newDesc} placeholder="Descripción breve (opcional)" />
          <input type="password" bind:value={newPin} placeholder="PIN secreto de DM (opcional)" />
          <button
            type="button"
            class="btn-primary"
            disabled={loading || !newName.trim()}
            onclick={createCampaign}
          >
            ✨ Crear y entrar
          </button>
        </div>
      </section>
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

  .campaigns-modal {
    width: min(940px, 100%);
    max-height: 88vh;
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

  .modal-grid {
    display: grid;
    grid-template-columns: 1fr 1.2fr;
    gap: 16px;
    padding: 16px;
    overflow-y: auto;
  }

  .panel {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .panel h3,
  .panel h4 {
    margin: 0;
    font-size: 0.9rem;
  }

  .panel h3 span {
    color: #38bdf8;
  }

  .panel-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .code-box {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 8px 10px;
    font-size: 0.78rem;
  }

  .code-box code {
    color: #4ade80;
    font-weight: 700;
  }

  .users-box ul {
    list-style: none;
    padding: 0;
    margin: 6px 0 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .users-box li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #0f172a;
    border: 1px solid #1e293b;
    padding: 6px 8px;
    border-radius: 6px;
    font-size: 0.8rem;
  }

  .role-tag {
    font-size: 0.68rem;
    padding: 2px 7px;
    border-radius: 999px;
    background: #1e293b;
    color: #94a3b8;
  }

  .role-tag.gm {
    background: #422006;
    color: #fbbf24;
  }

  .edit-box,
  .create-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    border-top: 1px solid #1e293b;
    padding-top: 10px;
  }

  .edit-box label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 0.75rem;
    color: #94a3b8;
  }

  .check-row {
    flex-direction: row !important;
    align-items: center;
    gap: 6px !important;
    color: #cbd5e1 !important;
  }

  input[type='text'],
  input[type='password'],
  textarea {
    background: #0f172a;
    border: 1px solid #334155;
    color: #f8fafc;
    border-radius: 7px;
    padding: 7px 9px;
    font-size: 0.8rem;
    font-family: inherit;
  }

  button {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 7px;
    padding: 6px 10px;
    font-size: 0.78rem;
    cursor: pointer;
  }

  .btn-primary {
    background: #2563eb;
    border-color: #3b82f6;
    color: #fff;
    font-weight: 600;
  }

  .campaign-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: 240px;
    overflow-y: auto;
  }

  .camp-card {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    background: #0f172a;
    border: 1px solid #1e293b;
    border-radius: 8px;
    padding: 9px 10px;
  }

  .camp-card.active {
    border-color: #38bdf8;
    background: #172554;
  }

  .camp-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .camp-title-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .pin-tag {
    font-size: 0.65rem;
    background: #334155;
    padding: 1px 6px;
    border-radius: 999px;
  }

  .camp-meta {
    font-size: 0.72rem;
    color: #94a3b8;
  }

  .camp-desc {
    margin: 2px 0 0;
    font-size: 0.74rem;
    color: #cbd5e1;
  }

  .camp-actions {
    display: flex;
    gap: 6px;
    align-items: center;
    flex-shrink: 0;
  }

  .active-badge {
    font-size: 0.72rem;
    color: #4ade80;
    font-weight: 600;
  }

  .btn-enter {
    background: #0f766e;
    border-color: #14b8a6;
    color: #fff;
  }

  .btn-del {
    background: #7f1d1d;
    border-color: #ef4444;
  }

  .muted {
    font-size: 0.78rem;
    color: #64748b;
  }

  .err {
    color: #fca5a5;
    font-size: 0.78rem;
    margin: 0;
  }

  @media (max-width: 760px) {
    .modal-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
