<script lang="ts">
  import { onMount } from 'svelte';
  import type {
    CampaignInfo,
    CreateCampaignResponse,
    DiceRollResult,
    RoomUser,
    SceneInfo,
    Token,
  } from '../lib/protocol';
  import { getApiBase, type ConnectionStatus } from '../lib/ws';
  import { sanitizeMediaUrl } from '../lib/security';

  interface HubChatEntry {
    sender: string;
    text?: string;
    roll?: DiceRollResult;
    system?: boolean;
  }

  interface Props {
    campaign: CampaignInfo;
    roomId: string;
    userName: string;
    gmSecret: string;
    inviteCode?: string;
    authError?: string | null;
    hasSavedSession?: boolean;
    createdHostCredentialBanner?: { roomId: string; credential: string } | null;
    isGm: boolean;
    status: ConnectionStatus;
    tokens: Token[];
    scenes: SceneInfo[];
    activeSceneId: string;
    bestiaryCount: number;
    handoutsCount: number;
    propsCount: number;
    roomUsers: RoomUser[];
    lightTheme: boolean;
    messages?: HubChatEntry[];
    round?: number;
    activeTurnId?: string | null;
    onUpdateUserName: (v: string) => void;
    onUpdateRoomId: (v: string) => void;
    onUpdateGmSecret: (v: string) => void;
    onUpdateInviteCode?: (v: string) => void;
    onDismissHostBanner?: () => void;
    onToggleGm?: (v: boolean) => void;
    onConnect: () => void;
    onDisconnect: () => void;
    onLogout?: () => void;
    onEnterBoard: () => void;
    onSelectCampaign: (id: string) => void;
    onCampaignCreated?: (created: CreateCampaignResponse) => void;
    onSelectScene: (id: string) => void;
    onOpenSheet: (tokenId: string) => void;
    onOpenCreator: () => void;
    onOpenBestiary: () => void;
    onOpenJournal: () => void;
    onOpenCompendium: () => void;
    onOpenLoot: () => void;
    onOpenAssets: () => void;
    onOpenCampaigns: () => void;
    onOpenJukebox: () => void;
    onOpenHelp: () => void;
    onToggleTheme: () => void;
    onSendChat?: (text: string) => void;
    onRollFormula?: (formula: string) => void;
    onNextTurn?: () => void;
    onResetCombat?: () => void;
    onAdjustHp?: (tokenId: string, delta: number) => void;
    onSavePrivateNotes?: (notes: string) => void;
  }

  let {
    campaign,
    roomId,
    userName,
    gmSecret,
    inviteCode = '',
    authError = null,
    hasSavedSession = false,
    createdHostCredentialBanner = null,
    isGm,
    status,
    tokens,
    scenes,
    activeSceneId,
    bestiaryCount,
    handoutsCount,
    propsCount,
    roomUsers,
    lightTheme,
    messages = [],
    round = 1,
    activeTurnId = null,
    onUpdateUserName,
    onUpdateRoomId,
    onUpdateGmSecret,
    onUpdateInviteCode,
    onDismissHostBanner,
    onToggleGm: _onToggleGm,
    onConnect,
    onDisconnect,
    onLogout,
    onEnterBoard,
    onSelectCampaign,
    onCampaignCreated,
    onSelectScene,
    onOpenSheet,
    onOpenCreator,
    onOpenBestiary,
    onOpenJournal,
    onOpenCompendium,
    onOpenLoot,
    onOpenAssets,
    onOpenCampaigns,
    onOpenJukebox,
    onOpenHelp,
    onToggleTheme,
    onSendChat,
    onRollFormula,
    onNextTurn,
    onResetCombat,
    onAdjustHp,
    onSavePrivateNotes,
  }: Props = $props();

  type HubSection = 'overview' | 'characters' | 'tracker' | 'scenes' | 'campaigns';

  let activeSection = $state<HubSection>('overview');
  let hubChatInput = $state('');
  let selectedTrackerId = $state<string | null>(null);
  let lastTrackedRoomId = '';
  $effect(() => {
    const currentRoom = roomId;
    if (currentRoom !== lastTrackedRoomId) {
      lastTrackedRoomId = currentRoom;
      selectedTrackerId = null;
      hubChatInput = '';
    }
  });
  let dmNotesDraft = $state('');
  $effect(() => {
    dmNotesDraft = campaign.private_notes ?? '';
  });
  let campaignsList = $state<CampaignInfo[]>([]);
  let loadingCampaigns = $state(false);
  let campaignsError = $state<string | null>(null);

  let quickNewName = $state('');
  let quickNewDesc = $state('');
  let quickNewPin = $state('');
  let creatingCampaign = $state(false);

  const connected = $derived(status === 'connected');
  const activeSceneName = $derived(
    scenes.find((s) => s.id === activeSceneId)?.name ?? 'Escena inicial'
  );

  async function loadCampaigns() {
    loadingCampaigns = true;
    campaignsError = null;
    try {
      const res = await fetch(`${getApiBase()}/api/campaigns`);
      if (!res.ok) throw new Error('No se pudieron cargar las campañas');
      campaignsList = (await res.json()) as CampaignInfo[];
    } catch (err) {
      campaignsError = err instanceof Error ? err.message : 'Error de red cargando campañas';
    } finally {
      loadingCampaigns = false;
    }
  }

  async function handleQuickCreateCampaign(e: Event) {
    e.preventDefault();
    if (!quickNewName.trim()) return;
    creatingCampaign = true;
    campaignsError = null;
    try {
      const res = await fetch(`${getApiBase()}/api/campaigns`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: quickNewName.trim(),
          description: quickNewDesc.trim(),
          gm_secret: quickNewPin.trim(),
          host_name: userName.trim() || 'DM',
        }),
      });
      if (!res.ok) throw new Error('No se pudo crear la campaña');
      const created = (await res.json()) as CreateCampaignResponse;
      quickNewName = '';
      quickNewDesc = '';
      quickNewPin = '';
      await loadCampaigns();
      if (onCampaignCreated) {
        onCampaignCreated(created);
      } else {
        onSelectCampaign(created.id);
      }
    } catch (err) {
      campaignsError = err instanceof Error ? err.message : 'Error al crear campaña';
    } finally {
      creatingCampaign = false;
    }
  }

  onMount(() => {
    void loadCampaigns();
  });
