<script lang="ts">
  import { AMBIENT_TRACKS, SFX_LIST } from '../lib/audio';
  import type { AudioState } from '../lib/protocol';
  import { sanitizeAudioUrl } from '../lib/security';

  interface Props {
    audioState: AudioState;
    volume: number;
    muted: boolean;
    isGm: boolean;
    connected: boolean;
    onClose: () => void;
    onVolumeChange: (v: number) => void;
    onToggleMute: () => void;
    onSetAudio: (track: string, customUrl: string | null, playing: boolean) => void;
    onPlaySfx: (sfx: string) => void;
  }

  let {
    audioState,
    volume,
    muted,
    isGm,
    connected,
    onClose,
    onVolumeChange,
    onToggleMute,
    onSetAudio,
    onPlaySfx,
  }: Props = $props();

  let customUrl = $state('');
  let customUrlError = $state('');

  function playCustomUrl() {
    const safe = sanitizeAudioUrl(customUrl);
    if (!safe) {
      customUrlError = 'URL de audio inválida. Usa https://, http://, ruta relativa o data:audio/* base64.';
      return;
    }
    customUrlError = '';
    onSetAudio('custom', safe, true);
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="jukebox-modal"
    role="dialog"
    aria-modal="true"
    aria-label="Jukebox Ambiental y Efectos de Sonido"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-header">
      <div>
        <h2>🎵 Jukebox de Mesa y Efectos de Sonido</h2>
        <p class="subtitle">
          Ambientes sonoros sincronizados para toda la mesa y volumen local independiente para cada jugador.
        </p>
      </div>
      <button type="button" class="close-btn" onclick={onClose}>✕</button>
    </header>

    <div class="modal-body">
      <section class="panel local-bar">
        <div class="vol-wrap">
          <span>🔊 Tu volumen local: <strong>{Math.round(volume * 100)}%</strong></span>
          <input
            type="range"
            min="0"
            max="1"
            step="0.05"
            value={volume}
            oninput={(e) => onVolumeChange(Number((e.currentTarget as HTMLInputElement).value))}
          />
        </div>
        <button type="button" class:muted-btn={muted} onclick={onToggleMute}>
          {muted ? '🔇 Silenciado (clic para activar)' : '🔊 Audio Activo'}
        </button>
      </section>

      <section class="panel">
        <div class="panel-head">
          <h3>Música y Ambiente de Sala</h3>
          {#if isGm && audioState.playing}
            <button
              type="button"
              class="btn-danger"
              disabled={!connected}
              onclick={() => onSetAudio('none', null, false)}
            >
              ⏹️ Detener ambiente
            </button>
          {/if}
        </div>

        <div class="tracks-grid">
          {#each AMBIENT_TRACKS as tr (tr.id)}
            <button
              type="button"
              class="track-card"
              class:active={audioState.playing && audioState.track === tr.id}
              disabled={!isGm || !connected}
              onclick={() => onSetAudio(tr.id, null, true)}
            >
              <strong>{tr.label}</strong>
              <span>{tr.desc}</span>
            </button>
          {/each}
        </div>

        {#if isGm}
          <div class="custom-url-row">
            <input
              type="text"
              bind:value={customUrl}
              oninput={() => (customUrlError = '')}
              placeholder="URL directa de audio (.mp3 / .ogg)..."
            />
            <button
              type="button"
              class="btn-primary"
              disabled={!connected || !customUrl.trim()}
              onclick={playCustomUrl}
            >
              ▶ Reproducir URL
            </button>
          </div>
          {#if customUrlError}
            <p class="url-error">{customUrlError}</p>
          {/if}
        {/if}
      </section>

      <section class="panel">
        <h3>Efectos de Sonido Instantáneos (SFX)</h3>
        <div class="sfx-grid">
          {#each SFX_LIST as fx (fx.id)}
            <button
              type="button"
              class="sfx-btn"
              disabled={!connected}
              onclick={() => onPlaySfx(fx.id)}
            >
              {fx.label}
            </button>
          {/each}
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

  .jukebox-modal {
    width: min(760px, 100%);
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

  .modal-body {
    padding: 16px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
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
  .panel h3 {
    margin: 0;
    font-size: 0.9rem;
  }
  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .local-bar {
    flex-direction: row;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
  }
  .vol-wrap {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 0.82rem;
  }

  .tracks-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(195px, 1fr));
    gap: 8px;
  }
  .track-card {
    text-align: left;
    background: #0f172a;
    border: 1px solid #1e293b;
    border-radius: 8px;
    padding: 9px 10px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    cursor: pointer;
  }
  .track-card.active {
    border-color: #22c55e;
    background: #052e16;
  }
  .track-card strong {
    font-size: 0.82rem;
  }
  .track-card span {
    font-size: 0.72rem;
    color: #94a3b8;
  }

  .custom-url-row {
    display: flex;
    gap: 8px;
  }
  .custom-url-row input {
    flex: 1;
    background: #0f172a;
    border: 1px solid #334155;
    color: #f8fafc;
    border-radius: 7px;
    padding: 6px 8px;
    font-size: 0.78rem;
  }

  .url-error {
    margin: 6px 0 0;
    font-size: 0.78rem;
    color: #f87171;
  }

  .sfx-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .sfx-btn {
    padding: 7px 12px;
    font-size: 0.8rem;
  }

  button {
    background: #1e293b;
    border: 1px solid #334155;
    color: #e2e8f0;
    border-radius: 7px;
    padding: 6px 10px;
    cursor: pointer;
    font-size: 0.78rem;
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
  .muted-btn {
    background: #422006;
    border-color: #f59e0b;
    color: #fde68a;
  }
  button:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
</style>
