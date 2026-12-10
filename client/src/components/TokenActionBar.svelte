<script lang="ts">
  import { SKILLS_5E, abilityMod, type AbilityKey } from '../lib/dnd5e';
  import { LAYER_MENU_ORDER, type SheetAction, type SpellEntry, type Token } from '../lib/protocol';
  import { sanitizeMediaUrl } from '../lib/security';

  interface Props {
    token: Token;
    connected: boolean;
    isGm?: boolean;
    gridSize?: number;
    hasMultiattack: boolean;
    availableConditions: string[];
    onAdjustHp: (delta: number) => void;
    onAddTempHp: (amount: number) => void;
    onOpenSheet: () => void;
    onRollFormula: (formula: string, contextLabel: string) => void;
    onRollInitiative: (dexMod: number) => void;
    onRollAction: (act: SheetAction) => void;
    onRollMultiattack: () => void;
    onCastSpell: (spell: SpellEntry, consumeSlot: boolean) => void;
    onToggleSpellSlot: (level: number, delta: number) => void;
    onRotate: (deg: number) => void;
    onSetVisionAngle: (angle: number) => void;
    onDuplicate: () => void;
    onUpdateAura: (radius: number, color?: string) => void;
    onUpdateTokenFields?: (fields: Record<string, unknown>) => void;
    onOpenTokenEditor?: () => void;
    onUploadAvatar: (file: File) => void;
    onDelete: () => void;
    onToggleCondition: (cond: string) => void;
    onAddTimedEffect: (name: string, rounds: number) => void;
    onRemoveTimedEffect: (effectId: string) => void;
  }

  let {
    token,
    connected,
    isGm = false,
    gridSize = 50,
    hasMultiattack,
    availableConditions,
    onAdjustHp,
    onAddTempHp,
    onOpenSheet,
    onRollFormula,
    onRollInitiative,
    onRollAction,
    onRollMultiattack,
    onCastSpell,
    onToggleSpellSlot,
    onRotate,
    onSetVisionAngle,
    onDuplicate,
    onUpdateAura,
    onUpdateTokenFields,
    onOpenTokenEditor,
    onUploadAvatar,
    onDelete,
    onToggleCondition,
    onAddTimedEffect,
    onRemoveTimedEffect,
  }: Props = $props();

  type HudPanel = 'none' | 'attacks' | 'spells' | 'abilities' | 'skills' | 'manage';

  let activePanel = $state<HudPanel>('none');
  let skillFilter = $state('');
  let newEffectName = $state('');
  let newEffectRounds = $state(3);
  let avatarInputEl = $state<HTMLInputElement | null>(null);

  const ABILITY_META: { key: AbilityKey; label: string; short: string }[] = [
    { key: 'STR', label: 'Fuerza', short: 'FUE' },
    { key: 'DEX', label: 'Destreza', short: 'DES' },
    { key: 'CON', label: 'Constitución', short: 'CON' },
    { key: 'INT', label: 'Inteligencia', short: 'INT' },
    { key: 'WIS', label: 'Sabiduría', short: 'SAB' },
    { key: 'CHA', label: 'Carisma', short: 'CAR' },
  ];

  const tokenId = $derived(token.id);
  let actionFolderFilter = $state('__all__');

  $effect(() => {
    void tokenId;
    skillFilter = '';
    actionFolderFilter = '__all__';
  });

  const sheet = $derived(token.sheet);
  const scores = $derived<Record<AbilityKey, number>>({
    STR: sheet?.str ?? 10,
    DEX: sheet?.dex ?? 10,
    CON: sheet?.con ?? 10,
    INT: sheet?.int ?? 10,
    WIS: sheet?.wis ?? 10,
    CHA: sheet?.cha ?? 10,
  });
  const prof = $derived(sheet?.proficiency ?? 2);
  const saveProfSet = $derived(
    new Set((sheet?.save_proficiencies ?? []).map((s) => s.toUpperCase()))
  );
  const skillProfMap = $derived<Record<string, number>>(sheet?.skill_proficiencies ?? {});

  const actions = $derived(sheet?.actions ?? []);
  const resources = $derived(sheet?.resources ?? []);
  const actionFolders = $derived.by(() => {
    const set = new Set<string>();
    for (const a of actions) {
      const f = (a.folder ?? '').trim();
      if (f) set.add(f);
    }
    return [...set];
  });
  const filteredActions = $derived(
    actionFolderFilter === '__all__'
      ? actions
      : actions.filter((a) => (a.folder ?? '').trim() === actionFolderFilter)
  );

  function adjustResourceQuick(resId: string, delta: number) {
    if (!sheet || !connected) return;
    const nextRes = (sheet.resources ?? []).map((r) =>
      r.id === resId
        ? { ...r, current: Math.max(0, Math.min(r.max, r.current + delta)) }
        : r
    );
    onUpdateTokenFields?.({ sheet: { ...sheet, resources: nextRes } });
  }
  const spells = $derived(
    [...(sheet?.spells ?? [])].sort((a, b) => a.level - b.level || a.name.localeCompare(b.name))
  );
  const spellSlots = $derived(
    [...(sheet?.spell_slots ?? [])].sort((a, b) => a.level - b.level)
  );
  const filteredSkills = $derived(
    SKILLS_5E.filter((sk) => {
      const q = skillFilter.trim().toLowerCase();
      if (!q) return true;
      return sk.name.toLowerCase().includes(q) || sk.ability.toLowerCase().includes(q);
    })
  );

  const hpPct = $derived(
    token.max_hp > 0 ? Math.max(0, Math.min(100, Math.round((token.hp / token.max_hp) * 100))) : 0
  );
  const isDefeated = $derived(token.hp <= 0);
  const totalStatesCount = $derived(
    (token.conditions?.length ?? 0) + (token.timed_effects?.length ?? 0)
  );
  const statesTooltip = $derived.by(() => {
    const parts: string[] = [...(token.conditions ?? [])];
    for (const eff of token.timed_effects ?? []) {
      parts.push(`${eff.name} (${eff.rounds_left}r)`);
    }
    return parts.join(' · ');
  });

  const spellMod = $derived.by(() => {
    const ab = (sheet?.spellcasting_ability ?? '').toUpperCase() as AbilityKey;
    if (ab && ab in scores) {
      return abilityMod(scores[ab]);
    }
    return Math.max(abilityMod(scores.INT), abilityMod(scores.WIS), abilityMod(scores.CHA));
  });
  const spellSaveDc = $derived(8 + prof + spellMod);
  const spellAtkBonus = $derived(prof + spellMod);

  function fmtMod(n: number): string {
    return n >= 0 ? `+${n}` : `${n}`;
  }

  function rollD20(mod: number, context: string) {
    if (!connected) return;
    const formula = mod >= 0 ? `1d20+${mod}` : `1d20${mod}`;
    onRollFormula(formula, `${token.label} · ${context}`);
  }

  function togglePanel(panel: Exclude<HudPanel, 'none'>) {
    activePanel = activePanel === panel ? 'none' : panel;
  }

  function handleAvatarChange(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) onUploadAvatar(file);
    input.value = '';
  }

  function submitTimedEffect(e: Event) {
    e.preventDefault();
    const name = newEffectName.trim();
    if (!name) return;
    onAddTimedEffect(name, Math.max(1, Number(newEffectRounds) || 1));
    newEffectName = '';
  }

  function abilityShort(ab: AbilityKey): string {
    return ABILITY_META.find((m) => m.key === ab)?.short ?? ab;
  }
