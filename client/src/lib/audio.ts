import type { AudioState } from './protocol';
import { sanitizeAudioUrl } from './security';

export const AMBIENT_TRACKS = [
  { id: 'tavern', label: '🍺 Taberna Acogedora', desc: 'Murmullo cálido, fuego y acordes suaves' },
  { id: 'dungeon', label: '🕯️ Mazmorra Profunda', desc: 'Dron oscuro, eco subterráneo y tensión' },
  { id: 'rain_storm', label: '⛈️ Lluvia y Truenos', desc: 'Lluvia constante sobre piedra y viento' },
  { id: 'battle', label: '⚔️ Tensión de Combate', desc: 'Pulso rítmico grave de batalla' },
  { id: 'forest', label: '🌲 Bosque Nocturno', desc: 'Brisa entre árboles y grillos suaves' },
] as const;

export const SFX_LIST = [
  { id: 'sword', label: '⚔️ Espada' },
  { id: 'magic', label: '✨ Conjuro' },
  { id: 'fireball', label: '🔥 Explosión' },
  { id: 'dice', label: '🎲 Dados' },
  { id: 'door', label: '🚪 Puerta' },
  { id: 'thunder', label: '⚡ Trueno' },
  { id: 'fanfare', label: '🎺 Victoria' },
] as const;

export class VttAudioEngine {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private activeNodes: AudioNode[] = [];
  private activeTimers: number[] = [];
  private htmlAudio: HTMLAudioElement | null = null;
  private volume = 0.45;
  private muted = false;
  private currentSignature = '';

  private ensureContext(): AudioContext | null {
    if (typeof window === 'undefined') return null;
    if (!this.ctx) {
      const AudioCtx =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
      if (!AudioCtx) return null;
      this.ctx = new AudioCtx();
      this.masterGain = this.ctx.createGain();
      this.masterGain.gain.value = this.muted ? 0 : this.volume;
      this.masterGain.connect(this.ctx.destination);
    }
    return this.ctx;
  }

  unlock() {
    const ctx = this.ensureContext();
    if (ctx && ctx.state === 'suspended') {
      ctx.resume().catch(() => {});
    }
  }

  setVolume(v: number) {
    this.volume = Math.max(0, Math.min(1, v));
    this.syncGain();
  }

  setMuted(m: boolean) {
    this.muted = m;
    this.syncGain();
  }

  private syncGain() {
    const effective = this.muted ? 0 : this.volume;
    if (this.masterGain && this.ctx) {
      this.masterGain.gain.setTargetAtTime(effective, this.ctx.currentTime, 0.05);
    }
    if (this.htmlAudio) {
      this.htmlAudio.volume = effective;
    }
  }

  stopAmbient() {
    this.currentSignature = '';
    for (const tid of this.activeTimers) {
      window.clearInterval(tid);
    }
    this.activeTimers = [];

    for (const node of this.activeNodes) {
      try {
        if ('stop' in node && typeof (node as AudioScheduledSourceNode).stop === 'function') {
          (node as AudioScheduledSourceNode).stop();
        }
        node.disconnect();
      } catch {
        // Nodo ya detenido
      }
    }
    this.activeNodes = [];

    if (this.htmlAudio) {
      this.htmlAudio.pause();
      this.htmlAudio.src = '';
      this.htmlAudio = null;
    }
  }

  applyState(state: AudioState) {
    if (!state.playing || state.track === 'none') {
      this.stopAmbient();
      return;
    }

    const sig = `${state.track}:${state.custom_url ?? ''}:${state.playing}`;
    if (sig === this.currentSignature) return;

    this.stopAmbient();
    this.currentSignature = sig;

    if (state.track === 'custom' && state.custom_url) {
      const safeUrl = sanitizeAudioUrl(state.custom_url);
      if (!safeUrl) {
        this.currentSignature = '';
        return;
      }
      const audio = new Audio(safeUrl);
      audio.loop = true;
      audio.volume = this.muted ? 0 : this.volume;
      audio.play().catch(() => {});
      this.htmlAudio = audio;
      return;
    }

    const ctx = this.ensureContext();
    if (!ctx || !this.masterGain) return;
    if (ctx.state === 'suspended') {
      ctx.resume().catch(() => {});
    }

    this.startProceduralAmbient(ctx, this.masterGain, state.track);
  }

