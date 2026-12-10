import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_AUDIO_STATE,
  DEFAULT_GRID_CONFIG,
  createCleanCampaignSessionState,
} from '../src/lib/campaignSession.ts';
import {
  escapeHtml,
  isSafeMediaUrl,
  sanitizeAudioUrl,
  sanitizeMediaUrl,
} from '../src/lib/security.ts';
import { VttSocket, type ConnectionStatus } from '../src/lib/ws.ts';

function setupMockWsEnv() {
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

  const sockets: MockWs[] = [];
  const prevWindow = (globalThis as Record<string, unknown>).window;
  const prevWs = (globalThis as Record<string, unknown>).WebSocket;
  (globalThis as Record<string, unknown>).window = {
    location: { protocol: 'http:', host: 'localhost:3000', port: '3000', hostname: 'localhost' },
    setInterval: () => 1,
  };
  (globalThis as Record<string, unknown>).WebSocket = MockWs;

  return {
    sockets,
    restore() {
      (globalThis as Record<string, unknown>).window = prevWindow;
      (globalThis as Record<string, unknown>).WebSocket = prevWs;
    },
  };
}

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

test('Case A: DM switching campaigns clears all Campaign A data and starts unprivileged in Campaign B', () => {
  const env = setupMockWsEnv();
  try {
    const cleanB = createCleanCampaignSessionState('camp-b');
    assert.equal(cleanB.isGm, false);
    assert.equal(cleanB.gmSecret, '');
    assert.equal(cleanB.viewAsPlayer, false);
    assert.equal(cleanB.campaignReady, false);
    assert.deepEqual(cleanB.tokens, []);
    assert.deepEqual(cleanB.scenes, []);
    assert.equal(cleanB.activeSceneId, '');
    assert.deepEqual(cleanB.handouts, []);
    assert.equal(cleanB.presentedHandout, null);
    assert.deepEqual(cleanB.pins, []);
    assert.equal(cleanB.activePinPopup, null);
    assert.deepEqual(cleanB.drawings, []);
    assert.deepEqual(cleanB.walls, []);
    assert.deepEqual(cleanB.props, []);
    assert.deepEqual(cleanB.templates, []);
    assert.deepEqual(cleanB.fogReveals, []);
    assert.equal(cleanB.fogEnabled, false);
    assert.deepEqual(cleanB.roomUsers, []);
    assert.equal(cleanB.mapUrl, null);
    assert.deepEqual(cleanB.grid, DEFAULT_GRID_CONFIG);
    assert.deepEqual(cleanB.audioState, DEFAULT_AUDIO_STATE);
    assert.equal(cleanB.round, 1);
    assert.equal(cleanB.activeTurnId, null);
    assert.equal(cleanB.messages.length, 1);
    assert.equal(cleanB.campaign.id, 'camp-b');

    const client = new VttSocket({});
    client.connect('camp-a', 'DM', true, 'pin-a');
    env.sockets[0].onopen?.();
    assert.equal(JSON.parse(env.sockets[0].sent[0]).gm_secret, 'pin-a');

    // Switch to Campaign B: disconnect + reset + unprivileged join
    client.disconnect();
    client.connect('camp-b', 'DM', false, '');
    env.sockets[1].onopen?.();
    const joinB = JSON.parse(env.sockets[1].sent[0]);
    assert.equal(joinB.type, 'join');
    assert.equal(joinB.is_gm, false);
    assert.equal(joinB.gm_secret, undefined);
    client.disconnect();
  } finally {
    env.restore();
  }
});

test('Case B: Player switching campaigns retains no selections, modals, tools, or Campaign A data', () => {
  const clean = createCleanCampaignSessionState('camp-b');
  assert.equal(clean.selectedTokenId, null);
  assert.deepEqual(clean.selectedTokenIds, []);
  assert.equal(clean.openSheetTokenId, null);
  assert.equal(clean.editingTokenId, null);
  assert.equal(clean.miniatureTargetTokenId, null);
  assert.equal(clean.tool, 'select');
  assert.equal(clean.activeLayer, 'tokens');
  assert.equal(clean.showJournal, false);
  assert.equal(clean.showBestiary, false);
  assert.equal(clean.showAssetsProps, false);
  assert.equal(clean.showLoot, false);
  assert.equal(clean.showJukebox, false);
  assert.equal(clean.openMenu, null);
});

test('Case C: VttSocket discards late messages and close events from previous connection A after switching to B', () => {
  const env = setupMockWsEnv();
  try {
    const received: unknown[] = [];
    const statuses: ConnectionStatus[] = [];
    const client = new VttSocket({
      onMessage: (msg) => received.push(msg),
      onStatusChange: (s) => statuses.push(s),
    });

    client.connect('camp-a', 'DM', true, 'secret-a');
    const wsA = env.sockets[0];
    const staleOnMessage = wsA.onmessage;
    const staleOnClose = wsA.onclose;
    wsA.onopen?.();

    client.connect('camp-b', 'DM', false, '');
    const wsB = env.sockets[1];
    wsB.onopen?.();

    // Late message and close from socket A must not mutate or disconnect B
    staleOnMessage?.({ data: JSON.stringify({ type: 'turn_updated', round: 99, active_turn_id: 'tok-a' }) });
    staleOnClose?.();

    assert.equal(received.length, 0);
    assert.equal(statuses[statuses.length - 1], 'connected');

    // Messages on active socket B still arrive normally
    wsB.onmessage?.({ data: JSON.stringify({ type: 'turn_updated', round: 1, active_turn_id: null }) });
    assert.equal(received.length, 1);
    client.disconnect();
  } finally {
    env.restore();
  }
});

test('Case D & Case E: Reconnect after disconnect starts unprivileged, and entering new campaign with valid PIN authenticates DM', () => {
  const env = setupMockWsEnv();
  try {
    const client = new VttSocket({});

    // DM connected to A
    client.connect('camp-a', 'Master', true, 'pin-a');
    env.sockets[0].onopen?.();
    assert.equal(JSON.parse(env.sockets[0].sent[0]).is_gm, true);

    // Case D: Disconnect -> reset state -> reconnect to same room as regular player (no unintended DM recovery)
    client.disconnect();
    const afterDisconnect = createCleanCampaignSessionState('camp-a');
    assert.equal(afterDisconnect.isGm, false);
    assert.equal(afterDisconnect.gmSecret, '');
    client.connect('camp-a', 'Master', afterDisconnect.isGm, afterDisconnect.gmSecret);
    env.sockets[1].onopen?.();
    const reconnectJoin = JSON.parse(env.sockets[1].sent[0]);
    assert.equal(reconnectJoin.is_gm, false);
    assert.equal(reconnectJoin.gm_secret, undefined);

    // Case E: Enter Campaign B with Campaign B's valid PIN
    client.disconnect();
    client.connect('camp-b', 'Master', true, 'pin-b-valid');
    env.sockets[2].onopen?.();
    const dmJoinB = JSON.parse(env.sockets[2].sent[0]);
    assert.equal(dmJoinB.is_gm, true);
    assert.equal(dmJoinB.gm_secret, 'pin-b-valid');
    assert.ok(env.sockets[2].url.endsWith('/ws/camp-b'));
    client.disconnect();
  } finally {
    env.restore();
  }
});
