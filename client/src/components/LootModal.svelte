<script lang="ts">
  import type { LootItemInput, Token } from '../lib/protocol';

  interface Props {
    tokens: Token[];
    isGm: boolean;
    connected: boolean;
    onClose: () => void;
    onGrantLoot: (payload: {
      token_ids: string[];
      gp: number;
      sp: number;
      cp: number;
      split_coins: boolean;
      items: LootItemInput[];
      source_name: string;
    }) => void;
    onBuyItem: (tokenId: string, name: string, priceGp: number, weight: number) => void;
  }

  let { tokens, isGm, connected, onClose, onGrantLoot, onBuyItem }: Props = $props();

  type TabId = 'loot' | 'shop';
  let tab = $state<TabId>('shop');

  // Reparto de botín (DM)
  let sourceName = $state('Cofre del Tesoro');
  let gp = $state(50);
  let sp = $state(0);
  let cp = $state(0);
  let splitCoins = $state(true);
  let selectedIds = $state<string[]>([]);
  let lootItems = $state<LootItemInput[]>([]);
  let customItemName = $state('');
  let customItemQty = $state(1);
  let customItemWeight = $state(1);

  // Tienda
  let buyerTokenId = $state('');

  const playerTokens = $derived(tokens.filter((t) => t.layer === 'tokens'));
  const activeBuyer = $derived(
    playerTokens.find((t) => t.id === buyerTokenId) ?? playerTokens[0] ?? null
  );

  $effect(() => {
    if (isGm) {
      tab = 'loot';
    }
    if (selectedIds.length === 0 && playerTokens.length > 0) {
      selectedIds = playerTokens.filter((t) => !t.patrol_id).map((t) => t.id);
    }
  });

  const lootPresets: LootItemInput[] = [
    { name: 'Poción de Curación (2d4+2)', quantity: 1, weight: 0.5 },
    { name: 'Gema de 50 PO', quantity: 1, weight: 0.1 },
    { name: 'Pergamino de Conjuro Nv 1', quantity: 1, weight: 0.1 },
    { name: 'Arma Mágica +1', quantity: 1, weight: 3 },
    { name: 'Raciones de Viaje', quantity: 5, weight: 2 },
  ];

  const shopCatalog = [
    { name: 'Poción de Curación (2d4+2)', priceGp: 50, weight: 0.5, cat: 'Consumible' },
    { name: 'Antorcha', priceGp: 1, weight: 1, cat: 'Equipo' },
    { name: 'Cuerda de Cáñamo (50 ft)', priceGp: 1, weight: 10, cat: 'Equipo' },
    { name: 'Raciones (1 día)', priceGp: 1, weight: 2, cat: 'Equipo' },
    { name: 'Herramientas de Ladrón', priceGp: 25, weight: 1, cat: 'Herramienta' },
    { name: 'Escudo (+2 CA)', priceGp: 10, weight: 6, cat: 'Armadura' },
    { name: 'Armadura de Cuero', priceGp: 10, weight: 10, cat: 'Armadura' },
    { name: 'Cota de Mallas', priceGp: 75, weight: 55, cat: 'Armadura' },
    { name: 'Espada Larga', priceGp: 15, weight: 3, cat: 'Arma' },
    { name: 'Arco Largo', priceGp: 50, weight: 2, cat: 'Arma' },
  ];

  function toggleTarget(id: string) {
    if (selectedIds.includes(id)) {
      selectedIds = selectedIds.filter((x) => x !== id);
    } else {
      selectedIds = [...selectedIds, id];
    }
  }

  function addCustomLootItem() {
    if (!customItemName.trim()) return;
    lootItems = [
      ...lootItems,
      {
        name: customItemName.trim(),
        quantity: Math.max(1, Number(customItemQty) || 1),
        weight: Math.max(0, Number(customItemWeight) || 0),
      },
    ];
    customItemName = '';
    customItemQty = 1;
  }

  function sendLoot() {
    if (selectedIds.length === 0) return;
    onGrantLoot({
      token_ids: selectedIds,
      gp: Number(gp) || 0,
      sp: Number(sp) || 0,
      cp: Number(cp) || 0,
      split_coins: splitCoins,
      items: lootItems,
      source_name: sourceName.trim() || 'Botín',
    });
    lootItems = [];
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="loot-modal"
    role="dialog"
    aria-modal="true"
    aria-label="Gestor de Botín y Tienda"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-header">
      <div>
        <h2>💰 Gestor de Botín, Cofres y Tienda</h2>
        <p class="subtitle">
          Repartí oro y objetos entre las fichas del grupo o comprá equipamiento descontando PO automáticamente.
        </p>
      </div>
      <button type="button" class="close-btn" onclick={onClose}>✕</button>
    </header>

    <nav class="tabs">
      {#if isGm}
        <button type="button" class:active={tab === 'loot'} onclick={() => (tab = 'loot')}>
          🎁 Repartir Botín (DM)
        </button>
      {/if}
      <button type="button" class:active={tab === 'shop'} onclick={() => (tab = 'shop')}>
        🛒 Tienda de Aventurero
      </button>
    </nav>

    <div class="modal-body">
      {#if tab === 'loot' && isGm}
        <div class="loot-grid">
          <section class="panel">
            <h3>Tesoro y Monedas</h3>
            <label class="field">
              <span>Origen / Cofre</span>
              <input type="text" bind:value={sourceName} />
            </label>
            <div class="coin-row">
              <label>PO (Oro)<input type="number" bind:value={gp} /></label>
              <label>PP (Plata)<input type="number" bind:value={sp} /></label>
              <label>PC (Cobre)<input type="number" bind:value={cp} /></label>
            </div>
            <label class="check-row">
              <input type="checkbox" bind:checked={splitCoins} />
              <span>Dividir monedas equitativamente entre destinatarios</span>
            </label>

            <h4>Objetos a entregar ({lootItems.length})</h4>
            <div class="preset-chips">
              {#each lootPresets as lp}
                <button
                  type="button"
                  onclick={() => (lootItems = [...lootItems, { ...lp }])}
                >
                  + {lp.name}
                </button>
              {/each}
            </div>
            <div class="custom-item-row">
              <input type="text" bind:value={customItemName} placeholder="Objeto personalizado..." />
              <input type="number" min="1" bind:value={customItemQty} title="Cantidad" class="w-sm" />
              <button type="button" onclick={addCustomLootItem}>+ Añadir</button>
            </div>
            {#if lootItems.length > 0}
              <ul class="loot-queue">
                {#each lootItems as it, idx}
                  <li>
                    <span>{it.name} ×{it.quantity}</span>
                    <button
                      type="button"
                      onclick={() => (lootItems = lootItems.filter((_, i) => i !== idx))}
                    >
                      ✕
                    </button>
                  </li>
                {/each}
              </ul>
            {/if}
          </section>

          <section class="panel">
            <h3>Destinatarios ({selectedIds.length})</h3>
            <div class="targets-list">
              {#each playerTokens as tok (tok.id)}
                <label class="target-item">
                  <input
                    type="checkbox"
                    checked={selectedIds.includes(tok.id)}
                    onchange={() => toggleTarget(tok.id)}
                  />
                  <span>{tok.label}</span>
                  <small>{tok.sheet?.currency?.gp ?? 0} PO</small>
                </label>
              {/each}
            </div>
            <button
              type="button"
              class="btn-primary"
              disabled={!connected || selectedIds.length === 0}
              onclick={sendLoot}
            >
              🎁 Entregar Botín a la Mesa
            </button>
          </section>
        </div>
      {:else}
        <div class="shop-top">
          <label>
            <span>Comprador:</span>
            <select
              value={activeBuyer?.id ?? ''}
              onchange={(e) => (buyerTokenId = (e.currentTarget as HTMLSelectElement).value)}
            >
              {#each playerTokens as tok (tok.id)}
                <option value={tok.id}>{tok.label} ({tok.sheet?.currency?.gp ?? 0} PO)</option>
              {/each}
            </select>
          </label>
          {#if activeBuyer}
            <div class="gold-pill">💰 Oro disponible: <strong>{activeBuyer.sheet?.currency?.gp ?? 0} PO</strong></div>
          {/if}
        </div>

        <div class="shop-grid">
          {#each shopCatalog as item}
            <div class="shop-card">
              <div>
                <span class="cat-tag">{item.cat}</span>
                <strong>{item.name}</strong>
                <span class="meta">Peso: {item.weight} lb</span>
              </div>
              <button
                type="button"
                class="btn-buy"
                disabled={!connected || !activeBuyer || (activeBuyer.sheet?.currency?.gp ?? 0) < item.priceGp}
                onclick={() => activeBuyer && onBuyItem(activeBuyer.id, item.name, item.priceGp, item.weight)}
              >
                Comprar ({item.priceGp} PO)
              </button>
            </div>
          {/each}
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

  .loot-modal {
    width: min(920px, 100%);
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

  .tabs {
    display: flex;
    gap: 6px;
    padding: 10px 16px 0;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
  }
  .tabs button {
    background: transparent;
    border: 1px solid transparent;
    border-bottom: none;
    color: #94a3b8;
    padding: 7px 12px;
    border-radius: 8px 8px 0 0;
    cursor: pointer;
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
    gap: 14px;
  }

  .loot-grid {
    display: grid;
    grid-template-columns: 1.3fr 1fr;
    gap: 14px;
  }
  .panel {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .panel h3,
  .panel h4 {
    margin: 0;
    font-size: 0.9rem;
  }
  .field,
  .coin-row label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.75rem;
    color: #94a3b8;
  }
  .coin-row {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .check-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.78rem;
  }
  .preset-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .custom-item-row {
    display: flex;
    gap: 6px;
  }
  .custom-item-row input[type='text'] {
    flex: 1;
  }
  .w-sm {
    width: 60px;
  }
  .loot-queue {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .loot-queue li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #0f172a;
    border: 1px solid #1e293b;
    padding: 4px 8px;
    border-radius: 6px;
    font-size: 0.78rem;
  }

  .targets-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 280px;
    overflow-y: auto;
  }
  .target-item {
    display: flex;
    align-items: center;
    gap: 8px;
    background: #0f172a;
    border: 1px solid #1e293b;
    padding: 6px 8px;
    border-radius: 6px;
    font-size: 0.8rem;
    cursor: pointer;
  }
  .target-item small {
    margin-left: auto;
    color: #fbbf24;
  }

  .shop-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
    background: #0b1120;
    border: 1px solid #1e293b;
    padding: 10px 12px;
    border-radius: 9px;
  }
  .gold-pill {
    color: #fde68a;
    font-size: 0.88rem;
  }
  .shop-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 10px;
  }
  .shop-card {
    background: #0b1120;
    border: 1px solid #1e293b;
    border-radius: 9px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 8px;
  }
  .cat-tag {
    display: inline-block;
    font-size: 0.66rem;
    background: #1e293b;
    color: #93c5fd;
    padding: 1px 6px;
    border-radius: 999px;
    margin-bottom: 4px;
  }
  .shop-card strong {
    display: block;
    font-size: 0.84rem;
  }
  .meta {
    font-size: 0.72rem;
    color: #94a3b8;
  }

  input,
  select {
    background: #0f172a;
    border: 1px solid #334155;
    color: #f8fafc;
    border-radius: 7px;
    padding: 6px 8px;
    font-size: 0.78rem;
  }
  button {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 7px;
    padding: 5px 10px;
    font-size: 0.76rem;
    cursor: pointer;
  }
  .btn-primary,
  .btn-buy {
    background: #2563eb;
    border-color: #3b82f6;
    color: #fff;
    font-weight: 600;
  }
  button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  @media (max-width: 720px) {
    .loot-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
