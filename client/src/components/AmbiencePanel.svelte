<script lang="ts">
  import { DEFAULT_AMBIENCE, type AmbientSettings } from '../lib/protocol';

  interface Props {
    ambience: AmbientSettings;
    isGm: boolean;
    connected: boolean;
    onClose: () => void;
    onChangeAmbience: (next: AmbientSettings) => void;
    onTriggerLightning: () => void;
  }

  let { ambience, isGm: _isGm, connected, onClose, onChangeAmbience, onTriggerLightning }: Props = $props();

  let minimized = $state(false);
  let showLightTune = $state(false);
  let showWeatherTune = $state(false);

  const LIGHT_PRESETS: {
    id: AmbientSettings['light_preset'];
    label: string;
    icon: string;
    angle: number;
    intensity: number;
    color: string;
  }[] = [
    { id: 'neutral', label: 'Neutra', icon: '💡', angle: 135, intensity: 1.0, color: '#ffffff' },
    { id: 'dawn', label: 'Amanecer', icon: '🌅', angle: 75, intensity: 0.72, color: '#fda4af' },
    { id: 'morning', label: 'Mañana', icon: '🌤️', angle: 105, intensity: 0.92, color: '#fef3c7' },
    { id: 'noon', label: 'Mediodía', icon: '☀️', angle: 155, intensity: 1.15, color: '#fffbeb' },
    { id: 'afternoon', label: 'Tarde', icon: '⛅', angle: 215, intensity: 0.9, color: '#fed7aa' },
    { id: 'dusk', label: 'Atardecer', icon: '🌇', angle: 260, intensity: 0.65, color: '#fb923c' },
    { id: 'night', label: 'Noche', icon: '🌙', angle: 315, intensity: 0.22, color: '#475569' },
    { id: 'full_moon', label: 'Luna llena', icon: '🌕', angle: 330, intensity: 0.36, color: '#93c5fd' },
    { id: 'overcast', label: 'Nublado', icon: '☁️', angle: 145, intensity: 0.58, color: '#94a3b8' },
  ];

  const WEATHER_PRESETS: {
    id: AmbientSettings['weather_preset'];
    label: string;
    icon: string;
    rain: number;
    snow: number;
    wind: number;
    fog: number;
    lightning: boolean;
  }[] = [
    { id: 'none', label: 'Sin efectos', icon: '🚫', rain: 0, snow: 0, wind: 0, fog: 0, lightning: false },
    { id: 'drizzle', label: 'Llovizna', icon: '🌦️', rain: 22, snow: 0, wind: 1.5, fog: 0.08, lightning: false },
    { id: 'rain', label: 'Lluvia', icon: '🌧️', rain: 65, snow: 0, wind: 3.5, fog: 0.18, lightning: false },
    { id: 'storm', label: 'Tormenta', icon: '⛈️', rain: 95, snow: 0, wind: 7.0, fog: 0.28, lightning: true },
    { id: 'snow', label: 'Nieve', icon: '❄️', rain: 0, snow: 55, wind: 1.5, fog: 0.14, lightning: false },
    { id: 'blizzard', label: 'Ventisca', icon: '🌨️', rain: 0, snow: 95, wind: 8.0, fog: 0.45, lightning: false },
    { id: 'mist', label: 'Bruma', icon: '🌫️', rain: 0, snow: 0, wind: 1.0, fog: 0.35, lightning: false },
    { id: 'dense_fog', label: 'Niebla densa', icon: '♒', rain: 0, snow: 0, wind: 0.6, fog: 0.72, lightning: false },
    { id: 'autumn_wind', label: 'Viento otoñal', icon: '🍂', rain: 0, snow: 0, wind: 5.5, fog: 0.06, lightning: false },
    { id: 'dust', label: 'Polvo', icon: '🚩', rain: 0, snow: 0, wind: 4.5, fog: 0.22, lightning: false },
  ];

  function cardinalDir(deg: number): string {
    const dirs = ['N', 'NE', 'E', 'SE', 'S', 'SO', 'O', 'NO'];
    const idx = Math.round((((deg % 360) + 360) % 360) / 45) % 8;
    return dirs[idx];
  }

  function applyLightPreset(p: (typeof LIGHT_PRESETS)[number]) {
    onChangeAmbience({
      ...ambience,
      light_preset: p.id,
      sun_angle: p.angle,
      light_intensity: p.intensity,
      light_color: p.color,
    });
  }

  function applyWeatherPreset(w: (typeof WEATHER_PRESETS)[number]) {
    // Cambia solo los efectos sin modificar iluminación ni fondo
    onChangeAmbience({
      ...ambience,
      weather_preset: w.id,
      rain_pct: w.rain,
      snow_pct: w.snow,
      wind_speed: w.wind,
      fog_density: w.fog,
      auto_lightning: w.lightning,
    });
  }

  function patch(partial: Partial<AmbientSettings>) {
    onChangeAmbience({ ...ambience, ...partial });
  }

  const activeEffectsSummary = $derived.by(() => {
    const parts: string[] = [];
    if (ambience.wind_speed > 0) parts.push('Viento y partículas');
    if (ambience.fog_density > 0) parts.push('Niebla atmosférica');
    if (ambience.rain_pct > 0) parts.push('Lluvia');
    if (ambience.snow_pct > 0) parts.push('Nieve');
    const lightLabel = LIGHT_PRESETS.find((l) => l.id === ambience.light_preset)?.label ?? 'Neutra';
    return parts.length > 0 ? `${lightLabel} · ${parts.join(' + ')}` : `${lightLabel} · Sin efectos`;
  });
