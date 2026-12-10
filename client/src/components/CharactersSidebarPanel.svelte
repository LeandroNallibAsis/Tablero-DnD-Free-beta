<script lang="ts">
  import { abilityMod } from '../lib/dnd5e';
  import type { Token } from '../lib/protocol';
  import { sanitizeMediaUrl } from '../lib/security';

  interface Props {
    tokens: Token[];
    selectedTokenId: string | null;
    activeTurnId: string | null;
    onSelectToken: (id: string) => void;
    onOpenSheet?: (id: string) => void;
  }

  let {
    tokens,
    selectedTokenId,
    activeTurnId,
    onSelectToken,
    onOpenSheet,
  }: Props = $props();

  type RoleFilter = 'all' | 'party' | 'rivals';
  let searchQuery = $state('');
  let roleFilter = $state<RoleFilter>('all');

  const ABILITIES = [
    { key: 'str', label: 'FUE' },
    { key: 'dex', label: 'DES' },
    { key: 'con', label: 'CON' },
    { key: 'int', label: 'INT' },
    { key: 'wis', label: 'SAB' },
    { key: 'cha', label: 'CAR' },
  ] as const;

  type RoleClass = 'gm' | 'rival' | 'ally' | 'neutral' | 'pc';
  interface RoleClassification {
    label: string;
    cls: RoleClass;
    isRival: boolean;
  }

  function classifyTokenRole(t: Token): RoleClassification {
    if (t.layer === 'gm') return { label: 'DM', cls: 'gm', isRival: false };
    if (t.layer === 'rivals') return { label: 'Rival', cls: 'rival', isRival: true };
    if (t.team === 'rivals') return { label: 'Rival', cls: 'rival', isRival: true };
    if (t.team === 'allies') return { label: 'Aliado', cls: 'ally', isRival: false };
    if (t.team === 'neutral') return { label: 'Neutral', cls: 'neutral', isRival: false };
    return { label: 'PJ', cls: 'pc', isRival: false };
  }

  const partyCount = $derived(tokens.filter((t) => !classifyTokenRole(t).isRival).length);
  const rivalsCount = $derived(tokens.filter((t) => classifyTokenRole(t).isRival).length);

  const filteredTokens = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    const list = tokens.filter((t) => {
      const role = classifyTokenRole(t);
      if (roleFilter === 'party' && role.isRival) return false;
      if (roleFilter === 'rivals' && !role.isRival) return false;
      if (!q) return true;
      const subtitle = formatSubtitle(t).toLowerCase();
      return t.label.toLowerCase().includes(q) || subtitle.includes(q);
    });

    // Prioritize active turn first, then non-rivals (PJ/Aliado/Neutral/DM), then rivals alphabetically
    return [...list].sort((a, b) => {
      if (a.id === activeTurnId && b.id !== activeTurnId) return -1;
      if (b.id === activeTurnId && a.id !== activeTurnId) return 1;
      const aRank = classifyTokenRole(a).isRival ? 1 : 0;
      const bRank = classifyTokenRole(b).isRival ? 1 : 0;
      if (aRank !== bRank) return aRank - bRank;
      return a.label.localeCompare(b.label);
    });
  });

  function formatMod(score: number): string {
    const mod = abilityMod(score);
    return mod >= 0 ? `+${mod}` : `${mod}`;
  }

  function formatSubtitle(token: Token): string {
    const s = token.sheet;
    if (!s) return '';

    const parts: string[] = [];
    if (typeof s.level === 'number' && s.level > 0 && s.class_name?.trim()) {
      parts.push(`Nv. ${s.level} ${s.class_name.trim()}`);
    } else if (s.class_name?.trim()) {
      parts.push(s.class_name.trim());
    }

    if (s.race?.trim()) {
      parts.push(s.race.trim());
    }

    if (parts.length > 0) {
      return parts.join(' · ');
    }

    return (s.race_class ?? '').trim();
  }

  function getInitials(label: string): string {
    const clean = label.trim();
    if (!clean) return '?';
    const words = clean.split(/\s+/);
    if (words.length >= 2) {
      return `${words[0][0]}${words[1][0]}`.toUpperCase();
    }
    return clean.slice(0, 2).toUpperCase();
  }

  function getHpPct(hp: number, maxHp: number): number {
    if (maxHp <= 0) return 0;
    return Math.max(0, Math.min(100, (hp / maxHp) * 100));
  }

  function hasAbilityScores(token: Token): boolean {
    const s = token.sheet;
    if (!s) return false;
    return (
      typeof s.str === 'number' &&
      typeof s.dex === 'number' &&
      typeof s.con === 'number' &&
      typeof s.int === 'number' &&
      typeof s.wis === 'number' &&
      typeof s.cha === 'number'
    );
  }
