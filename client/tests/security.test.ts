import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_AUDIO_STATE,
  DEFAULT_GRID_CONFIG,
  buildAuthHeaders,
  createCleanCampaignSessionState,
  isCampaignLoading,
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

/**
 * Mirrors App.svelte's session lifecycle (VttSocket + resetCampaignSessionState +
 * campaignReady / isCampaignLoading + preserved global preferences).
 */
function createSessionHarness() {
  let status: ConnectionStatus = 'disconnected';
  let roomId = 'mesa-1';
  let lastConnectedRoomId: string | null = null;
  let state = createCleanCampaignSessionState(roomId);
  // Group B: global user preferences
  const prefs = {
    userName: 'Aventurero',
    lightTheme: true,
    graphicsQuality: 'medium' as const,
    audioVolume: 0.8,
    audioMuted: true,
    view3D: true,
    macros: [{ id: 'm1', name: 'Iniciativa', command: '1d20+4' }],
  };

  const resetCampaignSessionState = (targetRoomId: string) => {
    state = createCleanCampaignSessionState(targetRoomId);
  };

  const socket = new VttSocket({
    onStatusChange: (nextStatus) => {
      status = nextStatus;
      if (nextStatus === 'disconnected') {
        state.latencyMs = null;
        state.campaignReady = false;
      }
    },
    onMessage: (msg) => {
      if (msg.type === 'welcome') {
        state.tokens = msg.tokens;
        state.scenes = msg.scenes;
        state.activeSceneId = msg.active_scene_id;
        state.handouts = msg.handouts ?? [];
        state.pins = msg.pins ?? [];
        if (msg.campaign) state.campaign = msg.campaign;
        state.campaignReady = true;
      } else if (msg.type === 'join_result') {
        state.isGm = msg.is_gm;
        if (!msg.is_gm) state.viewAsPlayer = false;
      } else if (msg.type === 'turn_updated') {
        state.round = msg.round;
        state.activeTurnId = msg.active_turn_id;
      }
    },
  });

  return {
    get status() {
      return status;
    },
    get roomId() {
      return roomId;
    },
    get state() {
      return state;
    },
    get prefs() {
      return prefs;
    },
    get loading() {
      return isCampaignLoading(status, state.campaignReady);
    },
    connect(nextIsGm = false, nextSecret = '') {
      const targetRoom = roomId.trim();
      if (!targetRoom) return;
      if (lastConnectedRoomId !== null && lastConnectedRoomId !== targetRoom) {
        resetCampaignSessionState(targetRoom);
      }
      state.isGm = nextIsGm;
      state.gmSecret = nextSecret;
      state.campaignReady = false;
      lastConnectedRoomId = targetRoom;
      socket.connect(targetRoom, prefs.userName, nextIsGm, nextSecret);
    },
    updateRoomId(nextRoomId: string) {
      if (nextRoomId === roomId) return;
      if (lastConnectedRoomId !== null && nextRoomId.trim() !== lastConnectedRoomId) {
        resetCampaignSessionState(nextRoomId);
        lastConnectedRoomId = null;
      } else if (state.isGm || state.gmSecret || state.viewAsPlayer) {
        state.isGm = false;
        state.gmSecret = '';
        state.viewAsPlayer = false;
      }
      roomId = nextRoomId;
    },
    selectCampaign(nextRoomId: string) {
      socket.disconnect();
      resetCampaignSessionState(nextRoomId);
      roomId = nextRoomId;
      lastConnectedRoomId = nextRoomId;
      socket.connect(nextRoomId, prefs.userName, false, '');
    },
    disconnect() {
      socket.disconnect();
      lastConnectedRoomId = null;
      resetCampaignSessionState(roomId);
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
  assert.equal(sanitizeMediaUrl('/\\evil.example/payload.png'), null);
  assert.equal(sanitizeMediaUrl('./\\evil.png'), null);
  assert.equal(sanitizeMediaUrl('../\\evil.png'), null);
  assert.equal(sanitizeMediaUrl('data:image/png;base64,   '), null);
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
  assert.equal(sanitizeAudioUrl('/\\evil.example/sound.mp3'), null);
  assert.equal(sanitizeAudioUrl('data:audio/mpeg;base64,   '), null);
});

test('Loading transition: stays in loading across connecting and connected-before-welcome, clears on welcome or disconnect/error', () => {
  const env = setupMockWsEnv();
  try {
    const h = createSessionHarness();
    assert.equal(h.loading, false);
    assert.equal(h.state.campaignReady, false);

    // 1. Connecting -> loading is true
    h.connect(false, '');
    assert.equal(h.status, 'connecting');
    assert.equal(h.state.campaignReady, false);
    assert.equal(h.loading, true);

    // 2. WebSocket opened (`connected`), before `welcome` -> MUST STILL be loading
    const ws1 = env.sockets[0];
    ws1.onopen?.();
    assert.equal(h.status, 'connected');
    assert.equal(h.state.campaignReady, false);
    assert.equal(h.loading, true);

    // 3. `welcome` arrives -> campaignReady becomes true and loading ends
    ws1.onmessage?.({
      data: JSON.stringify({
        type: 'welcome',
        room_id: 'mesa-1',
        tokens: [],
        scenes: [{ id: 's1', name: 'Escena 1' }],
        active_scene_id: 's1',
      }),
    });
    assert.equal(h.state.campaignReady, true);
    assert.equal(h.loading, false);

    // 4. Connection drop / error while waiting for welcome on next campaign does not hang
    h.selectCampaign('camp-fail');
    const ws2 = env.sockets[1];
    assert.equal(h.loading, true);
    ws2.onopen?.();
    assert.equal(h.loading, true);
    ws2.onerror?.();
    assert.equal(h.status, 'disconnected');
    assert.equal(h.state.campaignReady, false);
    assert.equal(h.loading, false);

    // 5. Same for `onclose` during `connecting`
    h.connect(false, '');
    assert.equal(h.loading, true);
    env.sockets[2].onclose?.();
    assert.equal(h.status, 'disconnected');
    assert.equal(h.loading, false);
  } finally {
    env.restore();
  }
});

test('Case A & B: Switching campaigns resets campaign data and ephemeral UI while preserving global preferences', () => {
  const env = setupMockWsEnv();
  try {
    const h = createSessionHarness();
    h.connect(true, 'pin-a');
    const wsA = env.sockets[0];
    wsA.onopen?.();
    wsA.onmessage?.({
      data: JSON.stringify({
        type: 'welcome',
        room_id: 'mesa-1',
        tokens: [{ id: 't1', label: 'Dragón Alfa' }],
        scenes: [{ id: 's1', name: 'Cueva Alfa' }],
        active_scene_id: 's1',
        handouts: [{ id: 'h1', title: 'Secreto Alfa' }],
        pins: [{ id: 'p1', title: 'Pin Alfa' }],
      }),
    });
    wsA.onmessage?.({ data: JSON.stringify({ type: 'join_result', is_gm: true }) });

    // Simulate dirty ephemeral UI state in Campaign A
    h.state.showHelp = true;
    h.state.showBestiary = true;
    h.state.selectedTokenId = 't1';
    h.state.newTokenLabel = 'Jefe Secreto';
    h.state.newTokenColor = '#ff0000';
    h.state.newTokenSize = 3;
    h.state.newTokenLayer = 'gm';
    h.state.newTokenHp = 120;
    h.state.newTokenAc = 19;
    h.state.awardXpAmount = 500;
    h.state.newMacroName = 'Bola';
    h.state.newMacroCmd = '8d6';

    // Switch to Campaign B
    h.selectCampaign('camp-b');
    assert.equal(h.roomId, 'camp-b');
    assert.equal(h.loading, true);
    assert.equal(h.state.campaignReady, false);
    assert.equal(h.state.isGm, false);
    assert.equal(h.state.gmSecret, '');
    assert.deepEqual(h.state.tokens, []);
    assert.deepEqual(h.state.scenes, []);
    assert.deepEqual(h.state.handouts, []);
    assert.deepEqual(h.state.pins, []);
    assert.deepEqual(h.state.grid, DEFAULT_GRID_CONFIG);
    assert.deepEqual(h.state.audioState, DEFAULT_AUDIO_STATE);

    // Group C ephemeral UI state reset
    assert.equal(h.state.showHelp, false);
    assert.equal(h.state.showBestiary, false);
    assert.equal(h.state.selectedTokenId, null);
    assert.equal(h.state.newTokenLabel, 'Orco');
    assert.equal(h.state.newTokenColor, '#22c55e');
    assert.equal(h.state.newTokenSize, 1);
    assert.equal(h.state.newTokenLayer, 'tokens');
    assert.equal(h.state.newTokenHp, 15);
    assert.equal(h.state.newTokenAc, 13);
    assert.equal(h.state.awardXpAmount, 100);
    assert.equal(h.state.newMacroName, '');
    assert.equal(h.state.newMacroCmd, '');

    // Group B global user preferences preserved
    assert.equal(h.prefs.lightTheme, true);
    assert.equal(h.prefs.audioVolume, 0.8);
    assert.equal(h.prefs.audioMuted, true);
    assert.equal(h.prefs.graphicsQuality, 'medium');
    assert.equal(h.prefs.view3D, true);
    assert.equal(h.prefs.macros.length, 1);

    // Outgoing join to Campaign B is unprivileged with no PIN
    const wsB = env.sockets[1];
    wsB.onopen?.();
    const joinB = JSON.parse(wsB.sent[0]);
    assert.equal(joinB.is_gm, false);
    assert.equal(joinB.gm_secret, undefined);
    // Still loading until Campaign B's `welcome` arrives
    assert.equal(h.loading, true);

    wsB.onmessage?.({
      data: JSON.stringify({
        type: 'welcome',
        room_id: 'camp-b',
        tokens: [{ id: 't2', label: 'Goblin Beta' }],
        scenes: [{ id: 's2', name: 'Taberna Beta' }],
        active_scene_id: 's2',
      }),
    });
    assert.equal(h.loading, false);
    assert.equal(h.state.tokens.length, 1);
    assert.equal(h.state.tokens[0].label, 'Goblin Beta');
    h.disconnect();
  } finally {
    env.restore();
  }
});

test('Case C: Late welcome/turn/close events from previous connection A cannot mutate new session B', () => {
  const env = setupMockWsEnv();
  try {
    const h = createSessionHarness();
    h.connect(true, 'secret-a');
    const wsA = env.sockets[0];
    const staleOnMessage = wsA.onmessage;
    const staleOnClose = wsA.onclose;
    wsA.onopen?.();

    h.selectCampaign('camp-b');
    const wsB = env.sockets[1];
    wsB.onopen?.();
    assert.equal(h.loading, true);

    // Late welcome, turn update, and close from socket A must all be dropped
    staleOnMessage?.({
      data: JSON.stringify({
        type: 'welcome',
        room_id: 'mesa-1',
        tokens: [{ id: 't-stale', label: 'Stale' }],
        scenes: [],
        active_scene_id: 'stale-scene',
      }),
    });
    staleOnMessage?.({ data: JSON.stringify({ type: 'turn_updated', round: 99, active_turn_id: 't-stale' }) });
    staleOnClose?.();

    assert.equal(h.status, 'connected');
    assert.equal(h.state.campaignReady, false);
    assert.equal(h.loading, true);
    assert.deepEqual(h.state.tokens, []);
    assert.equal(h.state.round, 1);
    h.disconnect();
  } finally {
    env.restore();
  }
});

test('Case D & Case E: Reconnect clears prior DM privileges, and DM login with new PIN authenticates cleanly', () => {
  const env = setupMockWsEnv();
  try {
    const h = createSessionHarness();
    h.connect(true, 'pin-a');
    env.sockets[0].onopen?.();
    env.sockets[0].onmessage?.({ data: JSON.stringify({ type: 'join_result', is_gm: true }) });
    assert.equal(h.state.isGm, true);

    // Case D: Disconnect -> reconnect without DM credentials
    h.disconnect();
    assert.equal(h.state.isGm, false);
    assert.equal(h.state.gmSecret, '');
    assert.equal(h.loading, false);

    h.connect(false, '');
    env.sockets[1].onopen?.();
    const reconnectJoin = JSON.parse(env.sockets[1].sent[0]);
    assert.equal(reconnectJoin.is_gm, false);
    assert.equal(reconnectJoin.gm_secret, undefined);

    // Case E: Switch to Campaign B and then authenticate with Campaign B's PIN
    h.selectCampaign('camp-b');
    env.sockets[2].onopen?.();
    assert.equal(JSON.parse(env.sockets[2].sent[0]).is_gm, false);

    h.disconnect();
    h.connect(true, 'pin-b-valid');
    env.sockets[3].onopen?.();
    const dmJoinB = JSON.parse(env.sockets[3].sent[0]);
    assert.equal(dmJoinB.is_gm, true);
    assert.equal(dmJoinB.gm_secret, 'pin-b-valid');
    assert.ok(env.sockets[3].url.endsWith('/ws/camp-b'));
    h.disconnect();

    // Unexpected close on Campaign A as DM followed by manual roomId change clears credentials and tokens
    h.updateRoomId('camp-a');
    h.connect(true, 'pin-a-secret');
    const wsDropA = env.sockets[4];
    wsDropA.onopen?.();
    wsDropA.onmessage?.({
      data: JSON.stringify({
        type: 'welcome',
        room_id: 'camp-a',
        tokens: [{ id: 'ta1', label: 'Secreto A' }],
        scenes: [{ id: 'sa1', name: 'Cueva A' }],
        active_scene_id: 'sa1',
      }),
    });
    wsDropA.onmessage?.({ data: JSON.stringify({ type: 'join_result', is_gm: true }) });
    assert.equal(h.state.isGm, true);
    assert.equal(h.state.tokens.length, 1);

    // Unexpected network drop (no explicit handleDisconnect)
    wsDropA.onclose?.();
    assert.equal(h.status, 'disconnected');

    // User manually types a different roomId and connects with current isGm/gmSecret values
    h.updateRoomId('camp-c');
    assert.equal(h.state.isGm, false);
    assert.equal(h.state.gmSecret, '');
    assert.deepEqual(h.state.tokens, []);

    h.connect(h.state.isGm, h.state.gmSecret);
    const wsC = env.sockets[5];
    wsC.onopen?.();
    const joinC = JSON.parse(wsC.sent[0]);
    assert.equal(joinC.is_gm, false);
    assert.equal(joinC.gm_secret, undefined);
    assert.ok(wsC.url.endsWith('/ws/camp-c'));

    // User can subsequently enter Campaign C's valid PIN and authenticate cleanly
    h.disconnect();
    h.connect(true, 'pin-c-valid');
    env.sockets[6].onopen?.();
    const dmJoinC = JSON.parse(env.sockets[6].sent[0]);
    assert.equal(dmJoinC.is_gm, true);
    assert.equal(dmJoinC.gm_secret, 'pin-c-valid');
    h.disconnect();
  } finally {
    env.restore();
  }
});

test('Manual roomId change while disconnected clears typed DM credentials and preserves global prefs; rapid connected switching isolates state', () => {
  const env = setupMockWsEnv();
  try {
    const h = createSessionHarness();

    // 1. Enter room A as DM
    h.updateRoomId('sala-a');
    h.connect(true, 'pin-a');
    const wsA = env.sockets[0];
    wsA.onopen?.();
    wsA.onmessage?.({
      data: JSON.stringify({
        type: 'welcome',
        room_id: 'sala-a',
        tokens: [{ id: 't1', label: 'Aventurero A' }],
        scenes: [{ id: 's1', name: 'Sala A' }],
        active_scene_id: 's1',
      }),
    });
    wsA.onmessage?.({ data: JSON.stringify({ type: 'join_result', is_gm: true }) });
    assert.equal(h.state.isGm, true);

    // 2. Disconnect
    h.disconnect();
    assert.equal(h.status, 'disconnected');
    assert.equal(h.state.isGm, false);
    assert.equal(h.state.gmSecret, '');

    // 3. While disconnected, user manually enables DM mode and types a PIN
    h.state.isGm = true;
    h.state.gmSecret = 'pin-a-manual';
    h.state.viewAsPlayer = true;

    // 4. User changes roomId manually to sala-b without reconnecting
    h.updateRoomId('sala-b');

    // 5. Credentials and privileges are immediately cleared; global prefs remain intact
    assert.equal(h.roomId, 'sala-b');
    assert.equal(h.state.isGm, false);
    assert.equal(h.state.gmSecret, '');
    assert.equal(h.state.viewAsPlayer, false);
    assert.equal(h.prefs.lightTheme, true);
    assert.equal(h.prefs.audioVolume, 0.8);
    assert.equal(h.prefs.graphicsQuality, 'medium');
    assert.equal(h.prefs.macros.length, 1);

    // 6. Reconnects without inherited privileges
    h.connect(h.state.isGm, h.state.gmSecret);
    const wsBPlayer = env.sockets[1];
    wsBPlayer.onopen?.();
    const joinBPlayer = JSON.parse(wsBPlayer.sent[0]);
    assert.equal(joinBPlayer.is_gm, false);
    assert.equal(joinBPlayer.gm_secret, undefined);
    assert.ok(wsBPlayer.url.endsWith('/ws/sala-b'));

    // 7. Enter valid PIN for sala-b and connect as DM
    h.disconnect();
    h.connect(true, 'pin-b-valido');
    const wsBDm = env.sockets[2];
    wsBDm.onopen?.();
    const joinBDm = JSON.parse(wsBDm.sent[0]);
    assert.equal(joinBDm.is_gm, true);
    assert.equal(joinBDm.gm_secret, 'pin-b-valido');
    wsBDm.onmessage?.({ data: JSON.stringify({ type: 'join_result', is_gm: true }) });
    assert.equal(h.state.isGm, true);

    // Rapid switching while connected (sala-b -> sala-c -> sala-d)
    h.selectCampaign('sala-c');
    const wsRapidC = env.sockets[3];
    h.selectCampaign('sala-d');
    const wsRapidD = env.sockets[4];
    wsRapidC.onopen?.();
    wsRapidC.onmessage?.({
      data: JSON.stringify({
        type: 'welcome',
        room_id: 'sala-c',
        tokens: [{ id: 'tc', label: 'Stale C' }],
        scenes: [],
        active_scene_id: 'sc',
      }),
    });
    assert.equal(h.roomId, 'sala-d');
    assert.deepEqual(h.state.tokens, []);
    assert.equal(h.state.isGm, false);
    assert.equal(h.loading, true);

    wsRapidD.onopen?.();
    const joinRapidD = JSON.parse(wsRapidD.sent[0]);
    assert.equal(joinRapidD.is_gm, false);
    assert.equal(joinRapidD.gm_secret, undefined);
    wsRapidD.onmessage?.({
      data: JSON.stringify({
        type: 'welcome',
        room_id: 'sala-d',
        tokens: [{ id: 'td', label: 'Token D' }],
        scenes: [{ id: 'sd', name: 'Sala D' }],
        active_scene_id: 'sd',
      }),
    });
    assert.equal(h.loading, false);
    assert.equal(h.state.tokens.length, 1);
    assert.equal(h.state.tokens[0].label, 'Token D');
    h.disconnect();
  } finally {
    env.restore();
  }
});

test('S1-A auth_result and auth_error update sessionToken, clear stale secrets, and isolate rooms', () => {
  const env = setupMockWsEnv();
  try {
    let status: ConnectionStatus = 'disconnected';
    let userName = 'Aventurero';
    let state = createCleanCampaignSessionState('sala-x');
    const socket = new VttSocket({
      onStatusChange: (s) => {
        status = s;
      },
      onMessage: (msg) => {
        if (msg.type === 'auth_result') {
          state.isGm = msg.is_gm;
          if (msg.user_name) userName = msg.user_name;
          state.sessionId = msg.session_id;
          state.playerId = msg.player_id;
          state.authError = null;
          if (msg.session_token) {
            state.sessionToken = msg.session_token;
          }
          state.gmSecret = '';
          state.inviteCode = '';
        } else if (msg.type === 'auth_error') {
          state.authError = msg.message;
          if (msg.code === 'session_revoked' || msg.code === 'session_expired') {
            state.sessionToken = null;
            state.isGm = false;
            state.campaignReady = false;
          }
          if (!state.campaignReady || msg.code === 'session_revoked' || msg.code === 'session_expired') {
            socket.disconnect();
          }
        } else if (msg.type === 'welcome') {
          state.campaignReady = true;
        }
      },
    });

    // Intento con credencial inválida desconecta limpiamente sin otorgar estado conectado
    socket.connect('sala-x', 'Aventurero', false, 'clave-mala');
    const wsBad = env.sockets[0];
    wsBad.onopen?.();
    assert.equal(status, 'connected');
    wsBad.onmessage?.({
      data: JSON.stringify({
        type: 'auth_error',
        code: 'invalid_credentials',
        message: 'Credencial inválida.',
      }),
    });
    assert.equal(status, 'disconnected');
    assert.equal(state.isGm, false);
    assert.equal(state.campaignReady, false);

    // Conectar con invitación (sessionToken / inviteCode)
    state.inviteCode = 'inv_test_123';
    socket.connect('sala-x', 'JugadorUno', false, '', { inviteCode: state.inviteCode });
    assert.equal(status, 'connecting');
    const ws1 = env.sockets[1];
    ws1.onopen?.();
    const joinMsg = JSON.parse(ws1.sent[0]);
    assert.equal(joinMsg.type, 'join');
    assert.equal(joinMsg.invite_code, 'inv_test_123');
    assert.equal(joinMsg.gm_secret, undefined);

    ws1.onmessage?.({
      data: JSON.stringify({
        type: 'auth_result',
        session_id: 'sess-1',
        room_id: 'sala-x',
        player_id: 'player-1',
        user_name: 'JugadorUno',
        role: 'player',
        is_gm: false,
        expires_at: 9999999999,
        session_token: 'vtt_token_abc',
      }),
    });
    ws1.onmessage?.({
      data: JSON.stringify({
        type: 'welcome',
        room_id: 'sala-x',
        tokens: [],
        scenes: [],
        active_scene_id: 'sc-1',
      }),
    });

    assert.equal(userName, 'JugadorUno');
    assert.equal(state.isGm, false);
    assert.equal(state.sessionToken, 'vtt_token_abc');
    assert.equal(state.inviteCode, '');
    assert.equal(state.campaignReady, true);

    // Revocación desde servidor limpia sesión, privilegios y desconecta
    ws1.onmessage?.({
      data: JSON.stringify({
        type: 'auth_error',
        code: 'session_revoked',
        message: 'Tu sesión fue revocada por el DM.',
      }),
    });
    assert.equal(status, 'disconnected');
    assert.equal(state.sessionToken, null);
    assert.equal(state.isGm, false);
    assert.equal(state.campaignReady, false);
    assert.equal(state.authError, 'Tu sesión fue revocada por el DM.');

    // Reconexión con token en otra sala limpia estado previo
    state = createCleanCampaignSessionState('sala-y');
    assert.equal(state.sessionToken, null);
    assert.equal(state.authError, null);
    socket.disconnect();
  } finally {
    env.restore();
  }
});

test('S1-B buildAuthHeaders attaches Bearer token only when non-empty and preserves extra headers', () => {
  assert.deepEqual(buildAuthHeaders(null), {});
  assert.deepEqual(buildAuthHeaders('   ', { 'Content-Type': 'application/json' }), {
    'Content-Type': 'application/json',
  });
  assert.deepEqual(
    buildAuthHeaders('  vtt_secret_123  ', { 'Content-Type': 'application/json' }),
    {
      'Content-Type': 'application/json',
      Authorization: 'Bearer vtt_secret_123',
    }
  );
});
