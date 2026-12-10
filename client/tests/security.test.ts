import test from 'node:test';
import assert from 'node:assert/strict';
import {
  escapeHtml,
  isSafeMediaUrl,
  sanitizeAudioUrl,
  sanitizeMediaUrl,
} from '../src/lib/security.ts';
import { VttSocket } from '../src/lib/ws.ts';

test('escapeHtml escapes HTML special chars while keeping Spanish accents and normal text', () => {
  assert.equal(escapeHtml('<script>alert(1)</script>'), '&lt;script&gt;alert(1)&lt;/script&gt;');
  assert.equal(
    escapeHtml('<img src=x onerror=alert(1)>'),
    '&lt;img src=x onerror=alert(1)&gt;'
  );
  assert.equal(
    escapeHtml(`El dragón "Fafnir" & el héroe 'Óscar' < 10 > 2`),
    'El dragón &quot;Fafnir&quot; &amp; el héroe &#39;Óscar&#39; &lt; 10 &gt; 2'
  );
  assert.equal(escapeHtml(null), '');
  assert.equal(escapeHtml(undefined), '');
  assert.equal(escapeHtml(42), '42');
});

test('sanitizeMediaUrl allows safe https, http, relative paths, and raster data URIs', () => {
  assert.equal(
    sanitizeMediaUrl('https://example.com/map.png?size=large'),
    'https://example.com/map.png?size=large'
  );
  assert.equal(sanitizeMediaUrl('http://localhost:3000/avatar.webp'), 'http://localhost:3000/avatar.webp');
  assert.equal(sanitizeMediaUrl('/favicon.svg'), '/favicon.svg');
  assert.equal(sanitizeMediaUrl('./assets/token.png'), './assets/token.png');

  const pngData =
    'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
  const webpData = 'data:image/webp;base64,UklGRh4AAABXRUJQVlA4TBEAAAAvAAAAAAfQ//73v/+BiOh/AAA=';
  assert.equal(sanitizeMediaUrl(pngData), pngData);
  assert.equal(sanitizeMediaUrl(webpData), webpData);
  assert.equal(isSafeMediaUrl(pngData), true);
});

test('sanitizeMediaUrl rejects javascript:, data:text/html, data:image/svg+xml, protocol-relative, and malformed URLs', () => {
  assert.equal(sanitizeMediaUrl('javascript:alert(1)'), null);
  assert.equal(sanitizeMediaUrl('  JAVASCRIPT:alert(1)  '), null);
  assert.equal(sanitizeMediaUrl('java\nscript:alert(1)'), null);
  assert.equal(sanitizeMediaUrl('data:text/html,<script>alert(1)</script>'), null);
  assert.equal(
    sanitizeMediaUrl('data:image/svg+xml;base64,PHN2ZyBvbmxvYWQ9YWxlcnQoMSk+PC9zdmc+'),
    null
  );
  assert.equal(sanitizeMediaUrl('data:image/svg+xml,<svg onload=alert(1)>'), null);
  assert.equal(sanitizeMediaUrl('//evil.example/payload.png'), null);
  assert.equal(sanitizeMediaUrl('vbscript:msgbox(1)'), null);
  assert.equal(sanitizeMediaUrl('file:///C:/Windows/win.ini'), null);
  assert.equal(sanitizeMediaUrl('not a valid url'), null);
  assert.equal(sanitizeMediaUrl('   '), null);
  assert.equal(isSafeMediaUrl('javascript:alert(1)'), false);
});

test('sanitizeAudioUrl validates audio sources and rejects HTML/SVG/JS payloads', () => {
  assert.equal(sanitizeAudioUrl('https://cdn.example.com/tavern.mp3'), 'https://cdn.example.com/tavern.mp3');
  assert.equal(sanitizeAudioUrl('/audio/rain.ogg'), '/audio/rain.ogg');
  assert.equal(sanitizeAudioUrl('data:audio/mpeg;base64,SUQzBAAAAAA='), 'data:audio/mpeg;base64,SUQzBAAAAAA=');
  assert.equal(sanitizeAudioUrl('javascript:alert(1)'), null);
  assert.equal(sanitizeAudioUrl('data:image/svg+xml;base64,PHN2Zz4='), null);
  assert.equal(sanitizeAudioUrl('data:text/html,<script>alert(1)</script>'), null);
  assert.equal(sanitizeAudioUrl('//evil.example/sound.mp3'), null);
});

test('VttSocket ignores late events from replaced connections and sends unprivileged join when requested', () => {
  const sockets: MockWs[] = [];
  class MockWs {
    static OPEN = 1;
    readyState = 1;
    sent: string[] = [];
    url: string;
    onopen: (() => void) | null = null;
    onmessage: ((ev: { data: string }) => void) | null = null;
    onclose: (() => void) | null = null;
    onerror: (() => void) | null = null;
    constructor(url: string) {
      this.url = url;
      sockets.push(this);
    }
    send(payload: string) {
      this.sent.push(payload);
    }
    close() {
      this.readyState = 3;
    }
  }

  const prevWindow = (globalThis as Record<string, unknown>).window;
  const prevWs = (globalThis as Record<string, unknown>).WebSocket;
  (globalThis as Record<string, unknown>).window = {
    location: { protocol: 'http:', host: 'localhost:3000', port: '3000', hostname: 'localhost' },
    setInterval: () => 1,
  };
  (globalThis as Record<string, unknown>).WebSocket = MockWs;

  try {
    const received: unknown[] = [];
    const client = new VttSocket({
      onMessage: (msg) => received.push(msg),
    });

    client.connect('room-a', 'DM', true, 'secret-a');
    const wsA = sockets[0];
    const staleOnMessage = wsA.onmessage;
    wsA.onopen?.();
    assert.equal(JSON.parse(wsA.sent[0]).gm_secret, 'secret-a');
    assert.equal(JSON.parse(wsA.sent[0]).is_gm, true);

    client.connect('room-b', 'DM', false, '');
    const wsB = sockets[1];
    wsB.onopen?.();
    const joinB = JSON.parse(wsB.sent[0]);
    assert.equal(joinB.type, 'join');
    assert.equal(joinB.is_gm, false);
    assert.equal('gm_secret' in joinB && joinB.gm_secret !== undefined, false);

    // Late message from old socket A must be ignored
    staleOnMessage?.({ data: JSON.stringify({ type: 'turn_updated', round: 99, active_turn_id: null }) });
    assert.equal(received.length, 0);

    client.disconnect();
  } finally {
    (globalThis as Record<string, unknown>).window = prevWindow;
    (globalThis as Record<string, unknown>).WebSocket = prevWs;
  }
});