</script>

<div class="characters-panel">
  <div class="characters-toolbar">
    <div class="search-row">
      <input
        type="search"
        class="characters-search"
        placeholder="Buscar personaje o criatura..."
        bind:value={searchQuery}
        aria-label="Buscar personaje o criatura"
      />
      <span class="characters-count" title="Personajes y criaturas visibles en escena">
        {filteredTokens.length}
      </span>
    </div>
    <div class="role-filter-row" role="group" aria-label="Filtrar por bando">
      <button
        type="button"
        class="role-filter-btn"
        class:active={roleFilter === 'all'}
        aria-pressed={roleFilter === 'all'}
        onclick={() => (roleFilter = 'all')}
      >
        Todos ({tokens.length})
      </button>
      <button
        type="button"
        class="role-filter-btn"
        class:active={roleFilter === 'party'}
        aria-pressed={roleFilter === 'party'}
        onclick={() => (roleFilter = 'party')}
      >
        Grupo ({partyCount})
      </button>
      <button
        type="button"
        class="role-filter-btn"
        class:active={roleFilter === 'rivals'}
        aria-pressed={roleFilter === 'rivals'}
        onclick={() => (roleFilter = 'rivals')}
      >
        Rivales ({rivalsCount})
      </button>
    </div>
  </div>

  <div class="characters-list">
    {#if filteredTokens.length === 0}
      <div class="characters-empty">
        {#if tokens.length === 0}
          No hay personajes ni criaturas en esta escena.
        {:else}
          Sin coincidencias para el filtro actual.
        {/if}
      </div>
    {:else}
      {#each filteredTokens as token (token.id)}
        {@const subtitle = formatSubtitle(token)}
        {@const hpPct = getHpPct(token.hp, token.max_hp)}
        {@const isActiveTurn = token.id === activeTurnId}
        {@const isSelected = token.id === selectedTokenId}
        {@const isDefeated = token.hp <= 0}
        {@const roleTag = classifyTokenRole(token)}
        {@const hasConditions =
          (token.conditions?.length ?? 0) > 0 || (token.timed_effects?.length ?? 0) > 0}

        <div
          class="char-card"
          class:active-turn={isActiveTurn}
          class:selected={isSelected}
          class:defeated={isDefeated}
          class:role-rival={roleTag.cls === 'rival'}
          class:role-ally={roleTag.cls === 'ally'}
        >
          <button
            type="button"
            class="char-select-area"
            aria-pressed={isSelected}
            aria-label={`Seleccionar ${token.label}`}
            onclick={() => onSelectToken(token.id)}
          >
            <div class="char-top" class:has-sheet-btn={Boolean(onOpenSheet)}>
              <div class="char-avatar-wrap" class:turn-ring={isActiveTurn}>
                {#if sanitizeMediaUrl(token.avatar)}
                  <img
                    src={sanitizeMediaUrl(token.avatar)}
                    alt={token.label}
                    class="char-avatar"
                    referrerpolicy="no-referrer"
                  />
                {:else}
                  <span class="char-avatar-fallback" style:background={token.color}>
                    {getInitials(token.label)}
                  </span>
                {/if}
              </div>

              <div class="char-identity">
                <div class="char-name-row">
                  <strong class="char-name" title={token.label}>{token.label}</strong>
                  <span class={`char-badge ${roleTag.cls}`}>{roleTag.label}</span>
                  {#if isDefeated}
                    <span class="char-badge defeated-badge" title="Sin puntos de golpe">💀 0 PG</span>
                  {/if}
                </div>
                {#if subtitle}
                  <div class="char-subtitle" title={subtitle}>{subtitle}</div>
                {/if}
              </div>

              {#if isActiveTurn}
                <span class="turn-indicator" title="Turno activo">▶ Turno</span>
              {/if}
            </div>

            <div class="char-vitals">
              <div class="char-hp-row">
                <span class="hp-label">
                  PG <strong>{token.hp}</strong><span class="hp-max">/{token.max_hp}</span>
                  {#if (token.temp_hp ?? 0) > 0}
                    <span class="temp-hp-pill">+{token.temp_hp}</span>
                  {/if}
                </span>
                <div class="char-stat-pills">
                  <span class="stat-pill" title="Clase de Armadura">
                    🛡️ {token.ac}
                  </span>
                  <span class="stat-pill" title="Iniciativa">
                    ⚡ {token.initiative !== null ? token.initiative : '—'}
                  </span>
                  {#if typeof token.sheet?.speed === 'number' && token.sheet.speed > 0}
                    <span class="stat-pill" title="Velocidad">
                      🦶 {token.sheet.speed} ft
                    </span>
                  {/if}
                </div>
              </div>

              <div class="char-hp-bar">
                <div
                  class="char-hp-fill"
                  style:width={`${hpPct}%`}
                  class:warn={hpPct <= 50 && hpPct > 25}
                  class:low={hpPct <= 25}
                ></div>
              </div>
            </div>

            {#if hasAbilityScores(token)}
              <div class="char-abilities">
                {#each ABILITIES as ab}
                  {@const score = token.sheet[ab.key]}
                  <div class="ability-col">
                    <span class="ab-label">{ab.label}</span>
                    <span class="ab-mod">{formatMod(score)}</span>
                    <span class="ab-score">{score}</span>
                  </div>
                {/each}
              </div>
            {/if}

            {#if hasConditions}
              <div class="char-conditions">
                {#each token.conditions ?? [] as cond}
                  <span class="cond-pill">{cond}</span>
                {/each}
                {#each token.timed_effects ?? [] as eff (eff.id)}
                  <span class="cond-pill timed" title={`${eff.name} (${eff.rounds_left} asaltos)`}>
                    ⏳ {eff.name} ({eff.rounds_left})
                  </span>
                {/each}
              </div>
            {/if}
          </button>

          {#if onOpenSheet}
            <button
              type="button"
              class="char-sheet-btn"
              title="Abrir hoja de personaje"
              aria-label={`Abrir hoja de ${token.label}`}
              onclick={() => onOpenSheet(token.id)}
            >
              📜
            </button>
          {/if}
        </div>
      {/each}
    {/if}
  </div>
</div>

<style>
  .characters-panel {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .characters-toolbar {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    padding: 0.5rem 0.6rem;
    border-bottom: 1px solid #1e293b;
    background: #0b1120;
  }

  .search-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }

  .role-filter-row {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.25rem;
  }

  .role-filter-btn {
    background: #0f172a;
    border: 1px solid #243044;
    color: #94a3b8;
    border-radius: 5px;
    padding: 0.18rem 0.35rem;
    font-size: 0.7rem;
    font-weight: 600;
    cursor: pointer;
    transition: background 0.12s ease, color 0.12s ease, border-color 0.12s ease;
  }
  .role-filter-btn:hover {
    color: #e2e8f0;
    border-color: #334155;
  }
  .role-filter-btn.active {
    background: #1d4ed8;
    border-color: #3b82f6;
    color: #ffffff;
  }

  .characters-search {
    flex: 1;
    min-width: 0;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #e2e8f0;
    padding: 0.3rem 0.5rem;
    font-size: 0.78rem;
  }
  .characters-search::placeholder {
    color: #64748b;
  }
  .characters-search:focus {
    outline: none;
    border-color: #3b82f6;
  }

  .characters-count {
    font-size: 0.72rem;
    font-weight: 700;
    color: #94a3b8;
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 999px;
    padding: 0.15rem 0.45rem;
    flex-shrink: 0;
  }

  .characters-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0.6rem;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
    scrollbar-width: thin;
  }

  .characters-empty {
    text-align: center;
    color: #64748b;
    font-size: 0.8rem;
    padding: 1.5rem 0.75rem;
  }

  .char-card {
    position: relative;
    background: #172033;
    border: 1px solid #293548;
    border-radius: 9px;
    transition: border-color 0.15s ease, background 0.15s ease, box-shadow 0.15s ease;
  }
  .char-card:hover {
    border-color: #475569;
    background: #1b273d;
  }
  .char-card.role-rival {
    border-left: 3px solid rgba(239, 68, 68, 0.45);
  }
  .char-card.role-ally {
    border-left: 3px solid rgba(34, 197, 94, 0.45);
  }
  .char-card.active-turn {
    border-color: #22d3ee;
    box-shadow: inset 3px 0 0 #22d3ee, 0 0 0 1px rgba(34, 211, 238, 0.35);
    background: #12263c;
  }
  .char-card.selected {
    border-color: #facc15;
    box-shadow: 0 0 0 1px rgba(250, 204, 21, 0.35);
  }
  .char-card.selected.active-turn {
    border-color: #facc15;
    box-shadow: inset 3px 0 0 #22d3ee, 0 0 0 1px rgba(250, 204, 21, 0.45);
    background: #12263c;
  }
  .char-card.defeated {
    border-color: rgba(239, 68, 68, 0.38);
    background: #141926;
  }
  .char-card.defeated .char-avatar-wrap {
    filter: grayscale(0.8);
    opacity: 0.62;
  }
  .char-card.defeated .char-name {
    color: #94a3b8;
  }
  .char-card.defeated .hp-label strong {
    color: #f87171;
  }

  .char-select-area {
    width: 100%;
    background: transparent;
    border: none;
    color: inherit;
    font: inherit;
    text-align: left;
    padding: 0.55rem 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    cursor: pointer;
    border-radius: 8px;
  }
  .char-select-area:focus-visible {
    outline: 2px solid #3b82f6;
    outline-offset: -2px;
  }

  .char-top {
    display: flex;
    align-items: center;
    gap: 0.55rem;
  }
  .char-top.has-sheet-btn {
    padding-right: 1.85rem;
  }

  .char-avatar-wrap {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    flex-shrink: 0;
    overflow: hidden;
    border: 2px solid #334155;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #0f172a;
  }
  .char-avatar-wrap.turn-ring {
    border-color: #22d3ee;
    box-shadow: 0 0 8px rgba(34, 211, 238, 0.45);
  }

  .char-avatar {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .char-avatar-fallback {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 0.78rem;
    font-weight: 700;
    color: #ffffff;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.55);
  }

  .char-identity {
    flex: 1;
    min-width: 0;
  }

  .char-name-row {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }

  .char-name {
    font-size: 0.86rem;
    font-weight: 700;
    color: #f1f5f9;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .char-badge {
    font-size: 0.62rem;
    font-weight: 700;
    padding: 0.05rem 0.3rem;
    border-radius: 4px;
    flex-shrink: 0;
    text-transform: uppercase;
    letter-spacing: 0.02em;
  }
  .char-badge.gm {
    background: #7e22ce;
    color: #f3e8ff;
  }
  .char-badge.rival {
    background: #7f1d1d;
    color: #fecaca;
  }
  .char-badge.ally {
    background: #14532d;
    color: #bbf7d0;
  }
  .char-badge.neutral {
    background: #334155;
    color: #cbd5e1;
  }
  .char-badge.pc {
    background: #1e3a8a;
    color: #bfdbfe;
  }
  .char-badge.defeated-badge {
    background: rgba(127, 29, 29, 0.85);
    color: #fca5a5;
    border: 1px solid rgba(239, 68, 68, 0.45);
  }

  .char-subtitle {
    font-size: 0.72rem;
    color: #94a3b8;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 0.05rem;
  }

  .turn-indicator {
    font-size: 0.66rem;
    font-weight: 700;
    color: #083344;
    background: #22d3ee;
    padding: 0.1rem 0.38rem;
    border-radius: 999px;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .char-sheet-btn {
    position: absolute;
    top: 0.55rem;
    right: 0.6rem;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 5px;
    color: #cbd5e1;
    padding: 0.22rem 0.34rem;
    font-size: 0.74rem;
    cursor: pointer;
    line-height: 1;
  }
  .char-sheet-btn:hover {
    background: #334155;
    color: #ffffff;
  }
  .char-sheet-btn:focus-visible {
    outline: 2px solid #3b82f6;
    outline-offset: 1px;
  }

  .char-vitals {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    padding: 0.35rem 0.42rem;
    border-radius: 6px;
    background: rgba(11, 17, 32, 0.42);
    border: 1px solid rgba(51, 65, 85, 0.45);
  }

  .char-hp-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.4rem;
    flex-wrap: wrap;
  }

  .hp-label {
    font-size: 0.75rem;
    color: #cbd5e1;
    display: inline-flex;
    align-items: baseline;
    gap: 0.18rem;
  }
  .hp-label strong {
    color: #f8fafc;
    font-size: 0.8rem;
  }
  .hp-max {
    color: #94a3b8;
    font-size: 0.72rem;
  }
  .temp-hp-pill {
    font-size: 0.68rem;
    font-weight: 700;
    color: #38bdf8;
    background: rgba(56, 189, 248, 0.15);
    padding: 0 0.25rem;
    border-radius: 4px;
    margin-left: 0.15rem;
  }

  .char-stat-pills {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    flex-wrap: wrap;
  }

  .stat-pill {
    font-size: 0.7rem;
    font-weight: 600;
    color: #cbd5e1;
    background: #0f172a;
    border: 1px solid #293548;
    border-radius: 5px;
    padding: 0.08rem 0.32rem;
    white-space: nowrap;
  }

  .char-hp-bar {
    height: 6px;
    background: #0b1120;
    border-radius: 999px;
    overflow: hidden;
  }

  .char-hp-fill {
    height: 100%;
    background: #22c55e;
    transition: width 0.2s ease;
  }
  .char-hp-fill.warn {
    background: #f59e0b;
  }
  .char-hp-fill.low {
    background: #ef4444;
  }

  .char-abilities {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 0.25rem;
    padding-top: 0.3rem;
    border-top: 1px solid rgba(51, 65, 85, 0.45);
  }

  .ability-col {
    display: flex;
    flex-direction: column;
    align-items: center;
    background: #0f172a;
    border: 1px solid #243044;
    border-radius: 5px;
    padding: 0.2rem 0.1rem;
    line-height: 1.1;
  }

  .ab-label {
    font-size: 0.58rem;
    font-weight: 700;
    color: #64748b;
    letter-spacing: 0.03em;
  }

  .ab-mod {
    font-size: 0.76rem;
    font-weight: 700;
    color: #e2e8f0;
    margin-top: 0.08rem;
  }

  .ab-score {
    font-size: 0.62rem;
    color: #94a3b8;
  }

  .char-conditions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    padding-top: 0.25rem;
    border-top: 1px solid rgba(51, 65, 85, 0.45);
  }

  .cond-pill {
    font-size: 0.66rem;
    font-weight: 600;
    background: #3b1d2e;
    color: #fbcfe8;
    border: 1px solid #831843;
    border-radius: 999px;
    padding: 0.08rem 0.4rem;
  }
  .cond-pill.timed {
    background: #1e293b;
    color: #bae6fd;
    border-color: #0369a1;
  }

  /* Light theme support */
  :global(.layout.light-theme) .characters-toolbar {
    background: #f1f5f9;
    border-bottom-color: #cbd5e1;
  }
  :global(.layout.light-theme) .characters-search {
    background: #ffffff;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  :global(.layout.light-theme) .role-filter-btn {
    background: #ffffff;
    border-color: #cbd5e1;
    color: #475569;
  }
  :global(.layout.light-theme) .role-filter-btn.active {
    background: #2563eb;
    border-color: #1d4ed8;
    color: #ffffff;
  }
  :global(.layout.light-theme) .characters-count {
    background: #e2e8f0;
    border-color: #cbd5e1;
    color: #334155;
  }
  :global(.layout.light-theme) .char-card {
    background: #f8fafc;
    border-color: #cbd5e1;
  }
  :global(.layout.light-theme) .char-card:hover {
    background: #f1f5f9;
    border-color: #94a3b8;
  }
  :global(.layout.light-theme) .char-card.active-turn {
    background: #ecfeff;
    border-color: #06b6d4;
    box-shadow: inset 3px 0 0 #06b6d4, 0 0 0 1px rgba(6, 182, 212, 0.3);
  }
  :global(.layout.light-theme) .char-card.selected {
    border-color: #eab308;
    box-shadow: 0 0 0 1px rgba(234, 179, 8, 0.35);
  }
  :global(.layout.light-theme) .char-card.selected.active-turn {
    background: #ecfeff;
    border-color: #eab308;
    box-shadow: inset 3px 0 0 #06b6d4, 0 0 0 1px rgba(234, 179, 8, 0.45);
  }
  :global(.layout.light-theme) .char-name {
    color: #0f172a;
  }
  :global(.layout.light-theme) .char-subtitle,
  :global(.layout.light-theme) .hp-max,
  :global(.layout.light-theme) .ab-score {
    color: #64748b;
  }
  :global(.layout.light-theme) .hp-label,
  :global(.layout.light-theme) .hp-label strong,
  :global(.layout.light-theme) .ab-mod {
    color: #0f172a;
  }
  :global(.layout.light-theme) .stat-pill,
  :global(.layout.light-theme) .ability-col,
  :global(.layout.light-theme) .char-sheet-btn {
    background: #ffffff;
    border-color: #cbd5e1;
    color: #334155;
  }
  :global(.layout.light-theme) .char-hp-bar {
    background: #e2e8f0;
  }
  :global(.layout.light-theme) .char-vitals {
    background: rgba(226, 232, 240, 0.45);
    border-color: #e2e8f0;
  }
  :global(.layout.light-theme) .char-card.defeated {
    background: #f1f5f9;
    border-color: rgba(239, 68, 68, 0.45);
  }
  :global(.layout.light-theme) .char-card.defeated .char-name {
    color: #64748b;
  }
  :global(.layout.light-theme) .char-card.defeated .hp-label strong {
    color: #dc2626;
  }
  :global(.layout.light-theme) .char-abilities,
  :global(.layout.light-theme) .char-conditions {
    border-top-color: #e2e8f0;
  }
</style>