</script>

<div class="hub-shell" class:light-theme={lightTheme}>
  <header class="hub-topbar">
    <div class="hub-brand">
      <span
        class="status-dot"
        class:online={status === 'connected'}
        class:connecting={status === 'connecting'}
      ></span>
      <div>
        <strong>Tablero VTT</strong>
        <small>Centro de Campaña</small>
      </div>
      {#if isGm}
        <span class="role-badge gm">DM</span>
      {:else if connected}
        <span class="role-badge player">Jugador</span>
      {/if}
    </div>

    <div class="hub-top-actions">
      <span class="conn-pill" class:online={connected}>
        {connected ? `Conectado · ${roomId}` : status === 'connecting' ? 'Conectando...' : 'Desconectado'}
      </span>
      <button type="button" class="hub-icon-btn" onclick={onOpenJukebox} title="Jukebox y SFX">
        🎵 Audio
      </button>
      <button type="button" class="hub-icon-btn" onclick={onToggleTheme} title="Tema claro / oscuro">
        {lightTheme ? '🌙' : '☀️'}
      </button>
      <button type="button" class="hub-icon-btn" onclick={onOpenHelp} title="Guía de uso">
        ? Guía
      </button>
      <button type="button" class="btn-enter-board" onclick={onEnterBoard}>
        🎲 Entrar al Tablero Virtual
      </button>
    </div>
  </header>

  <div class="hub-body">
    <aside class="hub-rail">
      <nav class="rail-nav">
        <button
          type="button"
          class="rail-item"
          class:active={activeSection === 'overview'}
          onclick={() => (activeSection = 'overview')}
        >
          <span>🏰</span>
          <span>Resumen</span>
        </button>
        <button
          type="button"
          class="rail-item"
          class:active={activeSection === 'characters'}
          onclick={() => (activeSection = 'characters')}
        >
          <span>🧙</span>
          <span>Personajes ({tokens.length})</span>
        </button>
        <button
          type="button"
          class="rail-item"
          class:active={activeSection === 'tracker'}
          onclick={() => (activeSection = 'tracker')}
        >
          <span>⚔️</span>
          <span>Tiradas y Registro</span>
        </button>
        <button
          type="button"
          class="rail-item"
          class:active={activeSection === 'scenes'}
          onclick={() => (activeSection = 'scenes')}
        >
          <span>🗺️</span>
          <span>Escenas ({scenes.length})</span>
        </button>
        <button
          type="button"
          class="rail-item"
          class:active={activeSection === 'campaigns'}
          onclick={() => {
            activeSection = 'campaigns';
            void loadCampaigns();
          }}
        >
          <span>📚</span>
          <span>Mis Campañas ({campaignsList.length || 1})</span>
        </button>
      </nav>

      <div class="rail-footer">
        <div class="rail-stat">
          <span>Jugadores en sala</span>
          <strong>{roomUsers.length}</strong>
        </div>
        {#if roomUsers.length > 0}
          <ul class="user-chips">
            {#each roomUsers as u (u.user_id)}
              <li>
                <span class="u-dot" class:gm={u.is_gm}></span>
                <span>{u.user_name}</span>
                {#if u.is_gm}<small>DM</small>{/if}
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    </aside>

    <main class="hub-main">
      {#if activeSection === 'overview'}
        <section class="hero-card">
          <div class="hero-info">
            <span class="hero-kicker">Campaña activa · Sala {roomId}</span>
            <h1>{campaign.name || 'Mesa de Aventuras'}</h1>
            <p>
              {campaign.description ||
                'Organiza tus fichas D&D 5e, bestiario, diario de sesiones, botín y escenas antes de saltar al tablero táctico.'}
            </p>
            <div class="hero-meta">
              <span>🗺️ Escena actual: <strong>{activeSceneName}</strong></span>
              <span>🧙 Tokens / PJs: <strong>{tokens.length}</strong></span>
              <span>👥 Conectados: <strong>{roomUsers.length}</strong></span>
            </div>
          </div>
          <div class="hero-cta">
            <button type="button" class="btn-enter-hero" onclick={onEnterBoard}>
              🎲 Entrar al Tablero Virtual
            </button>
            <button type="button" class="btn-secondary-hero" onclick={onOpenCampaigns}>
              ⚙️ Editar / Cambiar Campaña
            </button>
          </div>
        </section>

        <section class="conn-panel">
          <div class="panel-title-row">
            <h2>Conexión y Rol en la Mesa</h2>
            <div style="display:flex; gap:8px; flex-wrap:wrap;">
              {#if connected}
                <button type="button" class="btn-outline danger" onclick={onDisconnect}>
                  Desconectar
                </button>
                {#if onLogout}
                  <button type="button" class="btn-outline" onclick={onLogout}>
                    Cerrar sesión
                  </button>
                {/if}
              {:else}
                {#if hasSavedSession && onLogout}
                  <button type="button" class="btn-outline" onclick={onLogout}>
                    Olvidar sesión
                  </button>
                {/if}
                <button type="button" class="btn-primary-sm" onclick={onConnect}>
                  Conectar ahora
                </button>
              {/if}
            </div>
          </div>
          {#if createdHostCredentialBanner && createdHostCredentialBanner.roomId === roomId}
            <div class="host-cred-banner" role="status">
              <div>
                <strong>Credencial de Anfitrión (DM) generada — guárdala ahora (solo se muestra una vez):</strong>
                <code style="display:block; margin-top:4px; user-select:all;">{createdHostCredentialBanner.credential}</code>
              </div>
              {#if onDismissHostBanner}
                <button type="button" class="btn-outline" onclick={onDismissHostBanner}>Entendido</button>
              {/if}
            </div>
          {/if}
          {#if authError}
            <div class="err-box" role="alert">{authError}</div>
          {/if}
          <div class="conn-fields">
            <label class="hub-field">
              <span>Tu Nombre</span>
              <input
                type="text"
                value={userName}
                oninput={(e) => onUpdateUserName((e.currentTarget as HTMLInputElement).value)}
                disabled={connected}
                placeholder="Ej. Aragorn / DM"
              />
            </label>
            <label class="hub-field">
              <span>ID de Sala / Campaña</span>
              <input
                type="text"
                value={roomId}
                oninput={(e) => onUpdateRoomId((e.currentTarget as HTMLInputElement).value)}
                disabled={connected}
                placeholder="mesa-1"
              />
            </label>
            <label class="hub-field">
              <span>Credencial de Anfitrión (DM)</span>
              <input
                type="password"
                value={gmSecret}
                oninput={(e) => onUpdateGmSecret((e.currentTarget as HTMLInputElement).value)}
                disabled={connected}
                placeholder="Solo si eres el DM"
              />
            </label>
            <label class="hub-field">
              <span>Código de Invitación (Jugador)</span>
              <input
                type="text"
                value={inviteCode}
                oninput={(e) => onUpdateInviteCode?.((e.currentTarget as HTMLInputElement).value)}
                disabled={connected}
                placeholder="inv_... (si recibiste invitación)"
              />
            </label>
          </div>
          {#if !connected}
            <p class="conn-hint">
              El servidor asigna tu rol según tu <strong>Credencial de Anfitrión</strong>, <strong>Código de Invitación</strong> o sesión activa. Si estás iniciando una mesa nueva, créala en <strong>Mis Campañas</strong>.
            </p>
          {/if}
        </section>

        <section class="quick-grid-section">
          <h2>Módulos de Campaña</h2>
          <div class="quick-grid">
            <button
              type="button"
              class="module-card"
              onclick={() => (activeSection = 'characters')}
            >
              <div class="mod-icon">🧙</div>
              <div class="mod-body">
                <strong>Personajes y Tokens</strong>
                <span>{tokens.length} en la escena · Ver fichas y stats</span>
              </div>
            </button>

            <button
              type="button"
              class="module-card"
              onclick={onOpenCreator}
              disabled={!connected}
              title={connected ? 'Crear personaje guiado D&D 5e' : 'Conecta primero a la mesa'}
            >
              <div class="mod-icon">✨</div>
              <div class="mod-body">
                <strong>Asistente Crear PJ</strong>
                <span>Raza, clase, trasfondo, equipo y conjuros</span>
              </div>
            </button>

            <button
              type="button"
              class="module-card"
              onclick={onOpenBestiary}
              disabled={!connected}
              title={connected ? 'Bestiario y Encuentros' : 'Conecta primero a la mesa'}
            >
              <div class="mod-icon">🐉</div>
              <div class="mod-body">
                <strong>Bestiario y Encuentros</strong>
                <span>{bestiaryCount} criaturas disponibles</span>
              </div>
            </button>

            <button
              type="button"
              class="module-card"
              onclick={onOpenJournal}
              disabled={!connected}
              title={connected ? 'Diario de campaña y handouts' : 'Conecta primero a la mesa'}
            >
              <div class="mod-icon">📜</div>
              <div class="mod-body">
                <strong>Diario y Handouts</strong>
                <span>{handoutsCount} documentos guardados</span>
              </div>
            </button>

            <button type="button" class="module-card" onclick={onOpenCompendium}>
              <div class="mod-icon">📚</div>
              <div class="mod-body">
                <strong>Manuales y Compendio</strong>
                <span>Reglas SRD, conjuros, dotes y objetos</span>
              </div>
            </button>

            <button
              type="button"
              class="module-card"
              onclick={onOpenLoot}
              disabled={!connected}
              title={connected ? 'Generador de botín y tiendas' : 'Conecta primero a la mesa'}
            >
              <div class="mod-icon">💰</div>
              <div class="mod-body">
                <strong>Botín y Tiendas</strong>
                <span>Repartir oro, objetos y comerciar</span>
              </div>
            </button>

            <button
              type="button"
              class="module-card"
              onclick={onOpenAssets}
              disabled={!connected}
              title={connected ? 'Galería de arte y escenografía' : 'Conecta primero a la mesa'}
            >
              <div class="mod-icon">🌲</div>
              <div class="mod-body">
                <strong>Escenografía y Galería</strong>
                <span>{propsCount} props colocados · Mapas y tokens</span>
              </div>
            </button>

            <button type="button" class="module-card" onclick={onOpenJukebox}>
              <div class="mod-icon">🎵</div>
              <div class="mod-body">
                <strong>Jukebox y Efectos</strong>
                <span>Música ambiental sincronizada y SFX</span>
              </div>
            </button>
          </div>
        </section>
        {#if isGm && onSavePrivateNotes}
          <div class="dm-notes-box">
            <div class="dm-notes-head">
              <strong>🗒️ Notas privadas del DM</strong>
              <button
                type="button"
                class="btn-primary-sm"
                disabled={!connected}
                onclick={() => onSavePrivateNotes?.(dmNotesDraft)}
              >
                Guardar notas
              </button>
            </div>
            <textarea
              rows="3"
              bind:value={dmNotesDraft}
              placeholder="Notas ocultas de campaña (solo visibles para el DM)..."
              disabled={!connected}
            ></textarea>
          </div>
        {/if}
      {:else if activeSection === 'tracker'}
        <div class="section-header">
          <div>
            <h2>⚔️ Tiradas y Registro de Combate</h2>
            <p>Lleva turnos, PG y tiradas de dados sin necesidad de abrir el tablero táctico.</p>
          </div>
          <button type="button" class="btn-enter-board" onclick={onEnterBoard}>
            🎲 Abrir Tablero
          </button>
        </div>

        <div class="tracker-grid">
          <div class="tracker-panel">
            <div class="tracker-head">
              <strong>Combate · Asalto {round}</strong>
              <div class="tracker-head-btns">
                <button
                  type="button"
                  class="btn-primary-sm"
                  disabled={!connected}
                  onclick={() => onNextTurn?.()}
                >
                  Siguiente ▶
                </button>
                <button
                  type="button"
                  class="btn-outline"
                  disabled={!connected}
                  onclick={() => onResetCombat?.()}
                  title="Reiniciar asalto"
                >
                  ↺
                </button>
              </div>
            </div>
            <div class="tracker-tokens">
              {#if tokens.length === 0}
                <p class="muted-text">No hay combatientes en la escena actual.</p>
              {:else}
                {#each [...tokens].sort((a, b) => (b.initiative ?? -999) - (a.initiative ?? -999)) as tok (tok.id)}
                  <div
                    class="tracker-card"
                    class:active-turn={tok.id === activeTurnId}
                    class:selected={tok.id === selectedTrackerId}
                    role="button"
                    tabindex="0"
                    onclick={() => (selectedTrackerId = tok.id)}
                    onkeydown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') selectedTrackerId = tok.id;
                    }}
                  >
                    <div class="tracker-card-top">
                      <span class="t-dot" style:background={tok.color}></span>
                      <strong>{tok.label}</strong>
                      <small>Init: {tok.initiative ?? '--'} · CA {tok.ac}</small>
                    </div>
                    <div class="tracker-hp-row">
                      <span class="hp-pill">PG {tok.hp}/{tok.max_hp}</span>
                      <div class="hp-btns">
                        <button type="button" disabled={!connected} onclick={(e) => { e.stopPropagation(); onAdjustHp?.(tok.id, -5); }}>-5</button>
                        <button type="button" disabled={!connected} onclick={(e) => { e.stopPropagation(); onAdjustHp?.(tok.id, -1); }}>-1</button>
                        <button type="button" disabled={!connected} onclick={(e) => { e.stopPropagation(); onAdjustHp?.(tok.id, 1); }}>+1</button>
                        <button type="button" disabled={!connected} onclick={(e) => { e.stopPropagation(); onAdjustHp?.(tok.id, 5); }}>+5</button>
                      </div>
                    </div>
                  </div>
                {/each}
              {/if}
            </div>
          </div>

          <div class="tracker-panel">
            <div class="tracker-head">
              <strong>🎲 Sala de Chat y Dados</strong>
              <div class="hub-dice-row">
                {#each ['1d4', '1d6', '1d8', '1d10', '1d12', '1d20', '1d100'] as f}
                  <button
                    type="button"
                    class="hub-die-btn"
                    disabled={!connected}
                    onclick={() => onRollFormula?.(f)}
                  >
                    {f.replace('1', '')}
                  </button>
                {/each}
              </div>
            </div>
            <div class="tracker-chat-log">
              {#each messages as entry}
                {#if entry.roll}
                  <div class="hub-roll-card">
                    <div class="hub-roll-top">
                      <strong>{entry.sender}</strong>
                      <span>{entry.roll.formula} → <strong>{entry.roll.total}</strong></span>
                    </div>
                    {#if connected && selectedTrackerId && entry.roll.total !== 0}
                      <div class="hub-roll-apply">
                        <button type="button" onclick={() => onAdjustHp?.(selectedTrackerId!, -Math.abs(entry.roll!.total))}>
                          💥 -{Math.abs(entry.roll.total)}
                        </button>
                        <button type="button" onclick={() => onAdjustHp?.(selectedTrackerId!, Math.abs(entry.roll!.total))}>
                          💚 +{Math.abs(entry.roll.total)}
                        </button>
                      </div>
                    {/if}
                  </div>
                {:else}
                  <div class="hub-msg" class:system={entry.system}>
                    <strong>{entry.sender}:</strong> <span>{entry.text}</span>
                  </div>
                {/if}
              {/each}
            </div>
            <form
              class="tracker-chat-form"
              onsubmit={(e) => {
                e.preventDefault();
                if (!hubChatInput.trim() || !connected) return;
                onSendChat?.(hubChatInput.trim());
                hubChatInput = '';
              }}
            >
              <input
                type="text"
                bind:value={hubChatInput}
                placeholder="Mensaje o /r 1d20+5..."
                disabled={!connected}
              />
              <button type="submit" class="btn-primary-sm" disabled={!connected}>Enviar</button>
            </form>
          </div>
        </div>
      {:else if activeSection === 'characters'}
        <div class="section-header">
          <div>
            <h2>Personajes y Criaturas en la Escena</h2>
            <p>Abre cualquier ficha para revisar inventario, conjuros o estadísticas antes de jugar.</p>
          </div>
          <button
            type="button"
            class="btn-primary-sm"
            onclick={onOpenCreator}
            disabled={!connected}
          >
            ✨ Crear nuevo PJ (Asistente 5e)
          </button>
        </div>

        {#if !connected}
          <div class="empty-banner">
            <span>Conéctate a la sala para cargar y editar las fichas de esta campaña.</span>
            <button type="button" class="btn-primary-sm" onclick={onConnect}>Conectar ahora</button>
          </div>
        {:else if tokens.length === 0}
          <div class="empty-banner">
            <span>No hay personajes o tokens en la escena actual todavía.</span>
            <button type="button" class="btn-primary-sm" onclick={onOpenCreator}>
              ✨ Crear primer PJ
            </button>
          </div>
        {:else}
          <div class="char-grid">
            {#each tokens as tok (tok.id)}
              <div class="char-card">
                <div class="char-top">
                  {#if sanitizeMediaUrl(tok.avatar)}
                    <img
                      src={sanitizeMediaUrl(tok.avatar)}
                      alt={tok.label}
                      class="char-avatar"
                      referrerpolicy="no-referrer"
                    />
                  {:else}
                    <span class="char-dot" style:background={tok.color}></span>
                  {/if}
                  <div class="char-title">
                    <strong>{tok.label}</strong>
                    <small>
                      {tok.sheet?.race_class ||
                        [tok.sheet?.race, tok.sheet?.class_name].filter(Boolean).join(' ') ||
                        'Sin clase'}
                      {#if tok.sheet?.level} · Nv {tok.sheet.level}{/if}
                    </small>
                  </div>
                </div>
                <div class="char-stats">
                  <span>❤️ {tok.hp}/{tok.max_hp} HP</span>
                  <span>🛡️ CA {tok.ac}</span>
                  <span>⚔️ {tok.sheet?.actions?.length ?? 0} atq</span>
                  <span>✨ {tok.sheet?.spells?.length ?? 0} conj</span>
                </div>
                <div class="char-footer">
                  <button
                    type="button"
                    class="btn-outline full"
                    onclick={() => onOpenSheet(tok.id)}
                  >
                    📄 Abrir Ficha
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      {:else if activeSection === 'scenes'}
        <div class="section-header">
          <div>
            <h2>Escenas de la Campaña</h2>
            <p>Cambia la escena activa o prepara mapas y escenografía antes de entrar al tablero.</p>
          </div>
          <button
            type="button"
            class="btn-primary-sm"
            onclick={onOpenAssets}
            disabled={!connected}
          >
            🌲 Galería y Escenografía
          </button>
        </div>

        {#if !connected}
          <div class="empty-banner">
            <span>Conéctate a la sala para ver y cambiar entre las escenas guardadas.</span>
            <button type="button" class="btn-primary-sm" onclick={onConnect}>Conectar ahora</button>
          </div>
        {:else}
          <div class="scene-cards">
            {#each scenes as sc (sc.id)}
              <div class="scene-card" class:active={sc.id === activeSceneId}>
                <div>
                  <strong>{sc.name}</strong>
                  <small>{sc.id === activeSceneId ? 'Escena activa' : 'Escena disponible'}</small>
                </div>
                <div class="scene-card-actions">
                  {#if sc.id !== activeSceneId}
                    <button
                      type="button"
                      class="btn-outline"
                      onclick={() => onSelectScene(sc.id)}
                    >
                      Activar
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="btn-primary-sm"
                    onclick={() => {
                      if (sc.id !== activeSceneId) onSelectScene(sc.id);
                      onEnterBoard();
                    }}
                  >
                    Abrir en Tablero →
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      {:else if activeSection === 'campaigns'}
        <div class="section-header">
          <div>
            <h2>Mis Campañas</h2>
            <p>Selecciona una campaña existente o crea una nueva mesa persistente en SQLite.</p>
          </div>
          <button type="button" class="btn-outline" onclick={onOpenCampaigns}>
            ⚙️ Gestor Avanzado
          </button>
        </div>

        {#if campaignsError}
          <div class="err-box">{campaignsError}</div>
        {/if}

        <div class="campaigns-split">
          <div class="campaigns-list-col">
            {#if loadingCampaigns}
              <p class="muted-text">Cargando campañas...</p>
            {:else if campaignsList.length === 0}
              <p class="muted-text">No hay campañas registradas aún.</p>
            {:else}
              {#each campaignsList as c (c.id)}
                <div class="campaign-row" class:current={c.id === roomId}>
                  <div>
                    <strong>{c.name}</strong>
                    <small>ID: <code>{c.id}</code> · {c.scene_count} escenas</small>
                    {#if c.description}
                      <p class="camp-desc">{c.description}</p>
                    {/if}
                  </div>
                  <button
                    type="button"
                    class="btn-primary-sm"
                    onclick={() => onSelectCampaign(c.id)}
                    disabled={c.id === roomId && connected}
                  >
                    {c.id === roomId && connected ? 'Activa' : 'Entrar'}
                  </button>
                </div>
              {/each}
            {/if}
          </div>

          <form class="create-camp-card" onsubmit={handleQuickCreateCampaign}>
            <h3>+ Nueva Campaña</h3>
            <label class="hub-field">
              <span>Nombre</span>
              <input
                type="text"
                bind:value={quickNewName}
                placeholder="Ej. La Mina Perdida de Phandelver"
                required
              />
            </label>
            <label class="hub-field">
              <span>Descripción</span>
              <textarea
                rows="3"
                bind:value={quickNewDesc}
                placeholder="Sinopsis de la aventura..."
              ></textarea>
            </label>
            <label class="hub-field">
              <span>Credencial de DM (opcional — si queda vacío se genera una segura)</span>
              <input type="password" bind:value={quickNewPin} placeholder="Mínimo 12 caracteres (letras, números/símbolos) o vacío" />
            </label>
            <button type="submit" class="btn-enter-board" disabled={creatingCampaign}>
              {creatingCampaign ? 'Creando...' : 'Crear y Seleccionar'}
            </button>
          </form>
        </div>
      {/if}
    </main>
  </div>
</div>

<style>
  .hub-shell {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    background: radial-gradient(circle at top right, #172554 0%, #0b1120 48%, #020617 100%);
    color: #f8fafc;
    overflow: hidden;
  }

  .hub-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.7rem 1.25rem;
    background: rgba(15, 23, 42, 0.9);
    border-bottom: 1px solid #1e293b;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .hub-brand {
    display: flex;
    align-items: center;
    gap: 0.65rem;
  }
  .hub-brand strong {
    display: block;
    font-size: 1.02rem;
    line-height: 1.1;
  }
  .hub-brand small {
    font-size: 0.72rem;
    color: #94a3b8;
  }

  .status-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #ef4444;
  }
  .status-dot.online {
    background: #22c55e;
    box-shadow: 0 0 10px #22c55e;
  }
  .status-dot.connecting {
    background: #eab308;
  }

  .role-badge {
    font-size: 0.68rem;
    font-weight: 700;
    padding: 0.15rem 0.45rem;
    border-radius: 999px;
  }
  .role-badge.gm {
    background: #581c87;
    color: #f3e8ff;
  }
  .role-badge.player {
    background: #1e3a8a;
    color: #dbeafe;
  }

  .hub-top-actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .conn-pill {
    font-size: 0.75rem;
    padding: 0.28rem 0.6rem;
    border-radius: 999px;
    background: #1e293b;
    color: #cbd5e1;
    border: 1px solid #334155;
  }
  .conn-pill.online {
    border-color: #166534;
    background: rgba(34, 197, 94, 0.12);
    color: #86efac;
  }

  .hub-icon-btn {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 7px;
    padding: 0.4rem 0.65rem;
    font-size: 0.8rem;
    cursor: pointer;
  }
  .hub-icon-btn:hover {
    background: #334155;
  }

  .btn-enter-board {
    background: linear-gradient(135deg, #2563eb 0%, #4f46e5 100%);
    border: 1px solid #60a5fa;
    color: #ffffff;
    border-radius: 8px;
    padding: 0.45rem 0.95rem;
    font-size: 0.85rem;
    font-weight: 700;
    cursor: pointer;
    box-shadow: 0 6px 18px rgba(37, 99, 235, 0.35);
  }
  .btn-enter-board:hover {
    filter: brightness(1.08);
  }

  .hub-body {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .hub-rail {
    width: 245px;
    background: rgba(15, 23, 42, 0.85);
    border-right: 1px solid #1e293b;
    padding: 1rem 0.75rem;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 1rem;
  }

  .rail-nav {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .rail-item {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    background: transparent;
    border: 1px solid transparent;
    color: #cbd5e1;
    padding: 0.6rem 0.75rem;
    border-radius: 8px;
    font-size: 0.86rem;
    font-weight: 600;
    cursor: pointer;
    text-align: left;
  }
  .rail-item:hover {
    background: #1e293b;
    color: #ffffff;
  }
  .rail-item.active {
    background: rgba(37, 99, 235, 0.2);
    border-color: #3b82f6;
    color: #ffffff;
  }

  .rail-footer {
    border-top: 1px solid #1e293b;
    padding-top: 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .rail-stat {
    display: flex;
    justify-content: space-between;
    font-size: 0.78rem;
    color: #94a3b8;
  }
  .user-chips {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    max-height: 150px;
    overflow-y: auto;
  }
  .user-chips li {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.76rem;
    color: #cbd5e1;
  }
  .user-chips small {
    margin-left: auto;
    background: #581c87;
    color: #f3e8ff;
    font-size: 0.65rem;
    padding: 0.05rem 0.35rem;
    border-radius: 4px;
  }
  .u-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #38bdf8;
  }
  .u-dot.gm {
    background: #c084fc;
  }

  .hub-main {
    flex: 1;
    overflow-y: auto;
    padding: 1.5rem 2rem;
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
  }

  .hero-card {
    background: linear-gradient(135deg, rgba(30, 58, 138, 0.42), rgba(15, 23, 42, 0.92));
    border: 1px solid #334155;
    border-radius: 14px;
    padding: 1.4rem 1.6rem;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1.5rem;
    flex-wrap: wrap;
  }
  .hero-kicker {
    font-size: 0.74rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #60a5fa;
    font-weight: 700;
  }
  .hero-info h1 {
    margin: 0.25rem 0 0.45rem;
    font-size: 1.65rem;
  }
  .hero-info p {
    margin: 0 0 0.85rem;
    max-width: 640px;
    color: #cbd5e1;
    font-size: 0.9rem;
    line-height: 1.45;
  }
  .hero-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 1rem;
    font-size: 0.8rem;
    color: #94a3b8;
  }
  .hero-cta {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    min-width: 230px;
  }
  .btn-enter-hero {
    background: linear-gradient(135deg, #2563eb 0%, #4f46e5 100%);
    border: 1px solid #60a5fa;
    color: #fff;
    padding: 0.75rem 1.2rem;
    border-radius: 10px;
    font-size: 0.95rem;
    font-weight: 700;
    cursor: pointer;
    box-shadow: 0 10px 24px rgba(37, 99, 235, 0.35);
  }
  .btn-secondary-hero {
    background: rgba(15, 23, 42, 0.8);
    border: 1px solid #475569;
    color: #e2e8f0;
    padding: 0.5rem 1rem;
    border-radius: 8px;
    font-size: 0.82rem;
    cursor: pointer;
  }

  .conn-panel {
    background: rgba(15, 23, 42, 0.8);
    border: 1px solid #1e293b;
    border-radius: 12px;
    padding: 1rem 1.25rem;
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
  .panel-title-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
  }
  .panel-title-row h2,
  .quick-grid-section h2,
  .section-header h2 {
    margin: 0;
    font-size: 1.05rem;
  }
  .conn-fields {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.75rem;
  }
  .hub-field {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 0.76rem;
    color: #94a3b8;
  }
  .hub-field input,
  .hub-field textarea {
    background: #020617;
    border: 1px solid #334155;
    border-radius: 7px;
    color: #f8fafc;
    padding: 0.45rem 0.6rem;
    font-size: 0.84rem;
    font-family: inherit;
  }
  .hub-field input:disabled {
    opacity: 0.6;
  }
  .conn-hint {
    margin: 0;
    font-size: 0.78rem;
    color: #94a3b8;
  }

  .quick-grid-section {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
  .quick-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 0.75rem;
  }
  .module-card {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    background: rgba(15, 23, 42, 0.86);
    border: 1px solid #1e293b;
    border-radius: 11px;
    padding: 0.9rem 1rem;
    color: #f8fafc;
    text-align: left;
    cursor: pointer;
    transition: border-color 0.15s ease, transform 0.12s ease;
  }
  .module-card:hover:not(:disabled) {
    border-color: #3b82f6;
    transform: translateY(-1px);
  }
  .module-card:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .mod-icon {
    font-size: 1.55rem;
    width: 42px;
    height: 42px;
    border-radius: 10px;
    background: #1e293b;
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }
  .mod-body {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }
  .mod-body strong {
    font-size: 0.88rem;
  }
  .mod-body span {
    font-size: 0.74rem;
    color: #94a3b8;
  }

  .section-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    flex-wrap: wrap;
  }
  .section-header p {
    margin: 0.2rem 0 0;
    font-size: 0.82rem;
    color: #94a3b8;
  }

  .empty-banner {
    background: rgba(15, 23, 42, 0.85);
    border: 1px dashed #334155;
    border-radius: 10px;
    padding: 1.25rem;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    color: #cbd5e1;
    font-size: 0.86rem;
  }

  .char-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 0.85rem;
  }
  .char-card {
    background: rgba(15, 23, 42, 0.88);
    border: 1px solid #1e293b;
    border-radius: 11px;
    padding: 0.9rem;
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
  }
  .char-top {
    display: flex;
    align-items: center;
    gap: 0.65rem;
  }
  .char-avatar,
  .char-dot {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    object-fit: cover;
    border: 2px solid #334155;
    flex-shrink: 0;
  }
  .char-title {
    display: flex;
    flex-direction: column;
  }
  .char-title small {
    color: #94a3b8;
    font-size: 0.74rem;
  }
  .char-stats {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    font-size: 0.76rem;
    color: #cbd5e1;
  }

  .scene-cards {
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }
  .scene-card {
    background: rgba(15, 23, 42, 0.88);
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 0.85rem 1rem;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    flex-wrap: wrap;
  }
  .scene-card.active {
    border-color: #3b82f6;
  }
  .scene-card strong {
    display: block;
    font-size: 0.92rem;
  }
  .scene-card small {
    font-size: 0.75rem;
    color: #94a3b8;
  }
  .scene-card-actions {
    display: flex;
    gap: 0.5rem;
  }

  .campaigns-split {
    display: grid;
    grid-template-columns: 1.3fr 1fr;
    gap: 1.25rem;
    align-items: start;
  }
  .campaigns-list-col {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }
  .campaign-row {
    background: rgba(15, 23, 42, 0.88);
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 0.85rem 1rem;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.75rem;
  }
  .campaign-row.current {
    border-color: #3b82f6;
  }
  .campaign-row strong {
    display: block;
    font-size: 0.92rem;
  }
  .campaign-row small {
    color: #94a3b8;
    font-size: 0.74rem;
  }
  .camp-desc {
    margin: 0.25rem 0 0;
    font-size: 0.78rem;
    color: #cbd5e1;
  }

  .create-camp-card {
    background: rgba(15, 23, 42, 0.88);
    border: 1px solid #1e293b;
    border-radius: 11px;
    padding: 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
  }
  .create-camp-card h3 {
    margin: 0;
    font-size: 0.95rem;
  }

  .btn-primary-sm {
    background: #2563eb;
    border: none;
    color: #fff;
    border-radius: 7px;
    padding: 0.42rem 0.8rem;
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
  }
  .btn-primary-sm:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .btn-outline {
    background: transparent;
    border: 1px solid #475569;
    color: #e2e8f0;
    border-radius: 7px;
    padding: 0.38rem 0.75rem;
    font-size: 0.78rem;
    cursor: pointer;
  }
  .btn-outline.danger {
    border-color: #991b1b;
    color: #fca5a5;
  }
  .btn-outline.full {
    width: 100%;
  }
  .err-box {
    background: rgba(127, 29, 29, 0.4);
    border: 1px solid #ef4444;
    color: #fecaca;
    padding: 0.6rem 0.85rem;
    border-radius: 8px;
    font-size: 0.82rem;
    margin-bottom: 0.65rem;
  }
  .host-cred-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    background: rgba(20, 83, 45, 0.45);
    border: 1px solid #22c55e;
    color: #dcfce7;
    padding: 0.7rem 0.9rem;
    border-radius: 8px;
    font-size: 0.82rem;
    margin-bottom: 0.7rem;
  }
  .hub-shell.light-theme .err-box {
    background: #fef2f2;
    color: #991b1b;
  }
  .hub-shell.light-theme .host-cred-banner {
    background: #f0fdf4;
    color: #166534;
  }
  .muted-text {
    color: #94a3b8;
    font-size: 0.84rem;
  }

  .hub-shell.light-theme {
    background: linear-gradient(135deg, #f1f5f9 0%, #e2e8f0 100%);
    color: #0f172a;
  }
  .hub-shell.light-theme .hub-topbar,
  .hub-shell.light-theme .hub-rail,
  .hub-shell.light-theme .conn-panel,
  .hub-shell.light-theme .module-card,
  .hub-shell.light-theme .char-card,
  .hub-shell.light-theme .scene-card,
  .hub-shell.light-theme .campaign-row,
  .hub-shell.light-theme .create-camp-card,
  .hub-shell.light-theme .empty-banner {
    background: #ffffff;
    border-color: #cbd5e1;
    color: #0f172a;
  }
  .hub-shell.light-theme .hero-card {
    background: linear-gradient(135deg, #dbeafe, #ffffff);
    border-color: #93c5fd;
    color: #0f172a;
  }
  .hub-shell.light-theme .hero-info p,
  .hub-shell.light-theme .rail-item,
  .hub-shell.light-theme .mod-body span {
    color: #475569;
  }
  .hub-shell.light-theme .rail-item.active {
    background: #eff6ff;
    color: #1d4ed8;
  }
  .hub-shell.light-theme .hub-field input,
  .hub-shell.light-theme .hub-field textarea,
  .hub-shell.light-theme .hub-icon-btn,
  .hub-shell.light-theme .btn-outline {
    background: #f8fafc;
    border-color: #cbd5e1;
    color: #0f172a;
  }

  @media (max-width: 900px) {
    .hub-body {
      flex-direction: column;
    }
    .hub-rail {
      width: 100%;
      border-right: none;
      border-bottom: 1px solid #1e293b;
      padding: 0.5rem 0.75rem;
    }
    .rail-nav {
      flex-direction: row;
      overflow-x: auto;
    }
    .rail-footer {
      display: none;
    }
    .hub-main {
      padding: 1rem;
    }
    .conn-fields,
    .campaigns-split,
    .tracker-grid {
      grid-template-columns: 1fr;
    }
  }

  .dm-notes-box {
    margin-top: 1rem;
    background: #0f172a;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  .dm-notes-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .dm-notes-box textarea {
    background: #020617;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #e2e8f0;
    padding: 0.45rem 0.6rem;
    font-size: 0.82rem;
    resize: vertical;
  }

  .tracker-grid {
    display: grid;
    grid-template-columns: 1fr 1.15fr;
    gap: 1rem;
    align-items: start;
  }
  .tracker-panel {
    background: #0f172a;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }
  .tracker-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .tracker-head-btns,
  .hub-dice-row {
    display: flex;
    gap: 0.28rem;
    flex-wrap: wrap;
  }
  .hub-die-btn {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 5px;
    padding: 0.18rem 0.4rem;
    font-size: 0.72rem;
    font-weight: 600;
    cursor: pointer;
  }
  .hub-die-btn:hover:not(:disabled) {
    background: #2563eb;
    border-color: #3b82f6;
  }
  .tracker-tokens {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    max-height: 440px;
    overflow-y: auto;
  }
  .tracker-card {
    background: #020617;
    border: 1px solid #1e293b;
    border-radius: 8px;
    padding: 0.5rem 0.6rem;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    cursor: pointer;
  }
  .tracker-card.active-turn {
    border-color: #f59e0b;
  }
  .tracker-card.selected {
    border-color: #38bdf8;
    background: rgba(14, 165, 233, 0.08);
  }
  .tracker-card-top {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.82rem;
  }
  .tracker-card-top small {
    margin-left: auto;
    color: #94a3b8;
  }
  .t-dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
  }
  .tracker-hp-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.76rem;
  }
  .hp-pill {
    color: #4ade80;
    font-weight: 600;
  }
  .hp-btns {
    display: flex;
    gap: 0.2rem;
  }
  .hp-btns button {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 4px;
    padding: 0.14rem 0.35rem;
    font-size: 0.72rem;
    cursor: pointer;
  }
  .tracker-chat-log {
    max-height: 360px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    font-size: 0.8rem;
  }
  .hub-msg.system {
    color: #94a3b8;
    font-style: italic;
  }
  .hub-roll-card {
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    padding: 0.4rem 0.55rem;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .hub-roll-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .hub-roll-apply {
    display: flex;
    gap: 0.35rem;
  }
  .hub-roll-apply button {
    flex: 1;
    background: #0f172a;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 4px;
    padding: 0.18rem;
    font-size: 0.72rem;
    cursor: pointer;
  }
  .tracker-chat-form {
    display: flex;
    gap: 0.4rem;
  }
  .tracker-chat-form input {
    flex: 1;
    min-width: 0;
    background: #020617;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #e2e8f0;
    padding: 0.35rem 0.55rem;
    font-size: 0.8rem;
  }
</style>
