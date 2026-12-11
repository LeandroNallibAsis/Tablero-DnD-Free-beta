import type { ClientMessage, ServerMessage } from './protocol';

export type ConnectionStatus = 'disconnected' | 'connecting' | 'connected';

export interface WsCallbacks {
  onStatusChange?: (status: ConnectionStatus) => void;
  onLatency?: (ms: number) => void;
  onMessage?: (msg: ServerMessage) => void;
}

export function getApiBase(): string {
  const isViteDev = window.location.port === '5173';
  if (isViteDev) {
    return `${window.location.protocol}//${window.location.hostname || 'localhost'}:3000`;
  }
  return '';
}

export class VttSocket {
  private ws: WebSocket | null = null;
  private pingInterval: number | null = null;
  private connectionSeq = 0;
  private callbacks: WsCallbacks;

  constructor(callbacks: WsCallbacks) {
    this.callbacks = callbacks;
  }

  connect(
    roomId: string,
    userName: string,
    isGm = false,
    gmSecret = '',
    opts?: { sessionToken?: string; inviteCode?: string }
  ) {
    this.disconnect();
    const seq = ++this.connectionSeq;
    this.callbacks.onStatusChange?.('connecting');

    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const isViteDev = window.location.port === '5173';
    const host = isViteDev
      ? `${window.location.hostname || 'localhost'}:3000`
      : window.location.host;
    const url = `${protocol}//${host}/ws/${encodeURIComponent(roomId)}`;

    const ws = new WebSocket(url);
    this.ws = ws;

    ws.onopen = () => {
      if (seq !== this.connectionSeq || this.ws !== ws) return;
      this.callbacks.onStatusChange?.('connected');
      this.send({
        type: 'join',
        user_name: userName,
        is_gm: isGm,
        gm_secret: gmSecret || undefined,
        session_token: opts?.sessionToken || undefined,
        invite_code: opts?.inviteCode || undefined,
      });
      this.sendPing();
      this.pingInterval = window.setInterval(() => this.sendPing(), 3000);
    };

    ws.onmessage = (event) => {
      if (seq !== this.connectionSeq || this.ws !== ws) return;
      try {
        const data = JSON.parse(event.data) as ServerMessage;
        if (data.type === 'pong') {
          const rtt = Math.max(0, Math.round(Math.floor(performance.now()) - data.timestamp));
          this.callbacks.onLatency?.(rtt);
          return;
        }
        this.callbacks.onMessage?.(data);
      } catch (err) {
        console.error('Error parseando mensaje WS:', err);
      }
    };

    ws.onclose = () => {
      if (seq !== this.connectionSeq || this.ws !== ws) return;
      this.cleanupTimer();
      this.callbacks.onStatusChange?.('disconnected');
    };

    ws.onerror = () => {
      if (seq !== this.connectionSeq || this.ws !== ws) return;
      this.cleanupTimer();
      this.callbacks.onStatusChange?.('disconnected');
    };
  }

  send(msg: ClientMessage) {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(msg));
    }
  }

  private sendPing() {
    this.send({ type: 'ping', timestamp: Math.floor(performance.now()) });
  }

  private cleanupTimer() {
    if (this.pingInterval !== null) {
      clearInterval(this.pingInterval);
      this.pingInterval = null;
    }
  }

  disconnect() {
    this.connectionSeq += 1;
    this.cleanupTimer();
    if (this.ws) {
      this.ws.onopen = null;
      this.ws.onmessage = null;
      this.ws.onclose = null;
      this.ws.onerror = null;
      this.ws.close();
      this.ws = null;
    }
    this.callbacks.onStatusChange?.('disconnected');
  }
}
