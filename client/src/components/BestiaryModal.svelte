<script lang="ts">
  import {
    LAYER_MENU_ORDER,
    type MonsterTemplate,
    type SheetAction,
    type SpawnEntry,
    type TokenLayer,
  } from '../lib/protocol';
  import { sanitizeMediaUrl } from '../lib/security';

  interface Props {
    bestiary: MonsterTemplate[];
    isGm: boolean;
    onClose: () => void;
    onSaveMonster: (monster: MonsterTemplate) => void;
    onDeleteMonster: (id: string) => void;
    onSpawnEncounter: (opts: {
      entries: SpawnEntry[];
      roll_hp: boolean;
      patrol_initiative: boolean;
      layer: TokenLayer;
    }) => void;
  }

  let {
    bestiary,
    isGm,
    onClose,
    onSaveMonster,
    onDeleteMonster,
    onSpawnEncounter,
  }: Props = $props();

  type ViewMode = 'browse' | 'editor';

  const CR_XP_MAP: Record<string, number> = {
    '0': 10,
    '1/8': 25,
    '1/4': 50,
    '1/2': 100,
    '1': 200,
    '2': 450,
    '3': 700,
    '4': 1100,
    '5': 1800,
    '6': 2300,
    '7': 2900,
    '8': 3900,
    '9': 5000,
    '10': 5900,
    '11': 7200,
    '12': 8400,
    '13': 10000,
    '14': 11500,
    '15': 13000,
    '16': 15000,
    '17': 18000,
    '18': 20000,
    '19': 22000,
    '20': 25000,
  };

  // Umbrales oficiales 5e por personaje [Fácil, Medio, Difícil, Mortal]
  const XP_THRESHOLDS: Record<number, [number, number, number, number]> = {
    1: [25, 50, 75, 100],
    2: [50, 100, 150, 200],
    3: [75, 150, 225, 400],
    4: [125, 250, 375, 500],
    5: [250, 500, 750, 1100],
    6: [300, 600, 900, 1400],
    7: [350, 750, 1100, 1700],
    8: [450, 900, 1400, 2100],
    9: [550, 1100, 1600, 2400],
    10: [600, 1200, 1900, 2800],
    11: [800, 1600, 2400, 3600],
    12: [1000, 2000, 3000, 4500],
    13: [1100, 2200, 3400, 5100],
    14: [1250, 2500, 3800, 5700],
    15: [1400, 2800, 4300, 6400],
    16: [1600, 3200, 4800, 7200],
    17: [2000, 3900, 5900, 8800],
    18: [2100, 4200, 6300, 9500],
    19: [2400, 4900, 7300, 10900],
    20: [2800, 5700, 8500, 12700],
  };

  const CREATURE_TYPES = [
    'Humanoide',
    'Bestia',
    'No-muerto',
    'Dragón',
    'Gigante',
    'Monstruosidad',
    'Demonio',
    'Constructo',
    'Elemental',
    'Feérico',
    'Aberración',
  ];

  let view = $state<ViewMode>('browse');
  let search = $state('');
  let filterType = $state('Todos');

  // Gestor de Encuentros
  let encounterMap = $state<Record<string, number>>({});
  let partySize = $state(4);
  let partyLevel = $state(3);
  let rollHp = $state(true);
  let patrolInitiative = $state(true);
  let spawnLayer = $state<TokenLayer>('tokens');

  // Estado del Editor de Bestias
  let editId = $state('');
  let editName = $state('Nueva Criatura');
  let editType = $state('Bestia');
  let editCr = $state('1');
  let editXp = $state(200);
  let editSize = $state(1);
  let editColor = $state('#ef4444');
  let editAvatar = $state<string | null>(null);
  let editAc = $state(13);
  let editHpAvg = $state(22);
  let editHpFormula = $state('4d8+4');
  let editSpeed = $state(30);
  let editDarkvision = $state(60);
  let editStr = $state(14);
  let editDex = $state(12);
  let editCon = $state(12);
  let editInt = $state(8);
  let editWis = $state(10);
  let editCha = $state(8);
  let editTraits = $state('');
  let editActions = $state<SheetAction[]>([]);

  let newActName = $state('');
  let newActBonus = $state(4);
  let newActDamage = $state('1d8+2');
  let newActMulti = $state(0);
  let newActRecharge = $state('');

  let avatarInputEl = $state<HTMLInputElement | null>(null);

  const filteredMonsters = $derived(
    bestiary.filter((m) => {
      const matchName = m.name.toLowerCase().includes(search.trim().toLowerCase());
      const matchType = filterType === 'Todos' || m.creature_type === filterType;
      return matchName && matchType;
    })
  );

  const encounterList = $derived(
    Object.entries(encounterMap)
      .filter(([, c]) => c > 0)
      .map(([id, count]) => {
        const monster = bestiary.find((m) => m.id === id);
        return monster ? { monster, count } : null;
      })
      .filter((x): x is { monster: MonsterTemplate; count: number } => x !== null)
  );

  const encounterStats = $derived.by(() => {
    let totalMonsters = 0;
    let baseXp = 0;
    for (const item of encounterList) {
      totalMonsters += item.count;
      baseXp += item.monster.xp * item.count;
    }

    let mult = 1;
    if (totalMonsters === 2) mult = 1.5;
    else if (totalMonsters >= 3 && totalMonsters <= 6) mult = 2;
    else if (totalMonsters >= 7 && totalMonsters <= 10) mult = 2.5;
    else if (totalMonsters >= 11 && totalMonsters <= 14) mult = 3;
    else if (totalMonsters >= 15) mult = 4;

    const adjustedXp = Math.round(baseXp * mult);
    const lvl = Math.max(1, Math.min(20, Number(partyLevel) || 1));
    const pSize = Math.max(1, Number(partySize) || 4);
    const [tEasy, tMed, tHard, tDeadly] = XP_THRESHOLDS[lvl] ?? [75, 150, 225, 400];

    const easy = tEasy * pSize;
    const med = tMed * pSize;
    const hard = tHard * pSize;
    const deadly = tDeadly * pSize;

    let label = 'Vacío';
    let tone = 'neutral';
    if (totalMonsters > 0) {
      if (adjustedXp >= deadly) {
        label = 'Mortal';
        tone = 'deadly';
      } else if (adjustedXp >= hard) {
        label = 'Difícil';
        tone = 'hard';
      } else if (adjustedXp >= med) {
        label = 'Medio';
        tone = 'medium';
      } else {
        label = 'Fácil';
        tone = 'easy';
      }
    }

    return { totalMonsters, baseXp, adjustedXp, label, tone };
  });

  function addToEncounter(id: string, delta: number) {
    const next = Math.max(0, (encounterMap[id] ?? 0) + delta);
    if (next === 0) {
      const copy = { ...encounterMap };
      delete copy[id];
      encounterMap = copy;
    } else {
      encounterMap = { ...encounterMap, [id]: next };
    }
  }

  function handleQuickSpawn(monsterId: string) {
    onSpawnEncounter({
      entries: [{ monster_id: monsterId, count: 1 }],
      roll_hp: rollHp,
      patrol_initiative: false,
      layer: isGm ? spawnLayer : 'tokens',
    });
    onClose();
  }

  function handleDeployEncounter() {
    if (encounterList.length === 0) return;
    onSpawnEncounter({
      entries: encounterList.map((e) => ({ monster_id: e.monster.id, count: e.count })),
      roll_hp: rollHp,
      patrol_initiative: patrolInitiative,
      layer: isGm ? spawnLayer : 'tokens',
    });
    encounterMap = {};
    onClose();
  }

  function openNewMonster() {
    editId = '';
    editName = 'Nueva Bestia';
    editType = 'Bestia';
    editCr = '1';
    editXp = 200;
    editSize = 1;
    editColor = '#ef4444';
    editAvatar = null;
    editAc = 13;
    editHpAvg = 22;
    editHpFormula = '4d8+4';
    editSpeed = 30;
    editDarkvision = 60;
    editStr = 14;
    editDex = 12;
    editCon = 12;
    editInt = 8;
    editWis = 10;
    editCha = 8;
    editTraits = '';
    editActions = [
      {
        id: crypto.randomUUID(),
        name: 'Garras',
        attack_bonus: 4,
        damage_formula: '1d8+2',
        multiattack_reps: 0,
        recharge: null,
        recharged: true,
      },
    ];
    view = 'editor';
  }

  function openEditMonster(m: MonsterTemplate, asClone: boolean) {
    editId = asClone ? '' : m.id;
    editName = asClone ? `${m.name} (Variante)` : m.name;
    editType = m.creature_type;
    editCr = m.cr;
    editXp = m.xp;
    editSize = m.size;
    editColor = m.color;
    editAvatar = m.avatar;
    editAc = m.ac;
    editHpAvg = m.hp_avg;
    editHpFormula = m.hp_formula;
    editSpeed = m.speed;
    editDarkvision = m.darkvision_ft;
    editStr = m.str;
    editDex = m.dex;
    editCon = m.con;
    editInt = m.int;
    editWis = m.wis;
    editCha = m.cha;
    editTraits = m.traits;
    editActions = m.actions.map((a) => ({
      ...a,
      id: asClone ? crypto.randomUUID() : a.id,
    }));
    view = 'editor';
  }

  function handleCrChange(nextCr: string) {
    editCr = nextCr;
    if (CR_XP_MAP[nextCr] !== undefined) {
      editXp = CR_XP_MAP[nextCr];
    }
  }

  function addEditorAction() {
    if (!newActName.trim()) return;
    editActions = [
      ...editActions,
      {
        id: crypto.randomUUID(),
        name: newActName.trim(),
        attack_bonus: Number(newActBonus) || 0,
        damage_formula: newActDamage.trim() || '1d6',
        multiattack_reps: Number(newActMulti) || 0,
        recharge: newActRecharge || null,
        recharged: true,
      },
    ];
    newActName = '';
    newActMulti = 0;
    newActRecharge = '';
  }

  function removeEditorAction(id: string) {
    editActions = editActions.filter((a) => a.id !== id);
  }

  function handleSaveEditor() {
    if (!editName.trim()) return;
    onSaveMonster({
      id: editId,
      name: editName.trim(),
      creature_type: editType,
      cr: editCr,
      xp: Math.max(0, Number(editXp) || 0),
      size: Math.max(1, Number(editSize) || 1),
      color: editColor,
      avatar: editAvatar,
      ac: Number(editAc) || 10,
      hp_avg: Math.max(1, Number(editHpAvg) || 1),
      hp_formula: editHpFormula.trim() || `${editHpAvg}`,
      speed: Number(editSpeed) || 30,
      darkvision_ft: Math.max(0, Number(editDarkvision) || 0),
      str: Number(editStr) || 10,
      dex: Number(editDex) || 10,
      con: Number(editCon) || 10,
      int: Number(editInt) || 10,
      wis: Number(editWis) || 10,
      cha: Number(editCha) || 10,
      traits: editTraits,
      actions: editActions,
      is_builtin: false,
    });
    view = 'browse';
  }

  function handleAvatarUpload(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;

    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== 'string') return;
      const img = new Image();
      img.onload = () => {
        const MAX_DIM = 256;
        let { width, height } = img;
        if (width > MAX_DIM || height > MAX_DIM) {
          const ratio = Math.min(MAX_DIM / width, MAX_DIM / height);
          width = Math.round(width * ratio);
          height = Math.round(height * ratio);
        }
        const canvas = document.createElement('canvas');
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext('2d');
        if (ctx) {
          ctx.drawImage(img, 0, 0, width, height);
          editAvatar = canvas.toDataURL('image/webp', 0.85);
        }
      };
      img.src = reader.result;
    };
    reader.readAsDataURL(file);
    input.value = '';
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="bestiary-modal"
    role="dialog"
    aria-label="Bestiario y Gestor de Encuentros"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-header">
      <div class="header-tabs">
        <button
          class="tab-pill"
          class:active={view === 'browse'}
          onclick={() => (view = 'browse')}
        >
          Bestiario y Encuentros ({bestiary.length})
        </button>
        <button class="tab-pill" class:active={view === 'editor'} onclick={openNewMonster}>
          + Crear Bestia / PNJ
        </button>
      </div>
      <button class="close-btn" onclick={onClose} title="Cerrar">✕</button>
    </header>

    {#if view === 'browse'}
      <div class="browse-layout">
        <!-- Columna izquierda: Catálogo de Criaturas -->
        <section class="catalog-pane">
          <div class="filter-bar">
            <input
              type="text"
              placeholder="Buscar bestia o PNJ..."
              bind:value={search}
            />
            <select bind:value={filterType}>
              <option value="Todos">Todos los tipos</option>
              {#each CREATURE_TYPES as t}
                <option value={t}>{t}</option>
              {/each}
            </select>
          </div>

          <div class="monster-list">
            {#each filteredMonsters as m (m.id)}
              <div class="monster-card">
                <div class="monster-main">
                  {#if sanitizeMediaUrl(m.avatar)}
                    <img
                      src={sanitizeMediaUrl(m.avatar)}
                      alt={m.name}
                      class="m-avatar"
                      referrerpolicy="no-referrer"
                    />
                  {:else}
                    <span class="m-dot" style:background={m.color}>
                      {m.name.slice(0, 2).toUpperCase()}
                    </span>
                  {/if}
                  <div class="m-info">
                    <div class="m-title-row">
                      <strong>{m.name}</strong>
                      <span class="cr-badge">VD {m.cr} · {m.xp} PX</span>
                    </div>
                    <div class="m-sub">
                      {m.creature_type} ({m.size}x{m.size}) · CA {m.ac} · HP {m.hp_avg} ({m.hp_formula})
                    </div>
                    {#if m.traits}
                      <div class="m-traits">{m.traits}</div>
                    {/if}
                  </div>
                </div>

                <div class="monster-actions">
                  <button
                    class="btn-sm primary"
                    onclick={() => addToEncounter(m.id, 1)}
                    title="Añadir al encuentro"
                  >
                    + Encuentro
                  </button>
                  <button
                    class="btn-sm secondary"
                    onclick={() => handleQuickSpawn(m.id)}
                    title="Desplegar 1 ahora mismo"
                  >
                    1x Mapa
                  </button>
                  <button
                    class="btn-sm ghost"
                    onclick={() => openEditMonster(m, true)}
                    title="Duplicar y personalizar"
                  >
                    Clonar
                  </button>
                  <button
                    class="btn-sm ghost"
                    onclick={() => openEditMonster(m, false)}
                    title="Editar estadísticas"
                  >
                    Editar
                  </button>
                  {#if !m.is_builtin}
                    <button
                      class="btn-sm danger-ghost"
                      onclick={() => onDeleteMonster(m.id)}
                      title="Eliminar del bestiario"
                    >
                      ✕
                    </button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        </section>

        <!-- Columna derecha: Gestor de Encuentros -->
        <aside class="encounter-pane">
          <div class="pane-title">Gestor de Encuentro</div>

          <div class="party-config">
            <label>
              <span>Nº PJs</span>
              <input type="number" min="1" max="10" bind:value={partySize} />
            </label>
            <label>
              <span>Nivel PJs</span>
              <input type="number" min="1" max="20" bind:value={partyLevel} />
            </label>
          </div>

          <div class="difficulty-box {encounterStats.tone}">
            <div class="diff-top">
              <span>Dificultad:</span>
              <strong>{encounterStats.label}</strong>
            </div>
            <div class="diff-xp">
              <span>Base: {encounterStats.baseXp} PX</span>
              <span>Ajustado: {encounterStats.adjustedXp} PX</span>
            </div>
          </div>

          <div class="encounter-items">
            {#if encounterList.length === 0}
              <div class="empty-msg">
                Pulsa <strong>+ Encuentro</strong> en las criaturas de la izquierda para armar un combate o patrulla.
              </div>
            {:else}
              {#each encounterList as item (item.monster.id)}
                <div class="enc-row">
                  <div class="enc-name">
                    <strong>{item.monster.name}</strong>
                    <span>{item.monster.xp * item.count} PX</span>
                  </div>
                  <div class="enc-qty">
                    <button onclick={() => addToEncounter(item.monster.id, -1)}>-</button>
                    <span>{item.count}</span>
                    <button onclick={() => addToEncounter(item.monster.id, 1)}>+</button>
                  </div>
                </div>
              {/each}
            {/if}
          </div>

          <div class="spawn-options">
            <label class="check-row">
              <input type="checkbox" bind:checked={rollHp} />
              <span>Tirar HP aleatorio por fórmula</span>
            </label>
            <label class="check-row">
              <input type="checkbox" bind:checked={patrolInitiative} />
              <span>Iniciativa por Patrulla (compartida)</span>
            </label>
            {#if isGm}
              <label class="layer-row">
                <span>Capa de despliegue:</span>
                <select bind:value={spawnLayer}>
                  {#each LAYER_MENU_ORDER as l (l.id)}
                    <option value={l.id}>{l.icon} {l.label}</option>
                  {/each}
                </select>
              </label>
            {/if}
          </div>

          <button
            class="deploy-btn"
            disabled={encounterList.length === 0}
            onclick={handleDeployEncounter}
          >
            ⚔ Desplegar Encuentro ({encounterStats.totalMonsters})
          </button>
        </aside>
      </div>
    {:else}
      <!-- Vista Creador / Editor de Bestia o PNJ -->
      <div class="editor-body">
        <div class="editor-top">
          <button
            class="avatar-picker"
            onclick={() => avatarInputEl?.click()}
            title="Subir imagen"
          >
            {#if sanitizeMediaUrl(editAvatar)}
              <img src={sanitizeMediaUrl(editAvatar)} alt={editName} referrerpolicy="no-referrer" />
            {:else}
              <span style:background={editColor}>{editName.slice(0, 2).toUpperCase()}</span>
            {/if}
          </button>
          <input
            type="file"
            accept="image/*"
            class="hidden-file"
            bind:this={avatarInputEl}
            onchange={handleAvatarUpload}
          />

          <div class="editor-grid-top">
            <label class="field">
              <span>Nombre</span>
              <input type="text" bind:value={editName} />
            </label>
            <label class="field">
              <span>Tipo</span>
              <select bind:value={editType}>
                {#each CREATURE_TYPES as t}
                  <option value={t}>{t}</option>
                {/each}
              </select>
            </label>
            <label class="field">
              <span>VD (Desafío)</span>
              <select
                value={editCr}
                onchange={(e) => handleCrChange((e.target as HTMLSelectElement).value)}
              >
                {#each Object.keys(CR_XP_MAP) as crKey}
                  <option value={crKey}>VD {crKey}</option>
                {/each}
              </select>
            </label>
            <label class="field">
              <span>PX</span>
              <input type="number" bind:value={editXp} />
            </label>
            <label class="field">
              <span>Tamaño</span>
              <select bind:value={editSize}>
                <option value={1}>1x1 (Pequeño/Mediano)</option>
                <option value={2}>2x2 (Grande)</option>
                <option value={3}>3x3 (Enorme)</option>
                <option value={4}>4x4 (Gargantuesco)</option>
              </select>
            </label>
            <label class="field">
              <span>Color</span>
              <input type="color" class="color-in" bind:value={editColor} />
            </label>
          </div>
        </div>

        <div class="vitals-row">
          <label class="field">
            <span>CA</span>
            <input type="number" bind:value={editAc} />
          </label>
          <label class="field">
            <span>HP Promedio</span>
            <input type="number" min="1" bind:value={editHpAvg} />
          </label>
          <label class="field">
            <span>Fórmula HP</span>
            <input type="text" placeholder="Ej. 4d8+4" bind:value={editHpFormula} />
          </label>
          <label class="field">
            <span>Velocidad (ft)</span>
            <input type="number" bind:value={editSpeed} />
          </label>
          <label class="field">
            <span>Visión Oscura (ft)</span>
            <input type="number" step="30" min="0" bind:value={editDarkvision} />
          </label>
        </div>

        <div class="stats-row">
          <label class="field"><span>FUE</span><input type="number" bind:value={editStr} /></label>
          <label class="field"><span>DES</span><input type="number" bind:value={editDex} /></label>
          <label class="field"><span>CON</span><input type="number" bind:value={editCon} /></label>
          <label class="field"><span>INT</span><input type="number" bind:value={editInt} /></label>
          <label class="field"><span>SAB</span><input type="number" bind:value={editWis} /></label>
          <label class="field"><span>CAR</span><input type="number" bind:value={editCha} /></label>
        </div>

        <label class="field">
          <span>Rasgos Pasivos, Resistencias e Inmunidades</span>
          <textarea
            rows="2"
            bind:value={editTraits}
            placeholder="Ej. Tácticas de Manada, Resistente a Fuego..."
          ></textarea>
        </label>

        <div class="actions-section">
          <div class="pane-title">Acciones, Multiataques y Habilidades con Recarga</div>
          <div class="act-list">
            {#each editActions as act (act.id)}
              <div class="act-chip-row">
                <div class="act-desc">
                  <strong>{act.name}</strong>
                  <span>
                    +{act.attack_bonus} · {act.damage_formula}
                    {#if (act.multiattack_reps ?? 0) > 0}
                      · <em>Multiataque ×{act.multiattack_reps}</em>
                    {/if}
                    {#if act.recharge}
                      · <em>Recarga {act.recharge}</em>
                    {/if}
                  </span>
                </div>
                <button class="btn-sm danger-ghost" onclick={() => removeEditorAction(act.id)}>
                  ✕
                </button>
              </div>
            {/each}
          </div>

          <div class="new-act-bar">
            <input type="text" placeholder="Nombre acción" bind:value={newActName} />
            <input
              type="number"
              class="w-sm"
              bind:value={newActBonus}
              title="Bono de ataque"
            />
            <input
              type="text"
              class="w-md"
              placeholder="Daño (2d6+3)"
              bind:value={newActDamage}
            />
            <select class="w-md" bind:value={newActMulti} title="Incluir en Multiataque">
              <option value={0}>Sin Multiataque</option>
              <option value={1}>Multi ×1</option>
              <option value={2}>Multi ×2</option>
              <option value={3}>Multi ×3</option>
            </select>
            <select class="w-md" bind:value={newActRecharge} title="Recarga en 1d6">
              <option value="">Sin Recarga</option>
              <option value="5-6">Recarga 5-6</option>
              <option value="6">Recarga 6</option>
              <option value="4-6">Recarga 4-6</option>
            </select>
            <button class="btn-sm primary" onclick={addEditorAction}>+ Añadir</button>
          </div>
        </div>

        <div class="editor-footer">
          <button class="btn-sm secondary" onclick={() => (view = 'browse')}>Volver</button>
          <button class="deploy-btn" onclick={handleSaveEditor}>Guardar en Bestiario</button>
        </div>
      </div>
    {/if}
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
    z-index: 110;
    padding: 1rem;
  }

  .bestiary-modal {
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 12px;
    width: 100%;
    max-width: 920px;
    height: 86vh;
    display: flex;
    flex-direction: column;
    box-shadow: 0 24px 55px rgba(0, 0, 0, 0.8);
    overflow: hidden;
  }

  .modal-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.7rem 1rem;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
  }

  .header-tabs {
    display: flex;
    gap: 0.5rem;
  }

  .tab-pill {
    background: #1e293b;
    color: #cbd5e1;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.38rem 0.8rem;
    font-size: 0.82rem;
    font-weight: 600;
    cursor: pointer;
  }
  .tab-pill.active {
    background: #2563eb;
    border-color: #3b82f6;
    color: white;
  }

  .close-btn {
    background: transparent;
    border: none;
    color: #94a3b8;
    font-size: 1.15rem;
    cursor: pointer;
  }

  .browse-layout {
    display: flex;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .catalog-pane {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    border-right: 1px solid #1e293b;
  }

  .filter-bar {
    display: flex;
    gap: 0.5rem;
    padding: 0.7rem;
    border-bottom: 1px solid #1e293b;
  }
  .filter-bar input {
    flex: 1;
  }
  .filter-bar select {
    width: 165px;
  }

  .monster-list {
    flex: 1;
    overflow-y: auto;
    padding: 0.7rem;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
  }

  .monster-card {
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.6rem 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  .monster-main {
    display: flex;
    gap: 0.65rem;
    align-items: flex-start;
  }

  .m-avatar,
  .m-dot {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    flex-shrink: 0;
    object-fit: cover;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    font-size: 0.78rem;
    color: white;
    border: 2px solid #cbd5e1;
  }

  .m-info {
    flex: 1;
    min-width: 0;
  }

  .m-title-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
  }

  .cr-badge {
    font-size: 0.72rem;
    background: #0f172a;
    color: #38bdf8;
    padding: 0.12rem 0.45rem;
    border-radius: 4px;
    font-family: monospace;
  }

  .m-sub {
    font-size: 0.76rem;
    color: #94a3b8;
    margin-top: 0.15rem;
  }

  .m-traits {
    font-size: 0.74rem;
    color: #cbd5e1;
    margin-top: 0.2rem;
    font-style: italic;
  }

  .monster-actions {
    display: flex;
    gap: 0.35rem;
    flex-wrap: wrap;
  }

  .encounter-pane {
    width: 310px;
    background: #0b1120;
    padding: 0.8rem;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }

  .pane-title {
    font-size: 0.76rem;
    text-transform: uppercase;
    font-weight: 700;
    color: #94a3b8;
    letter-spacing: 0.04em;
  }

  .party-config {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.5rem;
  }
  .party-config label {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    font-size: 0.74rem;
    color: #cbd5e1;
  }

  .difficulty-box {
    border-radius: 8px;
    padding: 0.55rem 0.65rem;
    border: 1px solid #334155;
    background: #1e293b;
  }
  .difficulty-box.easy {
    border-color: #22c55e;
    color: #86efac;
  }
  .difficulty-box.medium {
    border-color: #eab308;
    color: #fde047;
  }
  .difficulty-box.hard {
    border-color: #f97316;
    color: #fdba74;
  }
  .difficulty-box.deadly {
    border-color: #ef4444;
    color: #fca5a5;
  }

  .diff-top {
    display: flex;
    justify-content: space-between;
    font-size: 0.85rem;
  }
  .diff-xp {
    display: flex;
    justify-content: space-between;
    font-size: 0.72rem;
    color: #94a3b8;
    margin-top: 0.25rem;
  }

  .encounter-items {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }

  .empty-msg {
    font-size: 0.78rem;
    color: #64748b;
    line-height: 1.4;
    padding: 0.5rem 0;
  }

  .enc-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.4rem 0.55rem;
  }

  .enc-name {
    display: flex;
    flex-direction: column;
    font-size: 0.8rem;
  }
  .enc-name span {
    font-size: 0.7rem;
    color: #94a3b8;
  }

  .enc-qty {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .enc-qty button {
    background: #0f172a;
    color: white;
    border: 1px solid #334155;
    border-radius: 4px;
    width: 24px;
    height: 24px;
    cursor: pointer;
  }

  .spawn-options {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    border-top: 1px solid #1e293b;
    padding-top: 0.55rem;
    font-size: 0.78rem;
    color: #cbd5e1;
  }

  .check-row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    cursor: pointer;
  }

  .layer-row {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  .deploy-btn {
    background: #2563eb;
    color: white;
    border: none;
    border-radius: 6px;
    padding: 0.55rem 1rem;
    font-weight: 700;
    cursor: pointer;
    font-size: 0.84rem;
  }
  .deploy-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  /* Editor */
  .editor-body {
    flex: 1;
    overflow-y: auto;
    padding: 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.85rem;
  }

  .editor-top {
    display: flex;
    gap: 0.85rem;
    align-items: center;
  }

  .avatar-picker {
    width: 64px;
    height: 64px;
    border-radius: 50%;
    border: 2px solid #475569;
    padding: 0;
    overflow: hidden;
    cursor: pointer;
    background: #1e293b;
    flex-shrink: 0;
  }
  .avatar-picker img,
  .avatar-picker span {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: flex;
    align-items: center;
    justify-content: center;
    color: white;
    font-weight: 700;
  }

  .editor-grid-top {
    flex: 1;
    display: grid;
    grid-template-columns: 2fr 1.3fr 1fr 0.9fr 1.4fr 0.6fr;
    gap: 0.5rem;
  }

  .vitals-row {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 0.5rem;
  }

  .stats-row {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 0.5rem;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 0.22rem;
    font-size: 0.74rem;
    color: #94a3b8;
  }

  .color-in {
    height: 32px;
    width: 100%;
    padding: 0;
    border: 1px solid #334155;
    border-radius: 6px;
    background: transparent;
    cursor: pointer;
  }

  .actions-section {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .act-list {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .act-chip-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.4rem 0.65rem;
    font-size: 0.8rem;
  }
  .act-desc {
    display: flex;
    gap: 0.6rem;
    align-items: center;
  }
  .act-desc span {
    color: #94a3b8;
    font-size: 0.76rem;
  }

  .new-act-bar {
    display: flex;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .new-act-bar input:first-child {
    flex: 1;
    min-width: 140px;
  }
  .w-sm {
    width: 65px !important;
  }
  .w-md {
    width: 125px !important;
  }

  .editor-footer {
    display: flex;
    justify-content: flex-end;
    gap: 0.6rem;
    margin-top: auto;
    padding-top: 0.5rem;
    border-top: 1px solid #1e293b;
  }

  .btn-sm {
    padding: 0.28rem 0.55rem;
    border-radius: 5px;
    font-size: 0.75rem;
    font-weight: 600;
    cursor: pointer;
    border: 1px solid transparent;
  }
  .btn-sm.primary {
    background: #2563eb;
    color: white;
  }
  .btn-sm.secondary {
    background: #334155;
    color: #f8fafc;
  }
  .btn-sm.ghost {
    background: transparent;
    border-color: #475569;
    color: #cbd5e1;
  }
  .btn-sm.danger-ghost {
    background: transparent;
    border-color: #ef4444;
    color: #fca5a5;
  }

  .hidden-file {
    display: none;
  }

  input[type='text'],
  input[type='number'],
  select,
  textarea {
    background: #1e293b;
    border: 1px solid #334155;
    color: #f8fafc;
    padding: 0.34rem 0.5rem;
    border-radius: 6px;
    font-size: 0.8rem;
    width: 100%;
    font-family: inherit;
  }
</style>
