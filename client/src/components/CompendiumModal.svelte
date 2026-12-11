<script lang="ts">
  import { onMount } from 'svelte';
  import { buildAuthHeaders, readApiErrorMessage } from '../lib/campaignSession';
  import { convertFiveEToolsJson, isFiveEToolsPayload } from '../lib/fiveEToolsImport';
  import type { CompendiumEntry, ManualInfo } from '../lib/protocol';
  import { getApiBase } from '../lib/ws';

  interface Props {
    isGm: boolean;
    sessionToken?: string | null;
    onAuthError?: (status: number, message?: string) => void;
    onClose: () => void;
    onCompendiumChanged: () => void;
    onSendToChat?: (title: string, text: string) => void;
  }

  let {
    isGm,
    sessionToken = null,
    onAuthError,
    onClose,
    onCompendiumChanged,
    onSendToChat,
  }: Props = $props();

  type TabId = 'manuals' | 'browse' | 'create';
  let tab = $state<TabId>('manuals');
  let manuals = $state<ManualInfo[]>([]);
  let entries = $state<CompendiumEntry[]>([]);
  let loading = $state(false);
  let statusMsg = $state<string | null>(null);

  // Filtro en Explorar
  let catFilter = $state<string>('all');
  let search = $state('');
  let selectedEntry = $state<CompendiumEntry | null>(null);

  // Importador JSON
  let importJsonText = $state('');
  let jsonFileEl = $state<HTMLInputElement | null>(null);

  // Crear entrada rápida
  let newCategory = $state<'feat' | 'subclass' | 'spell' | 'race' | 'item' | 'condition' | 'rule' | 'background'>('feat');
  let newName = $state('');
  let newDescription = $state('');
  let newClassId = $state('fighter');
  let newSpellLevel = $state(1);
  let newSpellConc = $state(false);
  let newSpellDamage = $state('');
  let newDarkvision = $state(60);
  let newHpPerLevel = $state(0);
  let newInitBonus = $state(0);
  let newResourceName = $state('');
  let newResourceMax = $state(0);

  const sampleManualJson = `{
  "title": "Guía de Xanathar (Ejemplo)",
  "version": "1.0",
  "author": "Homebrew",
  "description": "Paquete de ejemplo con dote, subclase y conjuro",
  "entries": [
    {
      "category": "feat",
      "name": "Iniciado en la Magia",
      "data": { "description": "Aprendes 2 trucos y 1 conjuro de nivel 1." },
      "mechanics": { "resource": { "name": "Conjuro Iniciado", "max": 1, "reset_on": "long" } }
    },
    {
      "category": "subclass",
      "name": "Caballero Arcano",
      "data": { "class_id": "fighter", "description": "Guerrero que combina acero y magia de evocación/abjuración." },
      "mechanics": { "caster_type": "third" }
    }
  ]
}`;

  const categoryLabels: Record<string, string> = {
    race: 'Raza',
    subclass: 'Subclase',
    feat: 'Dote',
    spell: 'Conjuro',
    class: 'Clase',
    background: 'Trasfondo',
    item: 'Objeto',
    condition: 'Condición',
    rule: 'Regla / Acción',
  };

  const filteredEntries = $derived(
    entries.filter((e) => {
      if (catFilter !== 'all' && e.category !== catFilter) return false;
      if (search.trim()) {
        const q = search.trim().toLowerCase();
        return (
          e.name.toLowerCase().includes(q) ||
          e.data_json.toLowerCase().includes(q) ||
          e.mechanics_json.toLowerCase().includes(q)
        );
      }
      return true;
    })
  );

  async function refresh() {
    loading = true;
    try {
      const [mRes, cRes] = await Promise.all([
        fetch(`${getApiBase()}/api/manuals`),
        fetch(`${getApiBase()}/api/compendium`),
      ]);
      if (mRes.ok) manuals = (await mRes.json()) as ManualInfo[];
      if (cRes.ok) entries = (await cRes.json()) as CompendiumEntry[];
    } finally {
      loading = false;
    }
  }

  async function handleCompendiumResponse(res: Response, fallback: string): Promise<boolean> {
    if (res.ok) return true;
    const msg = await readApiErrorMessage(res, fallback);
    statusMsg = `❌ ${msg}`;
    if (res.status === 401 || res.status === 403) {
      onAuthError?.(res.status, msg);
    }
    return false;
  }

  async function toggleManual(m: ManualInfo) {
    const res = await fetch(`${getApiBase()}/api/manuals/${encodeURIComponent(m.id)}/toggle`, {
      method: 'POST',
      headers: buildAuthHeaders(sessionToken, { 'Content-Type': 'application/json' }),
      body: JSON.stringify({ enabled: !m.enabled }),
    });
    if (!(await handleCompendiumResponse(res, 'No se pudo cambiar el estado del manual'))) return;
    await refresh();
    onCompendiumChanged();
  }

  async function deleteManual(id: string) {
    const res = await fetch(`${getApiBase()}/api/manuals/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: buildAuthHeaders(sessionToken),
    });
    if (!(await handleCompendiumResponse(res, 'No se pudo eliminar el manual'))) return;
    await refresh();
    onCompendiumChanged();
  }

  async function handleImportJson() {
    if (!importJsonText.trim()) return;
    statusMsg = null;
    try {
      const parsed: unknown = JSON.parse(importJsonText);
      const is5eTools = isFiveEToolsPayload(parsed);
      const payload = is5eTools ? convertFiveEToolsJson(parsed) : parsed;

      const res = await fetch(`${getApiBase()}/api/manuals/import`, {
        method: 'POST',
        headers: buildAuthHeaders(sessionToken, { 'Content-Type': 'application/json' }),
        body: JSON.stringify(payload),
      });
      if (!(await handleCompendiumResponse(res, 'Error importando manual JSON'))) return;
      importJsonText = '';
      if (is5eTools && typeof payload === 'object' && payload !== null && 'entries' in payload && 'monsters' in payload) {
        const p = payload as { entries: unknown[]; monsters: unknown[] };
        statusMsg = `✅ Formato 5e.tools convertido e importado: ${p.entries.length} entradas de compendio y ${p.monsters.length} criaturas al Bestiario.`;
      } else {
        statusMsg = '✅ Manual importado y activado correctamente.';
      }
      await refresh();
      onCompendiumChanged();
    } catch (err) {
      statusMsg = err instanceof Error ? `❌ ${err.message}` : '❌ JSON inválido';
    }
  }

  function handleJsonFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        importJsonText = reader.result;
      }
    };
    reader.readAsText(file);
    input.value = '';
  }

  async function handleCreateEntry() {
    if (!newName.trim()) return;
    const data: Record<string, unknown> = { description: newDescription.trim() };
    const mechanics: Record<string, unknown> = {};

    if (newCategory === 'subclass') {
      data.class_id = newClassId;
    } else if (newCategory === 'spell') {
      data.level = Number(newSpellLevel) || 0;
      data.concentration = newSpellConc;
      data.damage_formula = newSpellDamage.trim();
      if (newSpellConc) mechanics.concentration = true;
    } else if (newCategory === 'race') {
      data.traits = newDescription.trim();
      data.speed = 30;
      mechanics.darkvision_ft = Number(newDarkvision) || 0;
    }

    if (newHpPerLevel > 0) mechanics.hp_per_level = Number(newHpPerLevel);
    if (newInitBonus > 0) mechanics.initiative_bonus = Number(newInitBonus);
    if (newResourceName.trim() && newResourceMax > 0) {
      mechanics.resource = {
        name: newResourceName.trim(),
        max: Number(newResourceMax),
        reset_on: 'long',
      };
    }

    const res = await fetch(`${getApiBase()}/api/compendium`, {
      method: 'POST',
      headers: buildAuthHeaders(sessionToken, { 'Content-Type': 'application/json' }),
      body: JSON.stringify({
        id: '',
        manual_id: 'custom-homebrew',
        category: newCategory,
        name: newName.trim(),
        data_json: JSON.stringify(data),
        mechanics_json: JSON.stringify(mechanics),
      }),
    });
    if (!(await handleCompendiumResponse(res, 'No se pudo guardar la entrada'))) return;

    newName = '';
    newDescription = '';
    newSpellDamage = '';
    newHpPerLevel = 0;
    newInitBonus = 0;
    newResourceName = '';
    newResourceMax = 0;
    statusMsg = '✅ Entrada agregada al Manual Personalizado.';
    await refresh();
    onCompendiumChanged();
    tab = 'browse';
  }

  async function deleteEntry(id: string) {
    const res = await fetch(`${getApiBase()}/api/compendium/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: buildAuthHeaders(sessionToken),
    });
    if (!(await handleCompendiumResponse(res, 'No se pudo eliminar la entrada'))) return;
    await refresh();
    onCompendiumChanged();
  }

  function parseDataObj(jsonStr: string): Record<string, unknown> {
    try {
      return JSON.parse(jsonStr) as Record<string, unknown>;
    } catch {
      return {};
    }
  }

  function parseSummary(jsonStr: string): string {
    const obj = parseDataObj(jsonStr);
    return String(obj.description ?? obj.traits ?? '');
  }

  function formatEntryMeta(entry: CompendiumEntry): string[] {
    const d = parseDataObj(entry.data_json);
    const badges: string[] = [];
    if (entry.category === 'spell') {
      const lvl = Number(d.level ?? 0);
      badges.push(lvl === 0 ? 'Truco' : `Nivel ${lvl}`);
      if (d.school) badges.push(String(d.school));
      if (d.casting_time) badges.push(String(d.casting_time));
      if (d.range) badges.push(String(d.range));
      if (d.concentration) badges.push('Concentración');
      if (d.damage_formula) badges.push(`🎲 ${String(d.damage_formula)}`);
      if (d.save_ability) badges.push(`Salv: ${String(d.save_ability)}`);
    } else if (entry.category === 'item') {
      if (d.type) badges.push(String(d.type));
      if (d.rarity) badges.push(String(d.rarity));
      if (d.attunement) badges.push('Sintonización');
      if (d.value_gp) badges.push(`${String(d.value_gp)} po`);
    } else if (entry.category === 'subclass' && d.class_id) {
      badges.push(`Clase: ${String(d.class_id)}`);
    } else if (entry.category === 'background' && Array.isArray(d.skills)) {
      badges.push(`Habilidades: ${(d.skills as string[]).join(', ')}`);
    }
    return badges;
  }

  onMount(() => {
    refresh();
  });
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="compendium-modal"
    role="dialog"
    aria-modal="true"
    aria-label="Gestor de Manuales y Compendio"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-header">
      <div>
        <h2>📚 Manuales, Compendio y Motor de Mecánicas</h2>
        <p class="subtitle">
          Activá manuales, importá paquetes JSON de reglas/bestiario y alimentá el Creador de Personajes.
        </p>
      </div>
      <button type="button" class="close-btn" onclick={onClose}>✕</button>
    </header>

    <nav class="tabs">
      <button type="button" class:active={tab === 'manuals'} onclick={() => (tab = 'manuals')}>
        📘 Manuales ({manuals.length})
      </button>
      <button type="button" class:active={tab === 'browse'} onclick={() => (tab = 'browse')}>
        🔍 Explorar Compendio ({entries.length})
      </button>
      {#if isGm}
        <button type="button" class:active={tab === 'create'} onclick={() => (tab = 'create')}>
          + Nueva Entrada Homebrew
        </button>
      {/if}
    </nav>

    <div class="modal-body">
      {#if statusMsg}
        <div class="status-banner">{statusMsg}</div>
      {/if}

      {#if tab === 'manuals'}
        <div class="manuals-grid">
          <section class="panel">
            <h3>Manuales instalados</h3>
            <div class="manual-list">
              {#each manuals as m (m.id)}
                <div class="manual-card" class:disabled={!m.enabled}>
                  <div class="manual-info">
                    <div class="manual-title">
                      <strong>{m.title}</strong>
                      <span class="badge">v{m.version}</span>
                      {#if m.is_builtin}
                        <span class="badge builtin">Base</span>
                      {/if}
                    </div>
                    <span class="meta">{m.author || 'Comunidad'} · {m.entry_count} entradas</span>
                    {#if m.description}
                      <p class="desc">{m.description}</p>
                    {/if}
                  </div>
                  {#if isGm}
                    <div class="manual-actions">
                      <button type="button" onclick={() => toggleManual(m)}>
                        {m.enabled ? '✅ Activo' : '⏸️ Inactivo'}
                      </button>
                      {#if !m.is_builtin}
                        <button type="button" class="btn-danger" onclick={() => deleteManual(m.id)}>
                          🗑️
                        </button>
                      {/if}
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          </section>

          {#if isGm}
            <section class="panel">
              <h3>Importar Manual (.json / 5e.tools)</h3>
              <p class="hint">
                Acepta tanto <strong>JSON nativo del VTT</strong> como archivos JSON exportados/compatibles con <strong>5e.tools</strong> (<code>spell</code>, <code>monster</code>, <code>item</code>, <code>feat</code>, <code>race</code>, <code>background</code>, <code>condition</code>, <code>action</code>).
              </p>
              <div class="row-btns">
                <input
                  bind:this={jsonFileEl}
                  type="file"
                  accept=".json,application/json"
                  class="hidden-file"
                  onchange={handleJsonFile}
                />
                <button type="button" onclick={() => jsonFileEl?.click()}>📂 Elegir archivo JSON</button>
                <button type="button" onclick={() => (importJsonText = sampleManualJson)}>
                  📋 Cargar ejemplo
                </button>
              </div>
              <textarea
                rows="10"
                bind:value={importJsonText}
                placeholder="Pegá aquí el contenido JSON del manual..."
              ></textarea>
              <button
                type="button"
                class="btn-primary"
                disabled={loading || !importJsonText.trim()}
                onclick={handleImportJson}
              >
                ⬆️ Importar y Activar Manual
              </button>
            </section>
          {/if}
        </div>
      {:else if tab === 'browse'}
        <div class="browse-bar">
          <input type="text" bind:value={search} placeholder="Buscar conjuro, objeto, condición, regla, dote, subclase..." />
          <select bind:value={catFilter}>
            <option value="all">Todas las categorías ({entries.length})</option>
            <option value="spell">✨ Conjuros</option>
            <option value="item">🎒 Objetos Mágicos</option>
            <option value="condition">⚠️ Condiciones</option>
            <option value="rule">⚔️ Reglas y Acciones</option>
            <option value="feat">🏆 Dotes</option>
            <option value="subclass">🛡️ Subclases</option>
            <option value="background">📜 Trasfondos</option>
            <option value="race">🧝 Razas</option>
          </select>
        </div>

        {#if selectedEntry}
          <div class="entry-detail-box">
            <div class="detail-head">
              <div>
                <span class="cat-pill">{categoryLabels[selectedEntry.category] ?? selectedEntry.category}</span>
                <h3>{selectedEntry.name}</h3>
              </div>
              <div class="entry-top-actions">
                {#if onSendToChat}
                  <button
                    type="button"
                    class="mini-detail"
                    onclick={() =>
                      onSendToChat?.(
                        selectedEntry!.name,
                        parseSummary(selectedEntry!.data_json) || 'Entrada de compendio'
                      )}
                  >
                    📣 Enviar al Chat
                  </button>
                {/if}
                <button type="button" class="close-detail" onclick={() => (selectedEntry = null)}>
                  Cerrar detalle ✕
                </button>
              </div>
            </div>
            {#if formatEntryMeta(selectedEntry).length > 0}
              <div class="detail-badges">
                {#each formatEntryMeta(selectedEntry) as b}
                  <span class="meta-badge">{b}</span>
                {/each}
              </div>
            {/if}
            <p class="detail-desc">{parseSummary(selectedEntry.data_json) || 'Sin descripción.'}</p>
            {#if selectedEntry.mechanics_json && selectedEntry.mechanics_json !== '{}'}
              <code class="mech-pill">⚙️ Mecánica automática: {selectedEntry.mechanics_json}</code>
            {/if}
          </div>
        {/if}

        <div class="entries-grid">
          {#each filteredEntries as e (e.id)}
            {@const metaBadges = formatEntryMeta(e)}
            <div class="entry-card" class:selected={selectedEntry?.id === e.id}>
              <div class="entry-top">
                <span class="cat-pill">{categoryLabels[e.category] ?? e.category}</span>
                <div class="entry-top-actions">
                  {#if onSendToChat}
                    <button
                      type="button"
                      class="mini-detail"
                      onclick={() =>
                        onSendToChat?.(e.name, parseSummary(e.data_json) || 'Entrada de compendio')}
                      title="Publicar en el chat de la mesa"
                    >
                      📣
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="mini-detail"
                    onclick={() => (selectedEntry = selectedEntry?.id === e.id ? null : e)}
                  >
                    {selectedEntry?.id === e.id ? 'Ocultar' : 'Ver'}
                  </button>
                  {#if isGm && e.manual_id !== 'srd-5e-es'}
                    <button type="button" class="mini-del" onclick={() => deleteEntry(e.id)}>✕</button>
                  {/if}
                </div>
              </div>
              <strong>{e.name}</strong>
              {#if metaBadges.length > 0}
                <div class="card-badges">
                  {#each metaBadges.slice(0, 3) as b}
                    <span class="meta-badge">{b}</span>
                  {/each}
                </div>
              {/if}
              <p class="entry-desc">{parseSummary(e.data_json) || 'Sin descripción.'}</p>
              {#if e.mechanics_json && e.mechanics_json !== '{}'}
                <code class="mech-pill">⚙️ {e.mechanics_json}</code>
              {/if}
            </div>
          {/each}
        </div>
      {:else if tab === 'create' && isGm}
        <div class="create-form">
          <div class="form-row">
            <label>
              Categoría
              <select bind:value={newCategory}>
                <option value="feat">Dote (Feat)</option>
                <option value="subclass">Subclase</option>
                <option value="spell">Conjuro</option>
                <option value="item">Objeto Mágico / Equipo</option>
                <option value="condition">Condición</option>
                <option value="rule">Regla / Acción</option>
                <option value="background">Trasfondo</option>
                <option value="race">Raza</option>
              </select>
            </label>
            <label class="grow">
              Nombre
              <input type="text" bind:value={newName} placeholder="Ej: Golpe de Escudo, Elfo Oscuro..." />
            </label>
          </div>

          {#if newCategory === 'subclass'}
            <label>
              Clase vinculada
              <select bind:value={newClassId}>
                <option value="fighter">Guerrero</option>
                <option value="wizard">Mago</option>
                <option value="cleric">Clérigo</option>
                <option value="rogue">Pícaro</option>
                <option value="paladin">Paladín</option>
                <option value="barbarian">Bárbaro</option>
                <option value="ranger">Explorador</option>
                <option value="warlock">Brujo</option>
                <option value="bard">Bardo</option>
                <option value="sorcerer">Hechicero</option>
                <option value="druid">Druida</option>
                <option value="monk">Monje</option>
              </select>
            </label>
          {:else if newCategory === 'spell'}
            <div class="form-row">
              <label>
                Nivel (0=Truco)
                <input type="number" min="0" max="9" bind:value={newSpellLevel} />
              </label>
              <label>
                Daño / Curación (ej: 4d6)
                <input type="text" bind:value={newSpellDamage} />
              </label>
              <label class="check-inline">
                <input type="checkbox" bind:checked={newSpellConc} />
                <span>Concentración</span>
              </label>
            </div>
          {:else if newCategory === 'race'}
            <label>
              Visión en la oscuridad (ft)
              <input type="number" min="0" step="30" bind:value={newDarkvision} />
            </label>
          {/if}

          <label>
            Descripción / Rasgos
            <textarea rows="3" bind:value={newDescription}></textarea>
          </label>

          <div class="mech-box">
            <h4>⚙️ Mecánicas automáticas opcionales</h4>
            <div class="form-row">
              <label>
                +HP por nivel
                <input type="number" min="0" bind:value={newHpPerLevel} />
              </label>
              <label>
                +Iniciativa
                <input type="number" min="0" bind:value={newInitBonus} />
              </label>
              <label>
                Recurso automático (nombre)
                <input type="text" bind:value={newResourceName} placeholder="Ej: Puntos de Suerte" />
              </label>
              <label>
                Usos máx.
                <input type="number" min="0" bind:value={newResourceMax} />
              </label>
            </div>
          </div>

          <button type="button" class="btn-primary" onclick={handleCreateEntry}>
            💾 Guardar en Compendio
          </button>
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

  .compendium-modal {
    width: min(1020px, 100%);
    height: min(720px, 90vh);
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
    border-bottom: 1px solid #1e293b;
    background: #0b1120;
  }

  .tabs button {
    background: transparent;
    border: 1px solid transparent;
    border-bottom: none;
    color: #94a3b8;
    padding: 7px 12px;
    border-radius: 8px 8px 0 0;
    cursor: pointer;
    font-size: 0.82rem;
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
    gap: 12px;
  }

  .status-banner {
    background: #172554;
    border: 1px solid #38bdf8;
    border-radius: 8px;
    padding: 8px 12px;
    font-size: 0.82rem;
  }

  .manuals-grid {
    display: grid;
    grid-template-columns: 1.1fr 1fr;
    gap: 14px;
  }

  .panel {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .panel h3 {
    margin: 0;
    font-size: 0.92rem;
  }

  .manual-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .manual-card {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    background: #0f172a;
    border: 1px solid #1e293b;
    border-radius: 8px;
    padding: 10px;
  }

  .manual-card.disabled {
    opacity: 0.6;
  }

  .manual-title {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .badge {
    font-size: 0.68rem;
    padding: 1px 6px;
    border-radius: 999px;
    background: #1e293b;
    color: #93c5fd;
  }

  .badge.builtin {
    background: #14532d;
    color: #86efac;
  }

  .meta {
    font-size: 0.72rem;
    color: #94a3b8;
  }

  .desc,
  .hint {
    margin: 4px 0 0;
    font-size: 0.76rem;
    color: #cbd5e1;
  }

  .manual-actions {
    display: flex;
    gap: 6px;
    flex-shrink: 0;
  }

  .row-btns {
    display: flex;
    gap: 8px;
  }

  .hidden-file {
    display: none;
  }

  input,
  select,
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

  .btn-danger {
    background: #7f1d1d;
    border-color: #ef4444;
  }

  .browse-bar {
    display: flex;
    gap: 8px;
  }

  .browse-bar input {
    flex: 1;
  }

  .entries-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 10px;
  }

  .entry-card {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 9px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .entry-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .cat-pill {
    font-size: 0.68rem;
    background: #1e293b;
    color: #38bdf8;
    padding: 2px 7px;
    border-radius: 999px;
  }

  .mini-del {
    padding: 1px 6px;
    font-size: 0.7rem;
  }

  .entry-desc {
    margin: 0;
    font-size: 0.76rem;
    color: #cbd5e1;
    line-height: 1.4;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .entry-card.selected {
    border-color: #3b82f6;
    background: #172554;
  }

  .entry-top-actions {
    display: flex;
    align-items: center;
    gap: 0.3rem;
  }

  .mini-detail {
    background: #1e293b;
    border: 1px solid #334155;
    color: #93c5fd;
    border-radius: 5px;
    padding: 0.15rem 0.45rem;
    font-size: 0.7rem;
    cursor: pointer;
  }

  .card-badges,
  .detail-badges {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }

  .meta-badge {
    font-size: 0.67rem;
    background: #1e293b;
    color: #cbd5e1;
    border: 1px solid #334155;
    padding: 0.1rem 0.4rem;
    border-radius: 999px;
  }

  .entry-detail-box {
    background: #0b1120;
    border: 1px solid #3b82f6;
    border-radius: 10px;
    padding: 0.9rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
    margin-bottom: 0.9rem;
  }

  .detail-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 0.75rem;
  }
  .detail-head h3 {
    margin: 0.25rem 0 0;
    font-size: 1.05rem;
    color: #f8fafc;
  }
  .close-detail {
    background: #1e293b;
    border: 1px solid #334155;
    color: #cbd5e1;
    border-radius: 6px;
    padding: 0.25rem 0.6rem;
    font-size: 0.75rem;
    cursor: pointer;
  }
  .detail-desc {
    margin: 0;
    white-space: pre-wrap;
    font-size: 0.84rem;
    color: #e2e8f0;
    line-height: 1.5;
  }

  .mech-pill {
    font-size: 0.68rem;
    background: #0f172a;
    color: #fde68a;
    padding: 4px 6px;
    border-radius: 6px;
    word-break: break-all;
  }

  .create-form {
    display: flex;
    flex-direction: column;
    gap: 12px;
    max-width: 720px;
  }

  .form-row {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }

  .create-form label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 0.76rem;
    color: #94a3b8;
    flex: 1;
  }

  .grow {
    flex: 2 !important;
  }

  .check-inline {
    flex-direction: row !important;
    align-items: center;
    gap: 6px !important;
    color: #e2e8f0 !important;
  }

  .mech-box {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 9px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .mech-box h4 {
    margin: 0;
    font-size: 0.82rem;
    color: #fbbf24;
  }

  @media (max-width: 760px) {
    .manuals-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