  private createNoiseBuffer(ctx: AudioContext, seconds = 3): AudioBuffer {
    const len = Math.floor(ctx.sampleRate * seconds);
    const buf = ctx.createBuffer(1, len, ctx.sampleRate);
    const data = buf.getChannelData(0);
    let b0 = 0;
    let b1 = 0;
    let b2 = 0;
    for (let i = 0; i < len; i++) {
      const white = Math.random() * 2 - 1;
      b0 = 0.997 * b0 + white * 0.029;
      b1 = 0.985 * b1 + white * 0.032;
      b2 = 0.95 * b2 + white * 0.048;
      data[i] = (b0 + b1 + b2 + white * 0.015) * 0.35;
    }
    return buf;
  }

  private startProceduralAmbient(ctx: AudioContext, dest: AudioNode, track: string) {
    const noiseSrc = ctx.createBufferSource();
    noiseSrc.buffer = this.createNoiseBuffer(ctx, 4);
    noiseSrc.loop = true;

    const filter = ctx.createBiquadFilter();
    const ambGain = ctx.createGain();

    if (track === 'rain_storm') {
      filter.type = 'bandpass';
      filter.frequency.value = 950;
      filter.Q.value = 0.6;
      ambGain.gain.value = 0.38;
    } else if (track === 'forest') {
      filter.type = 'bandpass';
      filter.frequency.value = 520;
      filter.Q.value = 0.9;
      ambGain.gain.value = 0.2;
    } else if (track === 'dungeon') {
      filter.type = 'lowpass';
      filter.frequency.value = 190;
      ambGain.gain.value = 0.45;
      const osc = ctx.createOscillator();
      osc.type = 'sine';
      osc.frequency.value = 55;
      const oscGain = ctx.createGain();
      oscGain.gain.value = 0.14;
      osc.connect(oscGain).connect(dest);
      osc.start();
      this.activeNodes.push(osc, oscGain);
    } else if (track === 'tavern') {
      filter.type = 'lowpass';
      filter.frequency.value = 340;
      ambGain.gain.value = 0.28;
      // Acordes cálidos suaves periódicos
      const chords = [
        [220, 277.18, 329.63],
        [196, 246.94, 293.66],
        [174.61, 220, 261.63],
      ];
      let step = 0;
      const playChord = () => {
        if (!this.ctx || !this.masterGain) return;
        const notes = chords[step % chords.length];
        step++;
        const t = this.ctx.currentTime;
        for (const freq of notes) {
          const o = this.ctx.createOscillator();
          const g = this.ctx.createGain();
          o.type = 'triangle';
          o.frequency.value = freq;
          g.gain.setValueAtTime(0.001, t);
          g.gain.linearRampToValueAtTime(0.045, t + 0.12);
          g.gain.exponentialRampToValueAtTime(0.001, t + 1.8);
          o.connect(g).connect(this.masterGain);
          o.start(t);
          o.stop(t + 1.9);
        }
      };
      playChord();
      this.activeTimers.push(window.setInterval(playChord, 2600));
    } else if (track === 'battle') {
      filter.type = 'lowpass';
      filter.frequency.value = 260;
      ambGain.gain.value = 0.25;
      const pulse = () => {
        if (!this.ctx || !this.masterGain) return;
        const t = this.ctx.currentTime;
        const o = this.ctx.createOscillator();
        const g = this.ctx.createGain();
        o.type = 'sine';
        o.frequency.setValueAtTime(110, t);
        o.frequency.exponentialRampToValueAtTime(42, t + 0.25);
        g.gain.setValueAtTime(0.32, t);
        g.gain.exponentialRampToValueAtTime(0.001, t + 0.35);
        o.connect(g).connect(this.masterGain);
        o.start(t);
        o.stop(t + 0.38);
      };
      pulse();
      this.activeTimers.push(window.setInterval(pulse, 650));
    } else {
      filter.type = 'lowpass';
      filter.frequency.value = 300;
      ambGain.gain.value = 0.2;
    }

    noiseSrc.connect(filter).connect(ambGain).connect(dest);
    noiseSrc.start();
    this.activeNodes.push(noiseSrc, filter, ambGain);
  }