</script>

<div class="token-action-wrapper">
  {#if activePanel !== 'none'}
    <div class="hud-drawer">
      <div class="drawer-head">
        <strong>
          {#if activePanel === 'attacks'}
            ⚔️ Ataques y Acciones ({actions.length})
          {:else if activePanel === 'spells'}
            ✨ Conjuros ({spells.length}) · CD {spellSaveDc} · Atq {fmtMod(spellAtkBonus)}
          {:else if activePanel === 'abilities'}
            🛡️ Características y Tiradas de Salvación
          {:else if activePanel === 'skills'}
            🎯 Habilidades (Bono Comp. {fmtMod(prof)})
          {:else}
            ⚙️ Gestión, Condiciones y Efectos de {token.label}
          {/if}
        </strong>
        <button
          type="button"
          class="drawer-close"
          aria-label="Cerrar panel"
          onclick={() => (activePanel = 'none')}
        >
          ✕
        </button>
      </div>

      {#if activePanel === 'attacks'}
        <div class="drawer-body">
          {#if resources.length > 0}
            <div class="resources-bar">
              {#each resources as res (res.id)}
                <div class="res-pill">
                  <span class="res-pill-name">{res.name}</span>
                  <button
                    type="button"
                    class="res-step"
                    disabled={!connected || res.current <= 0}
                    onclick={() => adjustResourceQuick(res.id, -1)}
                  >
                    −
                  </button>
                  <strong class="res-val">{res.current}/{res.max}</strong>
                  <button
                    type="button"
                    class="res-step"
                    disabled={!connected || res.current >= res.max}
                    onclick={() => adjustResourceQuick(res.id, 1)}
                  >
                    +
                  </button>
                </div>
              {/each}
            </div>
          {/if}

          {#if actionFolders.length > 0}
            <div class="folder-tabs">
              <button
                type="button"
                class="folder-tab"
                class:active={actionFolderFilter === '__all__'}
                onclick={() => (actionFolderFilter = '__all__')}
              >
                Todas ({actions.length})
              </button>
              {#each actionFolders as fld (fld)}
                <button
                  type="button"
                  class="folder-tab"
                  class:active={actionFolderFilter === fld}
                  onclick={() => (actionFolderFilter = fld)}
                >
                  📁 {fld}
                </button>
              {/each}
            </div>
          {/if}

          {#if hasMultiattack}
            <div class="drawer-banner">
              <button
                type="button"
                class="pill-btn multi"
                onclick={onRollMultiattack}
                disabled={!connected}
              >
                ⚡ Ejecutar Multiataque completo
              </button>
            </div>
          {/if}

          {#if filteredActions.length === 0}
            <div class="drawer-empty">
              <span>{actions.length === 0 ? 'Este token aún no tiene ataques cargados.' : 'No hay acciones en esta carpeta.'}</span>
              {#if actions.length === 0}
                <button type="button" class="pill-btn primary" onclick={onOpenSheet}>
                  Abrir Ficha para añadir
                </button>
              {/if}
            </div>
          {:else}
            <div class="action-grid">
              {#each filteredActions as act (act.id)}
                {@const atkFormula =
                  act.attack_bonus >= 0 ? `1d20+${act.attack_bonus}` : `1d20${act.attack_bonus}`}
                <div class="action-card" class:depleted={Boolean(act.recharge && act.recharged === false)}>
                  <div class="action-card-top">
                    <span class="action-name">{act.name}</span>
                    {#if act.recharge}
                      <span class="badge-recharge">
                        {act.recharged === false ? `Agotada (↻${act.recharge})` : `Recarga ${act.recharge}`}
                      </span>
                    {/if}
                  </div>
                  <div class="action-stats">
                    <span>Atq: <strong>{fmtMod(act.attack_bonus)}</strong></span>
                    {#if act.damage_formula.trim()}
                      <span>Daño: <strong>{act.damage_formula}</strong></span>
                    {/if}
                  </div>
                  <div class="action-btns">
                    <button
                      type="button"
                      class="pill-btn primary"
                      onclick={() => onRollAction(act)}
                      disabled={!connected}
                    >
                      {act.recharge && act.recharged === false ? '↻ Tirar Recarga (1d6)' : '⚔️ Tirar'}
                    </button>
                    <button
                      type="button"
                      class="pill-btn"
                      onclick={() => onRollFormula(atkFormula, `${token.label} · ${act.name} (Ataque)`)}
                      disabled={!connected}
                      title="Solo tirada de ataque"
                    >
                      1d20{fmtMod(act.attack_bonus)}
                    </button>
                    {#if act.damage_formula.trim()}
                      <button
                        type="button"
                        class="pill-btn"
                        onclick={() =>
                          onRollFormula(
                            act.damage_formula.trim(),
                            `${token.label} · ${act.name} (Daño)`
                          )}
                        disabled={!connected}
                        title="Solo tirada de daño"
                      >
                        💥 {act.damage_formula}
                      </button>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {:else if activePanel === 'spells'}
        <div class="drawer-body">
          {#if spellSlots.length > 0}
            <div class="slots-strip">
              <span class="slots-title">{sheet?.pact_magic ? 'Magia de Pacto:' : 'Espacios:'}</span>
              {#each spellSlots as slot (slot.level)}
                {@const avail = Math.max(0, slot.total - slot.used)}
                <div class="slot-pill" class:empty={avail === 0}>
                  <span>Nv {slot.level}</span>
                  <strong>{avail}/{slot.total}</strong>
                  <button
                    type="button"
                    onclick={() => onToggleSpellSlot(slot.level, 1)}
                    disabled={!connected || avail === 0}
                    title="Gastar 1 espacio"
                  >
                    −
                  </button>
                  <button
                    type="button"
                    onclick={() => onToggleSpellSlot(slot.level, -1)}
                    disabled={!connected || slot.used <= 0}
                    title="Recuperar 1 espacio"
                  >
                    +
                  </button>
                </div>
              {/each}
            </div>
          {/if}

          {#if spells.length === 0}
            <div class="drawer-empty">
              <span>Sin conjuros preparados en esta ficha.</span>
              <button type="button" class="pill-btn primary" onclick={onOpenSheet}>
                Abrir Ficha (Pestaña Conjuros)
              </button>
            </div>
          {:else}
            <div class="action-grid">
              {#each spells as sp (sp.id)}
                <div class="action-card spell-card">
                  <div class="action-card-top">
                    <span class="action-name">
                      {sp.name}
                      {#if sp.concentration}<span class="conc-tag" title="Requiere Concentración">C</span>{/if}
                    </span>
                    <span class="spell-lvl-tag">{sp.level === 0 ? 'Truco' : `Nv ${sp.level}`}</span>
                  </div>
                  <div class="action-stats">
                    {#if sp.school}<span>{sp.school}</span>{/if}
                    {#if sp.damage_formula}<span>🎲 {sp.damage_formula}</span>{/if}
                    {#if sp.save_ability}<span>Salv: {sp.save_ability} (CD {spellSaveDc})</span>{/if}
                  </div>
                  <div class="action-btns">
                    <button
                      type="button"
                      class="pill-btn spell"
                      onclick={() => onCastSpell(sp, sp.level > 0)}
                      disabled={!connected}
                    >
                      ✨ Lanzar {sp.level > 0 ? '(−1 espacio)' : ''}
                    </button>
                    {#if sp.level > 0}
                      <button
                        type="button"
                        class="pill-btn"
                        onclick={() => onCastSpell(sp, false)}
                        disabled={!connected}
                        title="Anunciar / tirar sin gastar ranura"
                      >
                        Sin gasto
                      </button>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {:else if activePanel === 'abilities'}
        <div class="drawer-body">
          <div class="drawer-banner between">
            <span class="sub-note">
              Clic en <strong>Prueba</strong> o <strong>Salvación</strong> para tirar 1d20 directamente al chat.
            </span>
            <button
              type="button"
              class="pill-btn primary"
              onclick={() => onRollInitiative(abilityMod(scores.DEX))}
              disabled={!connected}
            >
              ⚡ Tirar Iniciativa ({fmtMod(abilityMod(scores.DEX))})
            </button>
          </div>
          <div class="abilities-grid">
            {#each ABILITY_META as ab (ab.key)}
              {@const score = scores[ab.key]}
              {@const mod = abilityMod(score)}
              {@const isSaveProf = saveProfSet.has(ab.key)}
              {@const saveTotal = mod + (isSaveProf ? prof : 0)}
              <div class="ability-box" class:proficient={isSaveProf}>
                <div class="ab-head">
                  <span class="ab-name">{ab.short} · {ab.label}</span>
                  <span class="ab-score">{score}</span>
                </div>
                <div class="ab-mod">{fmtMod(mod)}</div>
                <div class="ab-actions">
                  <button
                    type="button"
                    class="pill-btn"
                    onclick={() => rollD20(mod, `Prueba de ${ab.label}`)}
                    disabled={!connected}
                  >
                    🎲 Prueba {fmtMod(mod)}
                  </button>
                  <button
                    type="button"
                    class="pill-btn"
                    class:prof-btn={isSaveProf}
                    onclick={() => rollD20(saveTotal, `Salvación ${ab.label}`)}
                    disabled={!connected}
                  >
                    {isSaveProf ? '★' : '○'} Salv {fmtMod(saveTotal)}
                  </button>
                </div>
              </div>
            {/each}
          </div>
        </div>
      {:else if activePanel === 'skills'}
        <div class="drawer-body">
          <div class="drawer-banner">
            <input
              type="text"
              class="skill-search"
              placeholder="Filtrar habilidad (ej. Sigilo, Percepción, DEX)..."
              bind:value={skillFilter}
            />
          </div>
          <div class="skills-grid">
            {#each filteredSkills as sk (sk.id)}
              {@const mult = skillProfMap[sk.id] ?? 0}
              {@const mod = abilityMod(scores[sk.ability]) + Math.floor(prof * mult)}
              <button
                type="button"
                class="skill-btn"
                class:prof={mult === 1}
                class:expert={mult === 2}
                onclick={() => rollD20(mod, sk.name)}
                disabled={!connected}
                title={`Tirar ${sk.name} (${sk.ability})`}
              >
                <span class="skill-dot">
                  {mult === 2 ? '◆' : mult === 1 ? '●' : '○'}
                </span>
                <span class="skill-name">{sk.name}</span>
                <span class="skill-ab">{abilityShort(sk.ability)}</span>
                <strong class="skill-mod">{fmtMod(mod)}</strong>
              </button>
            {/each}
          </div>
        </div>
      {:else if activePanel === 'manage'}
        <div class="drawer-body manage-grid">
          <div class="manage-row">
            <span class="manage-label">Controles tácticos</span>
            <div class="manage-controls">
              <button type="button" class="pill-btn" onclick={() => onRotate(-45)} title="Rotar -45° (Q)">
                ↺ -45°
              </button>
              <button type="button" class="pill-btn" onclick={() => onRotate(45)} title="Rotar +45° (E)">
                ↻ +45°
              </button>
              <select
                class="hud-select"
                value={token.vision_angle ?? 360}
                onchange={(e) => onSetVisionAngle(Number((e.currentTarget as HTMLSelectElement).value))}
                title="Ángulo del cono de visión"
              >
                <option value={360}>Visión 360°</option>
                <option value={180}>Cono 180°</option>
                <option value={120}>Cono 120°</option>
                <option value={90}>Cono 90°</option>
                <option value={60}>Cono 60°</option>
              </select>
              <select
                class="hud-select"
                value={token.aura_radius}
                onchange={(e) => onUpdateAura(Number((e.currentTarget as HTMLSelectElement).value))}
                title="Aura del token"
              >
                <option value={0}>Sin aura</option>
                <option value={2}>Aura 10ft</option>
                <option value={3}>Aura 15ft</option>
                <option value={6}>Aura 30ft</option>
              </select>
              {#if token.aura_radius > 0}
                <input
                  type="color"
                  class="hud-color-picker"
                  value={token.aura_color}
                  onchange={(e) =>
                    onUpdateAura(token.aura_radius, (e.currentTarget as HTMLInputElement).value)}
                  title="Color del aura"
                />
              {/if}
              <button type="button" class="pill-btn" onclick={onDuplicate}>📋 Duplicar</button>
              <input
                type="file"
                accept="image/*"
                class="hidden-file"
                bind:this={avatarInputEl}
                onchange={handleAvatarChange}
              />
              <button type="button" class="pill-btn" onclick={() => avatarInputEl?.click()}>
                🖼️ Avatar
              </button>
              <button type="button" class="pill-btn danger" onclick={onDelete}>🗑️ Eliminar</button>
            </div>
          </div>

          {#if onUpdateTokenFields}
            <div class="manage-row">
              <span class="manage-label">Capa, Equipo, Modo 3D e Iluminación</span>
              <div class="manage-controls">
                {#if isGm}
                  <select
                    class="hud-select"
                    value={token.layer}
                    onchange={(e) =>
                      onUpdateTokenFields?.({ layer: (e.currentTarget as HTMLSelectElement).value })}
                    title="Capa del token"
                  >
                    {#each LAYER_MENU_ORDER as l (l.id)}
                      <option value={l.id}>{l.icon} {l.label}</option>
                    {/each}
                  </select>
                {/if}
                <select
                  class="hud-select"
                  value={token.team ?? (token.layer === 'rivals' || token.layer === 'gm' ? 'rivals' : 'players')}
                  onchange={(e) =>
                    onUpdateTokenFields?.({ team: (e.currentTarget as HTMLSelectElement).value })}
                  title="Equipo (comparte visión de niebla)"
                >
                  <option value="players">Equipo: Personajes</option>
                  <option value="allies">Equipo: Aliados</option>
                  <option value="rivals">Equipo: Rivales</option>
                  <option value="neutral">Equipo: Neutral</option>
                </select>
                <select
                  class="hud-select"
                  value={token.display_3d ?? 'standee'}
                  onchange={(e) =>
                    onUpdateTokenFields?.({
                      display_3d: (e.currentTarget as HTMLSelectElement).value,
                    })}
                  title="Representación en Vista 3D"
                >
                  <option value="standee">3D: Miniatura vertical</option>
                  <option value="flat">3D: Ficha plana en suelo</option>
                  <option value="model3d">3D: Miniatura 3D de Galería</option>
                </select>
                <select
                  class="hud-select"
                  value={Math.round((token.light_radius ?? 0) / Math.max(20, gridSize))}
                  onchange={(e) =>
                    onUpdateTokenFields?.({
                      light_radius:
                        Number((e.currentTarget as HTMLSelectElement).value) *
                        Math.max(20, gridSize),
                    })}
                  title="Luz emitida por este token"
                >
                  <option value={0}>Sin luz propia</option>
                  <option value={2}>💡 Luz 10 ft</option>
                  <option value={4}>🔥 Antorcha 20 ft</option>
                  <option value={6}>🔦 Linterna 30 ft</option>
                  <option value={12}>☀️ Luz 60 ft</option>
                </select>
                {#if (token.light_radius ?? 0) > 0}
                  <input
                    type="color"
                    class="hud-color-picker"
                    value={token.light_color ?? '#f59e0b'}
                    onchange={(e) =>
                      onUpdateTokenFields?.({
                        light_color: (e.currentTarget as HTMLInputElement).value,
                      })}
                    title="Color de luz"
                  />
                {/if}
                <label class="hud-inline-check">
                  <input
                    type="checkbox"
                    checked={Boolean(token.hide_name)}
                    onchange={(e) =>
                      onUpdateTokenFields?.({
                        hide_name: (e.currentTarget as HTMLInputElement).checked,
                      })}
                  />
                  <span>Ocultar nombre</span>
                </label>
              </div>
            </div>
          {/if}

          <div class="manage-row">
            <span class="manage-label">Condiciones y Estados</span>
            <div class="cond-list">
              {#each availableConditions as cond}
                <button
                  type="button"
                  class="cond-chip"
                  class:active={(token.conditions ?? []).includes(cond)}
                  onclick={() => onToggleCondition(cond)}
                  title={`Alternar estado: ${cond}`}
                >
                  {cond}
                </button>
              {/each}
            </div>
          </div>

          <div class="manage-row">
            <span class="manage-label">Efectos temporales (turnos)</span>
            <div class="cond-list">
              {#each token.timed_effects ?? [] as eff (eff.id)}
                <button
                  type="button"
                  class="cond-chip timed"
                  onclick={() => onRemoveTimedEffect(eff.id)}
                  title="Clic para quitar efecto temporal"
                >
                  ⏳ {eff.name} ({eff.rounds_left}r) ✕
                </button>
              {/each}
              <form class="timed-add-form" onsubmit={submitTimedEffect}>
                <input
                  type="text"
                  placeholder="Efecto (ej. Bendición)"
                  bind:value={newEffectName}
                />
                <input type="number" min="1" max="99" bind:value={newEffectRounds} title="Rondas" />
                <button type="submit" class="cond-chip">+⏳ Añadir</button>
              </form>
            </div>
          </div>
        </div>
      {/if}
    </div>
  {/if}

  <div class="token-hud" class:defeated={isDefeated}>
    <div class="hud-identity">
      <div class="hud-avatar-wrap" class:defeated={isDefeated}>
        {#if sanitizeMediaUrl(token.avatar)}
          <img
            src={sanitizeMediaUrl(token.avatar)}
            alt={token.label}
            class="hud-avatar"
            referrerpolicy="no-referrer"
          />
        {:else}
          <span class="hud-color" style:background={token.color}></span>
        {/if}
      </div>
      <div class="hud-meta">
        <div class="hud-name-row">
          <strong title={token.label}>{token.label}</strong>
          {#if isDefeated}
            <span class="hud-ko-pill" title="0 puntos de golpe">0 PG</span>
          {/if}
          {#if totalStatesCount > 0}
            <button
              type="button"
              class="hud-states-pill"
              title={`Estados activos: ${statesTooltip} (clic para gestionar)`}
              onclick={() => togglePanel('manage')}
            >
              ⚠️ {totalStatesCount}
            </button>
          {/if}
        </div>
        <span class="hud-stats-line">
          <span>🛡️ CA {token.ac}</span>
          <span>·</span>
          <span>🦶 {sheet?.speed ?? 30}ft</span>
          {#if token.initiative !== null}
            <span>·</span>
            <span title="Iniciativa">⚡ {token.initiative}</span>
          {/if}
        </span>
      </div>
    </div>

    <div class="hud-hp" aria-label="Puntos de golpe">
      <button type="button" class="hud-btn hp-dmg" onclick={() => onAdjustHp(-5)} disabled={!connected} title="Restar 5 PG">-5</button>
      <button type="button" class="hud-btn hp-dmg" onclick={() => onAdjustHp(-1)} disabled={!connected} title="Restar 1 PG">-1</button>
      <div class="hp-box">
        <span class="hp-readout" class:zero={isDefeated}>
          <strong>{token.hp}</strong><span class="hp-sep">/</span><span class="hp-max">{token.max_hp}</span>
          {#if (token.temp_hp ?? 0) > 0}
            <small class="temp-badge" title="Puntos de golpe temporales">+{token.temp_hp}</small>
          {/if}
        </span>
        <div class="hp-bar-track">
          <div
            class="hp-bar-fill"
            class:low={hpPct <= 25}
            class:mid={hpPct > 25 && hpPct <= 60}
            style:width={`${hpPct}%`}
          ></div>
        </div>
      </div>
      <button type="button" class="hud-btn hp-heal" onclick={() => onAdjustHp(1)} disabled={!connected} title="Sumar 1 PG">+1</button>
      <button type="button" class="hud-btn hp-heal" onclick={() => onAdjustHp(5)} disabled={!connected} title="Sumar 5 PG">+5</button>
      <button
        type="button"
        class="hud-btn hp-temp"
        onclick={() => onAddTempHp(5)}
        disabled={!connected}
        title="Sumar +5 HP Temporales"
      >
        +5 Tmp
      </button>
    </div>

    <div class="hud-tabs" role="group" aria-label="Paneles de acción del token">
      <button
        type="button"
        class="hud-tab-btn"
        class:active={activePanel === 'attacks'}
        aria-pressed={activePanel === 'attacks'}
        onclick={() => togglePanel('attacks')}
      >
        <span>⚔️ Ataques</span>
        <span class="tab-count" class:empty={actions.length === 0}>{actions.length}</span>
      </button>
      <button
        type="button"
        class="hud-tab-btn"
        class:active={activePanel === 'spells'}
        aria-pressed={activePanel === 'spells'}
        onclick={() => togglePanel('spells')}
      >
        <span>✨ Conjuros</span>
        <span class="tab-count" class:empty={spells.length === 0}>{spells.length}</span>
      </button>
      <button
        type="button"
        class="hud-tab-btn"
        class:active={activePanel === 'abilities'}
        aria-pressed={activePanel === 'abilities'}
        onclick={() => togglePanel('abilities')}
      >
        🛡️ Salvaciones
      </button>
      <button
        type="button"
        class="hud-tab-btn"
        class:active={activePanel === 'skills'}
        aria-pressed={activePanel === 'skills'}
        onclick={() => togglePanel('skills')}
      >
        🎯 Habilidades
      </button>
      <button
        type="button"
        class="hud-tab-btn"
        class:active={activePanel === 'manage'}
        aria-pressed={activePanel === 'manage'}
        onclick={() => togglePanel('manage')}
      >
        ⚙️ Token
      </button>
    </div>

    <div class="hud-end">
      <button
        type="button"
        class="hud-btn"
        onclick={() => onRollInitiative(abilityMod(scores.DEX))}
        disabled={!connected}
        title={`Tirar Iniciativa (${fmtMod(abilityMod(scores.DEX))})`}
      >
        🎲 Init
      </button>
      <button type="button" class="hud-btn primary-outline" onclick={onOpenSheet} title="Abrir hoja de personaje">
        📄 Ficha
      </button>
      {#if onOpenTokenEditor}
        <button type="button" class="hud-btn" onclick={onOpenTokenEditor} title="Configuración avanzada del token">
          ✏️ Editar
        </button>
      {/if}
    </div>
  </div>
</div>

<style>
  .token-action-wrapper {
    position: absolute;
    bottom: 0.65rem;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.45rem;
    z-index: 25;
    width: max-content;
    max-width: calc(100% - 1.5rem);
    max-height: calc(100% - 1.3rem);
  }

  .hud-drawer {
    width: min(860px, calc(100vw - 2rem));
    max-width: 100%;
    max-height: 46vh;
    flex: 0 1 auto;
    min-height: 0;
    background: rgba(15, 23, 42, 0.96);
    border: 1px solid #334155;
    border-radius: 12px;
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.65);
    backdrop-filter: blur(8px);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .drawer-head {
    flex-shrink: 0;
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.5rem 0.75rem;
    background: #111c33;
    border-bottom: 1px solid #1e293b;
    font-size: 0.82rem;
    color: #f8fafc;
  }

  .drawer-close {
    background: transparent;
    border: none;
    color: #94a3b8;
    font-size: 0.95rem;
    cursor: pointer;
    padding: 0.1rem 0.35rem;
  }
  .drawer-close:hover {
    color: #f8fafc;
  }

  .drawer-body {
    flex: 1 1 auto;
    min-height: 0;
    padding: 0.65rem 0.75rem;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
  }

  .drawer-banner {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .drawer-banner.between {
    justify-content: space-between;
  }
  .sub-note {
    font-size: 0.75rem;
    color: #94a3b8;
  }

  .drawer-empty {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.5rem;
    background: #0b1120;
    border: 1px dashed #334155;
    border-radius: 8px;
    font-size: 0.8rem;
    color: #94a3b8;
  }

  .action-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 0.5rem;
  }

  .action-card {
    background: #111c33;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.5rem 0.6rem;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .action-card.depleted {
    opacity: 0.72;
    border-style: dashed;
  }
  .action-card.spell-card {
    border-color: #4c1d95;
  }

  .action-card-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.35rem;
  }
  .action-name {
    font-weight: 700;
    font-size: 0.82rem;
    color: #f8fafc;
  }
  .badge-recharge,
  .spell-lvl-tag {
    font-size: 0.68rem;
    background: #1e293b;
    color: #fbbf24;
    padding: 0.1rem 0.35rem;
    border-radius: 999px;
  }
  .spell-lvl-tag {
    color: #c4b5fd;
    background: #2e1065;
  }
  .conc-tag {
    display: inline-block;
    margin-left: 0.25rem;
    padding: 0 0.28rem;
    border-radius: 4px;
    background: #7c3aed;
    color: #fff;
    font-size: 0.65rem;
  }

  .action-stats {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    font-size: 0.73rem;
    color: #94a3b8;
  }
  .action-btns {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }

  .slots-strip {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
    padding-bottom: 0.35rem;
    border-bottom: 1px solid #1e293b;
  }
  .slots-title {
    font-size: 0.74rem;
    color: #c4b5fd;
    font-weight: 600;
  }
  .slot-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    background: #1e1b4b;
    border: 1px solid #4c1d95;
    border-radius: 6px;
    padding: 0.18rem 0.4rem;
    font-size: 0.73rem;
    color: #e2e8f0;
  }
  .slot-pill.empty {
    opacity: 0.55;
  }
  .slot-pill button {
    background: #312e81;
    border: none;
    color: #fff;
    border-radius: 4px;
    width: 18px;
    height: 18px;
    cursor: pointer;
    font-weight: 700;
    line-height: 1;
  }
  .slot-pill button:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .abilities-grid {
    display: grid;
    grid-template-columns: repeat(6, minmax(110px, 1fr));
    gap: 0.45rem;
  }
  .ability-box {
    background: #111c33;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.45rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.3rem;
  }
  .ability-box.proficient {
    border-color: #3b82f6;
  }
  .ab-head {
    width: 100%;
    display: flex;
    justify-content: space-between;
    font-size: 0.68rem;
    color: #94a3b8;
  }
  .ab-score {
    font-weight: 700;
    color: #e2e8f0;
  }
  .ab-mod {
    font-size: 1.15rem;
    font-weight: 800;
    color: #38bdf8;
  }
  .ab-actions {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  .resources-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    margin-bottom: 0.45rem;
  }
  .res-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.18rem 0.4rem;
    font-size: 0.73rem;
  }
  .res-pill-name {
    color: #cbd5e1;
    font-weight: 600;
  }
  .res-val {
    color: #38bdf8;
    min-width: 28px;
    text-align: center;
  }
  .res-step {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 4px;
    width: 18px;
    height: 18px;
    line-height: 1;
    cursor: pointer;
    padding: 0;
  }
  .res-step:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .folder-tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin-bottom: 0.45rem;
  }
  .folder-tab {
    background: #0f172a;
    border: 1px solid #334155;
    color: #94a3b8;
    border-radius: 6px;
    padding: 0.2rem 0.5rem;
    font-size: 0.72rem;
    cursor: pointer;
  }
  .folder-tab.active {
    background: #1d4ed8;
    border-color: #3b82f6;
    color: #ffffff;
    font-weight: 600;
  }

  .skill-search {
    width: 100%;
    background: #0b1120;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #f8fafc;
    padding: 0.35rem 0.55rem;
    font-size: 0.78rem;
  }
  .skills-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.35rem;
  }
  .skill-btn {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    background: #111c33;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.32rem 0.5rem;
    color: #e2e8f0;
    font-size: 0.75rem;
    cursor: pointer;
    text-align: left;
  }
  .skill-btn:hover:not(:disabled) {
    background: #1e293b;
    border-color: #3b82f6;
  }
  .skill-btn.prof {
    border-color: #3b82f6;
  }
  .skill-btn.expert {
    border-color: #f59e0b;
  }
  .skill-dot {
    color: #38bdf8;
    font-size: 0.7rem;
  }
  .skill-btn.expert .skill-dot {
    color: #fbbf24;
  }
  .skill-name {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .skill-ab {
    font-size: 0.65rem;
    color: #64748b;
  }
  .skill-mod {
    color: #38bdf8;
    font-family: monospace;
  }

  .manage-grid {
    gap: 0.65rem;
  }
  .manage-row {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .manage-label {
    font-size: 0.7rem;
    text-transform: uppercase;
    color: #94a3b8;
    font-weight: 600;
  }
  .manage-controls,
  .cond-list {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem;
  }

  .pill-btn {
    background: #1e293b;
    border: 1px solid #475569;
    color: #e2e8f0;
    border-radius: 6px;
    padding: 0.25rem 0.5rem;
    font-size: 0.73rem;
    cursor: pointer;
    white-space: nowrap;
  }
  .pill-btn:hover:not(:disabled) {
    background: #334155;
  }
  .pill-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .pill-btn.primary {
    background: #1d4ed8;
    border-color: #3b82f6;
    color: #fff;
  }
  .pill-btn.multi {
    background: #78350f;
    border-color: #f59e0b;
    color: #fde68a;
    font-weight: 700;
  }
  .pill-btn.spell {
    background: #5b21b6;
    border-color: #8b5cf6;
    color: #f5f3ff;
  }
  .pill-btn.prof-btn {
    border-color: #3b82f6;
    color: #93c5fd;
  }
  .pill-btn.danger {
    border-color: #7f1d1d;
    color: #fca5a5;
  }

  .token-hud {
    flex-shrink: 0;
    background: rgba(11, 18, 32, 0.95);
    border: 1px solid #293548;
    border-radius: 12px;
    padding: 0.38rem 0.55rem;
    display: flex;
    align-items: center;
    gap: 0.45rem;
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.65);
    backdrop-filter: blur(8px);
    flex-wrap: wrap;
    justify-content: center;
    max-width: 100%;
  }
  .token-hud.defeated {
    border-color: rgba(239, 68, 68, 0.45);
  }

  .hud-identity {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    min-width: 0;
  }
  .hud-avatar-wrap {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    flex-shrink: 0;
    display: flex;
  }
  .hud-avatar-wrap.defeated {
    filter: grayscale(0.8);
    opacity: 0.65;
  }
  .hud-avatar,
  .hud-color {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    object-fit: cover;
    border: 1.5px solid #475569;
    flex-shrink: 0;
    display: block;
  }
  .hud-meta {
    display: flex;
    flex-direction: column;
    font-size: 0.78rem;
    line-height: 1.15;
    min-width: 0;
    gap: 0.1rem;
  }
  .hud-name-row {
    display: flex;
    align-items: center;
    gap: 0.3rem;
  }
  .hud-name-row strong {
    max-width: 130px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: #f8fafc;
  }
  .hud-ko-pill {
    font-size: 0.62rem;
    font-weight: 700;
    background: rgba(127, 29, 29, 0.9);
    color: #fca5a5;
    border: 1px solid rgba(239, 68, 68, 0.45);
    padding: 0 0.28rem;
    border-radius: 4px;
    white-space: nowrap;
  }
  .hud-states-pill {
    background: rgba(146, 64, 14, 0.55);
    border: 1px solid rgba(245, 158, 11, 0.55);
    color: #fde68a;
    border-radius: 999px;
    padding: 0.02rem 0.34rem;
    font-size: 0.64rem;
    font-weight: 700;
    cursor: pointer;
    line-height: 1.2;
  }
  .hud-states-pill:hover {
    background: rgba(180, 83, 9, 0.8);
  }
  .hud-stats-line {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    font-size: 0.68rem;
    color: #94a3b8;
    white-space: nowrap;
  }

  .hud-hp {
    display: flex;
    align-items: center;
    gap: 0.2rem;
    background: rgba(15, 23, 42, 0.7);
    border: 1px solid #243044;
    border-radius: 8px;
    padding: 0.18rem 0.25rem;
  }
  .hp-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 78px;
    padding: 0 0.22rem;
  }
  .hp-readout {
    font-size: 0.78rem;
    font-weight: 700;
    color: #4ade80;
    display: flex;
    align-items: center;
    gap: 0.14rem;
  }
  .hp-readout .hp-sep,
  .hp-readout .hp-max {
    font-weight: 500;
    font-size: 0.71rem;
    color: #94a3b8;
  }
  .hp-readout.zero strong {
    color: #f87171;
  }
  .temp-badge {
    background: #0284c7;
    color: #fff;
    padding: 0.02rem 0.3rem;
    border-radius: 999px;
    font-size: 0.65rem;
  }
  .hp-bar-track {
    width: 100%;
    height: 4px;
    background: #1e293b;
    border-radius: 999px;
    overflow: hidden;
    margin-top: 2px;
  }
  .hp-bar-fill {
    height: 100%;
    background: #22c55e;
    transition: width 0.2s ease;
  }
  .hp-bar-fill.mid {
    background: #eab308;
  }
  .hp-bar-fill.low {
    background: #ef4444;
  }

  .hud-tabs {
    display: flex;
    align-items: center;
    gap: 0.22rem;
    padding-left: 0.45rem;
    border-left: 1px solid #243044;
    flex-wrap: wrap;
    justify-content: center;
  }
  .hud-tab-btn {
    height: 28px;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    gap: 0.28rem;
    background: #172033;
    border: 1px solid #293548;
    color: #cbd5e1;
    border-radius: 6px;
    padding: 0 0.48rem;
    font-size: 0.73rem;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition: background 0.12s ease, border-color 0.12s ease, color 0.12s ease;
  }
  .tab-count {
    font-size: 0.65rem;
    font-weight: 700;
    background: rgba(59, 130, 246, 0.22);
    color: #93c5fd;
    padding: 0.02rem 0.3rem;
    border-radius: 999px;
  }
  .tab-count.empty {
    background: rgba(100, 116, 139, 0.2);
    color: #64748b;
  }
  .hud-tab-btn.active .tab-count {
    background: rgba(255, 255, 255, 0.2);
    color: #ffffff;
  }
  .hud-tab-btn:hover {
    background: #273449;
    border-color: #475569;
    color: #fff;
  }
  .hud-tab-btn.active {
    background: #2563eb;
    border-color: #60a5fa;
    color: #fff;
  }
  .hud-tab-btn:focus-visible,
  .hud-btn:focus-visible {
    outline: 2px solid #3b82f6;
    outline-offset: 1px;
  }

  .hud-end {
    display: flex;
    align-items: center;
    gap: 0.22rem;
    padding-left: 0.45rem;
    border-left: 1px solid #243044;
  }

  .hud-btn {
    height: 28px;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    background: #172033;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 6px;
    padding: 0 0.44rem;
    font-size: 0.73rem;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
    transition: background 0.12s ease, border-color 0.12s ease;
  }
  .hud-btn:hover:not(:disabled) {
    background: #273449;
    border-color: #475569;
  }
  .hud-btn.hp-dmg:hover:not(:disabled) {
    background: #7f1d1d;
    border-color: #ef4444;
    color: #fecaca;
  }
  .hud-btn.hp-heal:hover:not(:disabled) {
    background: #14532d;
    border-color: #22c55e;
    color: #bbf7d0;
  }
  .hud-btn.hp-temp:hover:not(:disabled) {
    background: #0c4a6e;
    border-color: #38bdf8;
    color: #bae6fd;
  }
  .hud-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .hud-btn.primary-outline {
    border-color: #3b82f6;
    color: #93c5fd;
  }

  .hud-select {
    background: #1e293b;
    color: #e2e8f0;
    border: 1px solid #475569;
    border-radius: 6px;
    padding: 0.25rem 0.4rem;
    font-size: 0.73rem;
  }
  .hud-color-picker {
    width: 28px;
    height: 26px;
    padding: 0;
    border: none;
    background: transparent;
    cursor: pointer;
  }
  .hidden-file {
    display: none;
  }
  .hud-inline-check {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    font-size: 0.72rem;
    color: #cbd5e1;
    cursor: pointer;
  }

  .cond-chip {
    background: #1e293b;
    border: 1px solid #475569;
    color: #cbd5e1;
    border-radius: 5px;
    padding: 0.18rem 0.42rem;
    font-size: 0.7rem;
    cursor: pointer;
  }
  .cond-chip.active {
    background: #92400e;
    border-color: #f59e0b;
    color: #fef3c7;
  }
  .cond-chip.timed {
    background: #312e81;
    border-color: #818cf8;
    color: #e0e7ff;
  }

  .timed-add-form {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
  }
  .timed-add-form input[type='text'] {
    width: 135px;
    padding: 0.18rem 0.35rem;
    font-size: 0.72rem;
    background: #0b1120;
    border: 1px solid #334155;
    border-radius: 4px;
    color: #e2e8f0;
  }
  .timed-add-form input[type='number'] {
    width: 44px;
    padding: 0.18rem 0.25rem;
    font-size: 0.72rem;
    background: #0b1120;
    border: 1px solid #334155;
    border-radius: 4px;
    color: #e2e8f0;
  }

  :global(.layout.light-theme) .hud-drawer,
  :global(.layout.light-theme) .token-hud {
    background: rgba(255, 255, 255, 0.96);
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .hud-name-row strong {
    color: #0f172a;
  }
  :global(.layout.light-theme) .hud-hp {
    background: #f1f5f9;
    border-color: #cbd5e1;
  }
  :global(.layout.light-theme) .hp-readout {
    color: #16a34a;
  }
  :global(.layout.light-theme) .hp-readout.zero strong {
    color: #dc2626;
  }
  :global(.layout.light-theme) .hp-bar-track {
    background: #cbd5e1;
  }
  :global(.layout.light-theme) .hud-tabs,
  :global(.layout.light-theme) .hud-end {
    border-left-color: #cbd5e1;
  }
  :global(.layout.light-theme) .drawer-head {
    background: #f1f5f9;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .drawer-empty {
    background: #f8fafc;
    border-color: #cbd5e1;
    color: #475569;
  }
  :global(.layout.light-theme) .action-card,
  :global(.layout.light-theme) .ability-box,
  :global(.layout.light-theme) .skill-btn,
  :global(.layout.light-theme) .hud-tab-btn,
  :global(.layout.light-theme) .hud-btn,
  :global(.layout.light-theme) .pill-btn,
  :global(.layout.light-theme) .hud-select,
  :global(.layout.light-theme) .res-pill,
  :global(.layout.light-theme) .folder-tab,
  :global(.layout.light-theme) .cond-chip {
    background: #f8fafc;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .action-name,
  :global(.layout.light-theme) .ab-score,
  :global(.layout.light-theme) .hud-inline-check {
    color: #0f172a;
  }
  :global(.layout.light-theme) .skill-search,
  :global(.layout.light-theme) .timed-add-form input {
    background: #ffffff;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .cond-chip.active {
    background: #fef3c7;
    border-color: #f59e0b;
    color: #92400e;
  }
  :global(.layout.light-theme) .hud-tab-btn.active,
  :global(.layout.light-theme) .folder-tab.active,
  :global(.layout.light-theme) .pill-btn.primary {
    background: #2563eb;
    border-color: #1d4ed8;
    color: #ffffff;
  }

  @media (max-width: 900px) {
    .token-action-wrapper {
      width: calc(100% - 0.8rem);
      max-width: calc(100% - 0.8rem);
      max-height: calc(100% - 0.8rem);
      bottom: 0.4rem;
    }
    .token-hud {
      padding: 0.35rem 0.45rem;
      gap: 0.35rem;
    }
    .hud-drawer {
      max-height: 36vh;
    }
    .abilities-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .skills-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .hud-hp,
    .hud-tabs,
    .hud-end {
      border-left: none;
      padding-left: 0;
    }
  }
</style>