</script>

<aside class="ambience-panel" class:minimized aria-label="Panel de Ambientación">
  <header class="panel-head">
    <strong>☀️ Ambientación</strong>
    <div class="head-btns">
      <button type="button" onclick={() => (minimized = !minimized)} title={minimized ? 'Expandir' : 'Minimizar'}>
        {minimized ? '□' : '—'}
      </button>
      <button type="button" onclick={onClose} title="Cerrar panel">✕</button>
    </div>
  </header>

  {#if !minimized}
    <div class="panel-scroll">
      <!-- Vista orientativa superior -->
      <div
        class="preview-banner"
        style:background={`linear-gradient(180deg, ${ambience.light_color}33 0%, #0f172a 100%)`}
      >
        <div class="compass-pill" title="Ángulo solar actual">
          <span>🧭 {Math.round(ambience.sun_angle)}° · {cardinalDir(ambience.sun_angle)}</span>
        </div>
        <div class="preview-caption">
          <span>{activeEffectsSummary}</span>
          <small>Vista orientativa</small>
        </div>
      </div>

      <!-- Iluminación -->
      <section class="sec-box">
        <div class="sec-head">
          <span>☀️ Iluminación</span>
          <small>{LIGHT_PRESETS.find((l) => l.id === ambience.light_preset)?.label ?? 'Personal'}</small>
        </div>
        <div class="preset-grid">
          {#each LIGHT_PRESETS as lp (lp.id)}
            <button
              type="button"
              class="preset-tile"
              class:active={ambience.light_preset === lp.id}
              disabled={!connected}
              onclick={() => applyLightPreset(lp)}
            >
              <span>{lp.icon}</span>
              <span>{lp.label}</span>
            </button>
          {/each}
        </div>
        <button type="button" class="link-toggle" onclick={() => (showLightTune = !showLightTune)}>
          {showLightTune ? '▾' : '▸'} Ajustar iluminación
        </button>
        {#if showLightTune}
          <div class="tune-box">
            <label class="range-row">
              <span>Ángulo solar ({Math.round(ambience.sun_angle)}°)</span>
              <input
                type="range"
                min="0"
                max="360"
                step="5"
                value={ambience.sun_angle}
                disabled={!connected}
                oninput={(e) => patch({ sun_angle: Number((e.currentTarget as HTMLInputElement).value) })}
              />
            </label>
            <label class="range-row">
              <span>Intensidad ({Math.round(ambience.light_intensity * 100)}%)</span>
              <input
                type="range"
                min="0.1"
                max="1.5"
                step="0.05"
                value={ambience.light_intensity}
                disabled={!connected}
                oninput={(e) =>
                  patch({ light_intensity: Number((e.currentTarget as HTMLInputElement).value) })}
              />
            </label>
            <label class="color-row">
              <span>Tinte de luz</span>
              <input
                type="color"
                value={ambience.light_color}
                disabled={!connected}
                onchange={(e) => patch({ light_color: (e.currentTarget as HTMLInputElement).value })}
              />
            </label>
          </div>
        {/if}
      </section>

      <!-- Efectos ambientales -->
      <section class="sec-box">
        <div class="sec-head">
          <span>☁️ Efectos ambientales</span>
          <small>{WEATHER_PRESETS.find((w) => w.id === ambience.weather_preset)?.label ?? 'Personal'}</small>
        </div>
        <div class="preset-grid">
          {#each WEATHER_PRESETS as wp (wp.id)}
            <button
              type="button"
              class="preset-tile"
              class:active={ambience.weather_preset === wp.id}
              disabled={!connected}
              onclick={() => applyWeatherPreset(wp)}
            >
              <span>{wp.icon}</span>
              <span>{wp.label}</span>
            </button>
          {/each}
        </div>
        <p class="note">Cambia los efectos sin modificar la iluminación ni el fondo.</p>

        <button type="button" class="link-toggle" onclick={() => (showWeatherTune = !showWeatherTune)}>
          {showWeatherTune ? '▾' : '▸'} Ajustar efectos por separado
        </button>

        {#if showWeatherTune}
          <div class="effects-stack">
            <div class="eff-card" class:on={ambience.rain_pct > 0}>
              <div class="eff-top">
                <span>🌧️ Lluvia · <small>{Math.round(ambience.rain_pct)} %</small></span>
                <input
                  type="checkbox"
                  checked={ambience.rain_pct > 0}
                  disabled={!connected}
                  onchange={(e) =>
                    patch({ rain_pct: (e.currentTarget as HTMLInputElement).checked ? 45 : 0 })}
                />
              </div>
              {#if ambience.rain_pct > 0}
                <input
                  type="range"
                  min="5"
                  max="100"
                  value={ambience.rain_pct}
                  disabled={!connected}
                  oninput={(e) => patch({ rain_pct: Number((e.currentTarget as HTMLInputElement).value) })}
                />
              {/if}
            </div>

            <div class="eff-card" class:on={ambience.snow_pct > 0}>
              <div class="eff-top">
                <span>❄️ Nieve · <small>{ambience.snow_pct > 0 ? `${Math.round(ambience.snow_pct)} %` : 'Desactivado'}</small></span>
                <input
                  type="checkbox"
                  checked={ambience.snow_pct > 0}
                  disabled={!connected}
                  onchange={(e) =>
                    patch({ snow_pct: (e.currentTarget as HTMLInputElement).checked ? 50 : 0 })}
                />
              </div>
              {#if ambience.snow_pct > 0}
                <input
                  type="range"
                  min="5"
                  max="100"
                  value={ambience.snow_pct}
                  disabled={!connected}
                  oninput={(e) => patch({ snow_pct: Number((e.currentTarget as HTMLInputElement).value) })}
                />
              {/if}
            </div>

            <div class="eff-card" class:on={ambience.wind_speed > 0}>
              <div class="eff-top">
                <span>🚩 Viento y partículas · <small>{ambience.wind_speed.toFixed(1)} u/s</small></span>
                <input
                  type="checkbox"
                  checked={ambience.wind_speed > 0}
                  disabled={!connected}
                  onchange={(e) =>
                    patch({ wind_speed: (e.currentTarget as HTMLInputElement).checked ? 4.5 : 0 })}
                />
              </div>
              {#if ambience.wind_speed > 0}
                <input
                  type="range"
                  min="0.5"
                  max="12"
                  step="0.5"
                  value={ambience.wind_speed}
                  disabled={!connected}
                  oninput={(e) => patch({ wind_speed: Number((e.currentTarget as HTMLInputElement).value) })}
                />
              {/if}
            </div>

            <div class="eff-card" class:on={ambience.fog_density > 0}>
              <div class="eff-top">
                <span>🌫️ Niebla atmosférica · <small>{Math.round(ambience.fog_density * 100)}%</small></span>
                <input
                  type="checkbox"
                  checked={ambience.fog_density > 0}
                  disabled={!connected}
                  onchange={(e) =>
                    patch({ fog_density: (e.currentTarget as HTMLInputElement).checked ? 0.25 : 0 })}
                />
              </div>
              {#if ambience.fog_density > 0}
                <input
                  type="range"
                  min="0.05"
                  max="0.9"
                  step="0.05"
                  value={ambience.fog_density}
                  disabled={!connected}
                  oninput={(e) =>
                    patch({ fog_density: Number((e.currentTarget as HTMLInputElement).value) })}
                />
              {/if}
            </div>

            <div class="eff-card" class:on={ambience.auto_lightning}>
              <div class="eff-top">
                <span>⚡ Relámpagos automáticos</span>
                <input
                  type="checkbox"
                  checked={ambience.auto_lightning}
                  disabled={!connected}
                  onchange={(e) =>
                    patch({ auto_lightning: (e.currentTarget as HTMLInputElement).checked })}
                />
              </div>
            </div>

            <button
              type="button"
              class="clear-effects-link"
              disabled={!connected}
              onclick={() => applyWeatherPreset(WEATHER_PRESETS[0])}
            >
              Quitar todos los efectos
            </button>
          </div>
        {/if}

        <button
          type="button"
          class="lightning-btn"
          disabled={!connected}
          onclick={onTriggerLightning}
        >
          ⚡ Lanzar relámpago
        </button>
      </section>

      <!-- Cielo y fondo -->
      <section class="sec-box">
        <div class="sec-head">
          <span>🖼️ Cielo y fondo</span>
        </div>
        <select
          class="sky-select"
          value={ambience.sky_preset}
          disabled={!connected}
          onchange={(e) =>
            patch({ sky_preset: (e.currentTarget as HTMLSelectElement).value as AmbientSettings['sky_preset'] })}
        >
          <option value="default">Predeterminado</option>
          <option value="twilight">Crepúsculo púrpura</option>
          <option value="starry">Noche estrellada</option>
          <option value="crimson">Cielo carmesí (Plano infernal)</option>
          <option value="cavern">Caverna / Subterráneo oscuro</option>
        </select>
        <p class="note">El fondo se conserva al cambiar la iluminación o los efectos.</p>
      </section>

      <button
        type="button"
        class="reset-btn"
        disabled={!connected}
        onclick={() => onChangeAmbience({ ...DEFAULT_AMBIENCE })}
      >
        ↺ Restablecer ambiente
      </button>
    </div>
  {/if}
</aside>

<style>
  .ambience-panel {
    position: absolute;
    top: 10px;
    right: 12px;
    width: 315px;
    max-height: calc(100% - 20px);
    background: #18181b;
    border: 1px solid #3f3f46;
    border-radius: 12px;
    color: #f4f4f5;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    z-index: 45;
    box-shadow: 0 18px 42px rgba(0, 0, 0, 0.72);
  }
  .ambience-panel.minimized {
    max-height: 42px;
  }
  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.55rem 0.8rem;
    background: #141417;
    border-bottom: 1px solid #27272a;
    font-size: 0.88rem;
  }
  .head-btns {
    display: flex;
    gap: 0.35rem;
  }
  .head-btns button {
    background: transparent;
    border: none;
    color: #a1a1aa;
    cursor: pointer;
    font-size: 0.9rem;
    padding: 2px 5px;
  }
  .panel-scroll {
    flex: 1;
    overflow-y: auto;
    padding: 0.7rem;
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
  }
  .preview-banner {
    border: 1px solid #27272a;
    border-radius: 9px;
    padding: 0.65rem;
    min-height: 82px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 0.6rem;
  }
  .compass-pill {
    align-self: flex-end;
    background: rgba(9, 9, 11, 0.75);
    border: 1px solid #3f3f46;
    border-radius: 8px;
    padding: 0.25rem 0.5rem;
    font-size: 0.73rem;
  }
  .preview-caption {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    font-size: 0.73rem;
    gap: 0.4rem;
  }
  .preview-caption small {
    background: rgba(9, 9, 11, 0.75);
    padding: 2px 6px;
    border-radius: 5px;
    white-space: nowrap;
  }
  .sec-box {
    background: #1f1f23;
    border: 1px solid #27272a;
    border-radius: 9px;
    padding: 0.6rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .sec-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.8rem;
    font-weight: 600;
  }
  .sec-head small {
    color: #a1a1aa;
    font-weight: 400;
  }
  .preset-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.35rem;
  }
  .preset-tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.2rem;
    background: #18181b;
    border: 1px solid #3f3f46;
    border-radius: 7px;
    color: #e4e4e7;
    padding: 0.42rem 0.25rem;
    font-size: 0.72rem;
    cursor: pointer;
  }
  .preset-tile.active {
    background: rgba(194, 65, 12, 0.28);
    border-color: #ea580c;
    color: #fff;
  }
  .preset-tile:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .link-toggle {
    background: transparent;
    border: none;
    color: #fb923c;
    font-size: 0.75rem;
    text-align: left;
    padding: 0;
    cursor: pointer;
  }
  .tune-box,
  .effects-stack {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  .range-row,
  .color-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.73rem;
    color: #d4d4d8;
  }
  .eff-card {
    background: #18181b;
    border: 1px solid #3f3f46;
    border-radius: 7px;
    padding: 0.45rem 0.55rem;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .eff-card.on {
    border-color: #ea580c;
  }
  .eff-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.75rem;
  }
  .eff-top small {
    color: #a1a1aa;
  }
  .note {
    margin: 0;
    font-size: 0.7rem;
    color: #a1a1aa;
  }
  .clear-effects-link {
    background: transparent;
    border: none;
    color: #fb923c;
    font-size: 0.74rem;
    cursor: pointer;
    padding: 0.15rem;
  }
  .lightning-btn {
    background: #18181b;
    border: 1px solid #3f3f46;
    border-radius: 7px;
    color: #fef08a;
    padding: 0.48rem;
    font-size: 0.78rem;
    font-weight: 600;
    cursor: pointer;
  }
  .lightning-btn:hover:not(:disabled) {
    border-color: #eab308;
  }
  .sky-select {
    background: #18181b;
    border: 1px solid #3f3f46;
    color: #f4f4f5;
    border-radius: 7px;
    padding: 0.45rem;
    font-size: 0.78rem;
  }
  .reset-btn {
    background: #27272a;
    border: 1px solid #3f3f46;
    color: #f4f4f5;
    border-radius: 8px;
    padding: 0.5rem;
    font-size: 0.78rem;
    cursor: pointer;
  }
</style>