  playSfx(sfx: string) {
    if (this.muted) return;
    const ctx = this.ensureContext();
    if (!ctx || !this.masterGain) return;
    if (ctx.state === 'suspended') {
      ctx.resume().catch(() => {});
    }
    const t = ctx.currentTime;
    const dest = this.masterGain;

    if (sfx === 'dice') {
      for (let i = 0; i < 3; i++) {
        const o = ctx.createOscillator();
        const g = ctx.createGain();
        o.type = 'triangle';
        o.frequency.setValueAtTime(420 + i * 160 + Math.random() * 90, t + i * 0.045);
        g.gain.setValueAtTime(0.14, t + i * 0.045);
        g.gain.exponentialRampToValueAtTime(0.001, t + i * 0.045 + 0.06);
        o.connect(g).connect(dest);
        o.start(t + i * 0.045);
        o.stop(t + i * 0.045 + 0.07);
      }
    } else if (sfx === 'sword') {
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.type = 'sawtooth';
      o.frequency.setValueAtTime(980, t);
      o.frequency.exponentialRampToValueAtTime(220, t + 0.18);
      g.gain.setValueAtTime(0.24, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.22);
      o.connect(g).connect(dest);
      o.start(t);
      o.stop(t + 0.24);
    } else if (sfx === 'magic') {
      [523.25, 659.25, 783.99, 1046.5].forEach((freq, idx) => {
        const o = ctx.createOscillator();
        const g = ctx.createGain();
        o.type = 'sine';
        o.frequency.value = freq;
        g.gain.setValueAtTime(0.14, t + idx * 0.055);
        g.gain.exponentialRampToValueAtTime(0.001, t + idx * 0.055 + 0.35);
        o.connect(g).connect(dest);
        o.start(t + idx * 0.055);
        o.stop(t + idx * 0.055 + 0.38);
      });
    } else if (sfx === 'fireball' || sfx === 'thunder') {
      const src = ctx.createBufferSource();
      src.buffer = this.createNoiseBuffer(ctx, 1.1);
      const filt = ctx.createBiquadFilter();
      filt.type = 'lowpass';
      filt.frequency.setValueAtTime(sfx === 'fireball' ? 680 : 420, t);
      filt.frequency.exponentialRampToValueAtTime(85, t + 0.85);
      const g = ctx.createGain();
      g.gain.setValueAtTime(0.65, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.95);
      src.connect(filt).connect(g).connect(dest);
      src.start(t);
      src.stop(t + 1.0);
    } else if (sfx === 'door') {
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.type = 'sawtooth';
      o.frequency.setValueAtTime(160, t);
      o.frequency.linearRampToValueAtTime(215, t + 0.18);
      o.frequency.linearRampToValueAtTime(140, t + 0.34);
      g.gain.setValueAtTime(0.16, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.36);
      o.connect(g).connect(dest);
      o.start(t);
      o.stop(t + 0.38);
    } else if (sfx === 'fanfare') {
      [261.63, 329.63, 392.0, 523.25].forEach((freq, idx) => {
        const o = ctx.createOscillator();
        const g = ctx.createGain();
        o.type = 'triangle';
        o.frequency.value = freq;
        const start = t + idx * 0.11;
        g.gain.setValueAtTime(0.22, start);
        g.gain.exponentialRampToValueAtTime(0.001, start + (idx === 3 ? 0.65 : 0.22));
        o.connect(g).connect(dest);
        o.start(start);
        o.stop(start + 0.7);
      });
    }
  }

  dispose() {
    this.stopAmbient();
    if (this.ctx) {
      this.ctx.close().catch(() => {});
      this.ctx = null;
    }
  }
}
