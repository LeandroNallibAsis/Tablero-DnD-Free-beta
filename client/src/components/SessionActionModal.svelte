<script lang="ts">
  import { onMount } from 'svelte';
  import type { Token } from '../lib/protocol';

  interface Props {
    mode: 'hp' | 'rest' | 'xp';
    tokens: Token[];
    selectedIds: string[];
    onClose: () => void;
    onGroupHpAdjust: (tokenIds: string[], delta: number) => void;
    onGroupRest: (kind: 'short' | 'long', tokenIds: string[]) => void;
    onAwardXp: (tokenIds: string[], xpEach: number, reason: string) => void;
  }

  let {
    mode,
    tokens,
    selectedIds,
    onClose,
    onGroupHpAdjust,
    onGroupRest,
    onAwardXp,
  }: Props = $props();

  let targetGroup = $state<'selected' | 'players' | 'rivals' | 'custom'>('players');
  let customIds = $state<string[]>([]);
  let hpAmount = $state(10);
  let xpAmount = $state(100);
  let xpReason = $state('');

  onMount(() => {
    if (selectedIds.length > 0) {
      targetGroup = 'selected';
      customIds = [...selectedIds];
    }
  });

  const resolvedIds = $derived.by(() => {
    if (targetGroup === 'selected' && selectedIds.length > 0) return selectedIds;
    if (targetGroup === 'players') {
      return tokens.filter((t) => (t.team ?? 'players') === 'players').map((t) => t.id);
    }
    if (targetGroup === 'rivals') {
      return tokens.filter((t) => t.team === 'rivals' || t.layer === 'rivals').map((t) => t.id);
    }
    return customIds;
  });

  function toggleCustom(id: string) {
    targetGroup = 'custom';
    customIds = customIds.includes(id)
      ? customIds.filter((x) => x !== id)
      : [...customIds, id];
  }

  const title = $derived(
    mode === 'hp'
      ? '❤️‍🩹 Aplicar daño o curación grupal'
      : mode === 'rest'
        ? '🌙 Descanso grupal (5e)'
        : '⭐ Repartir experiencia (PX)'
  );
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="session-modal"
    role="dialog"
    aria-modal="true"
    aria-label={title}
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-head">
      <h3>{title}</h3>
      <button type="button" class="close-btn" onclick={onClose}>✕</button>
    </header>

    <div class="modal-body">
      <div class="target-tabs">
        {#if selectedIds.length > 0}
          <button
            type="button"
            class:active={targetGroup === 'selected'}
            onclick={() => (targetGroup = 'selected')}
          >
            Seleccionados ({selectedIds.length})
          </button>
        {/if}
        <button
          type="button"
          class:active={targetGroup === 'players'}
          onclick={() => (targetGroup = 'players')}
        >
          Jugadores
        </button>
        {#if mode === 'hp'}
          <button
            type="button"
            class:active={targetGroup === 'rivals'}
            onclick={() => (targetGroup = 'rivals')}
          >
            Rivales
          </button>
        {/if}
        <button
          type="button"
          class:active={targetGroup === 'custom'}
          onclick={() => (targetGroup = 'custom')}
        >
          Elegir ({customIds.length})
        </button>
      </div>

      <div class="token-checklist">
        {#each tokens as tok (tok.id)}
          {@const checked = resolvedIds.includes(tok.id)}
          <label class="tok-chip" class:checked>
            <input
              type="checkbox"
              {checked}
              onchange={() => {
                if (targetGroup !== 'custom') {
                  customIds = [...resolvedIds];
                }
                toggleCustom(tok.id);
              }}
            />
            <span class="dot" style="background: {tok.color}"></span>
            <span>{tok.label}</span>
            <small>{tok.hp}/{tok.max_hp}</small>
          </label>
        {/each}
      </div>

      {#if mode === 'hp'}
        <label class="field-row">
          <span>Cantidad de PG</span>
          <input type="number" min="1" bind:value={hpAmount} />
        </label>
        <div class="actions-row">
          <button
            type="button"
            class="btn-dmg"
            disabled={resolvedIds.length === 0 || hpAmount <= 0}
            onclick={() => {
              onGroupHpAdjust(resolvedIds, -Math.abs(Math.round(hpAmount)));
              onClose();
            }}
          >
            💥 Aplicar -{Math.abs(Math.round(hpAmount))} Daño
          </button>
          <button
            type="button"
            class="btn-heal"
            disabled={resolvedIds.length === 0 || hpAmount <= 0}
            onclick={() => {
              onGroupHpAdjust(resolvedIds, Math.abs(Math.round(hpAmount)));
              onClose();
            }}
          >
            💚 Curar +{Math.abs(Math.round(hpAmount))} PG
          </button>
        </div>
      {:else if mode === 'rest'}
        <p class="hint">
          El descanso corto gasta 1 dado de golpe (si faltan PG) y recarga recursos cortos / pacto. El
          descanso largo restaura PG máximos, espacios de conjuro, salvaciones de muerte y todos los recursos.
        </p>
        <div class="actions-row">
          <button
            type="button"
            class="btn-short"
            disabled={resolvedIds.length === 0}
            onclick={() => {
              onGroupRest('short', resolvedIds);
              onClose();
            }}
          >
            ⛺ Descanso Corto (1 h)
          </button>
          <button
            type="button"
            class="btn-long"
            disabled={resolvedIds.length === 0}
            onclick={() => {
              onGroupRest('long', resolvedIds);
              onClose();
            }}
          >
            🌙 Descanso Largo (8 h)
          </button>
        </div>
      {:else}
        <label class="field-row">
          <span>PX por personaje</span>
          <input type="number" min="1" step="25" bind:value={xpAmount} />
        </label>
        <label class="field-row">
          <span>Motivo (opcional)</span>
          <input type="text" bind:value={xpReason} placeholder="Ej. Derrotar goblins, misión..." />
        </label>
        <div class="actions-row">
          <button
            type="button"
            class="btn-long"
            disabled={resolvedIds.length === 0 || xpAmount <= 0}
            onclick={() => {
              onAwardXp(resolvedIds, Math.max(1, Math.round(xpAmount)), xpReason.trim());
              onClose();
            }}
          >
            ⭐ Repartir {Math.max(1, Math.round(xpAmount))} PX ({resolvedIds.length})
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
    background: rgba(2, 6, 23, 0.72);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 120;
    padding: 1rem;
  }
  .session-modal {
    width: 100%;
    max-width: 470px;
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
    gap: 0.75rem;
  }
  .target-tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }
  .target-tabs button {
    background: #1e293b;
    border: 1px solid #334155;
    color: #cbd5e1;
    border-radius: 6px;
    padding: 0.32rem 0.6rem;
    font-size: 0.78rem;
    cursor: pointer;
  }
  .target-tabs button.active {
    background: #2563eb;
    border-color: #3b82f6;
    color: #fff;
  }
  .token-checklist {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    max-height: 165px;
    overflow-y: auto;
    padding: 0.45rem;
    background: #020617;
    border: 1px solid #1e293b;
    border-radius: 8px;
  }
  .tok-chip {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.25rem 0.5rem;
    border-radius: 6px;
    background: #1e293b;
    border: 1px solid #334155;
    font-size: 0.78rem;
    cursor: pointer;
  }
  .tok-chip.checked {
    border-color: #38bdf8;
    background: rgba(14, 165, 233, 0.16);
  }
  .tok-chip small {
    color: #94a3b8;
    font-size: 0.7rem;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }
  .field-row {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.8rem;
    color: #cbd5e1;
  }
  .field-row input {
    background: #020617;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #f8fafc;
    padding: 0.45rem 0.6rem;
    font-size: 0.85rem;
  }
  .hint {
    margin: 0;
    font-size: 0.78rem;
    color: #94a3b8;
    line-height: 1.4;
  }
  .actions-row {
    display: flex;
    gap: 0.5rem;
  }
  .actions-row button {
    flex: 1;
    border: none;
    border-radius: 8px;
    padding: 0.55rem 0.75rem;
    font-weight: 600;
    font-size: 0.84rem;
    cursor: pointer;
    color: #fff;
  }
  .actions-row button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .btn-dmg {
    background: #dc2626;
  }
  .btn-heal {
    background: #16a34a;
  }
  .btn-short {
    background: #d97706;
  }
  .btn-long {
    background: #2563eb;
  }
</style>
