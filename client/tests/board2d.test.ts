import test from 'node:test';
import assert from 'node:assert/strict';
import {
  BOARD_MAX_ZOOM,
  BOARD_MIN_ZOOM,
  canControlTokenInClient,
  canDeleteTokenInClient,
  canToggleDoorInBoard,
  cancelTemporaryInteraction,
  clampBoardZoom,
  computeFitCamera,
  getDeletableTokenIds,
  getDoorCursor,
  isEditableElement,
  isTokenOwnedByPlayer,
  shouldHandleDeleteShortcut,
  shouldRebuildTokenSprite,
  type TemporaryInteractionState,
} from '../src/lib/board2d.ts';

test('shouldRebuildTokenSprite detects grid.size, size/color/display2d, and image avatar availability changes', () => {
  const base = {
    size: 1,
    color: '#22c55e',
    display2d: 'circle' as const,
    gridSize: 50,
    hasAvatar: false,
  };

  assert.equal(shouldRebuildTokenSprite(base, { ...base }), false);
  assert.equal(shouldRebuildTokenSprite(base, { ...base, hasAvatar: true }), false);
  assert.equal(shouldRebuildTokenSprite(base, { ...base, gridSize: 80 }), true);
  assert.equal(shouldRebuildTokenSprite(base, { ...base, size: 2 }), true);
  assert.equal(shouldRebuildTokenSprite(base, { ...base, color: '#ef4444' }), true);
  assert.equal(shouldRebuildTokenSprite(base, { ...base, display2d: 'image' }), true);

  const imgNoAvatar = { ...base, display2d: 'image' as const, hasAvatar: false };
  const imgWithAvatar = { ...base, display2d: 'image' as const, hasAvatar: true };
  assert.equal(shouldRebuildTokenSprite(imgNoAvatar, imgWithAvatar), true);
  assert.equal(shouldRebuildTokenSprite(imgWithAvatar, imgNoAvatar), true);
  assert.equal(shouldRebuildTokenSprite(imgWithAvatar, { ...imgWithAvatar }), false);
});

test('clampBoardZoom enforces 2D board min/max zoom limits', () => {
  assert.equal(clampBoardZoom(0.1), BOARD_MIN_ZOOM);
  assert.equal(clampBoardZoom(10), BOARD_MAX_ZOOM);
  assert.equal(clampBoardZoom(1.5), 1.5);
  assert.equal(clampBoardZoom(Number.NaN), 1);
  assert.equal(clampBoardZoom(-2), 1);
});

test('computeFitCamera centers and fits small, large, and fallback map bounds within zoom limits', () => {
  // Large map (4000x2000) inside 900x700 viewport
  const largeFit = computeFitCamera(900, 700, { minX: 0, minY: 0, maxX: 4000, maxY: 2000 });
  assert.equal(largeFit.x, 2000);
  assert.equal(largeFit.y, 1000);
  assert.ok(largeFit.zoom >= BOARD_MIN_ZOOM && largeFit.zoom < 0.35);

  // Small map (300x300) caps fit zoom smoothly at 1.5
  const smallFit = computeFitCamera(900, 700, { minX: 100, minY: 50, maxX: 400, maxY: 350 });
  assert.equal(smallFit.x, 250);
  assert.equal(smallFit.y, 200);
  assert.equal(smallFit.zoom, 1.5);

  // Null bounds fallback centers viewport at 100% zoom
  const fallback = computeFitCamera(1000, 800, null);
  assert.equal(fallback.x, 500);
  assert.equal(fallback.y, 400);
  assert.equal(fallback.zoom, 1);
});

test('isEditableElement suppresses shortcuts inside inputs, textareas, selects, and contenteditable', () => {
  assert.equal(isEditableElement({ tagName: 'INPUT' }), true);
  assert.equal(isEditableElement({ tagName: 'input' }), true);
  assert.equal(isEditableElement({ tagName: 'TEXTAREA' }), true);
  assert.equal(isEditableElement({ tagName: 'SELECT' }), true);
  assert.equal(isEditableElement({ tagName: 'DIV', isContentEditable: true }), true);
  assert.equal(isEditableElement({ tagName: 'DIV', isContentEditable: false }), false);
  assert.equal(isEditableElement({ tagName: 'BUTTON' }), false);
  assert.equal(isEditableElement(null), false);
});

test('token ownership, control (2D/3D), and deletion require strict playerId match with zero name fallback', () => {
  const tokens = [
    { id: 't-own', layer: 'tokens' as const, owner: 'player-1-uuid' },
    { id: 't-twin', layer: 'tokens' as const, owner: 'player-2-uuid' },
    { id: 't-name-only', layer: 'tokens' as const, owner: 'Aragorn' },
    { id: 't-free', layer: 'rivals' as const, owner: '' },
    { id: 't-null-owner', layer: 'tokens' as const, owner: null },
    { id: 't-gm', layer: 'tokens' as const, owner: '__GM__' },
    { id: 't-hidden', layer: 'gm' as const, owner: 'player-1-uuid' },
    { id: 't-locked', layer: 'furniture' as const, owner: 'player-1-uuid' },
  ];

  // Regla directa de propiedad
  assert.equal(isTokenOwnedByPlayer('player-1-uuid', 'player-1-uuid'), true);
  assert.equal(isTokenOwnedByPlayer('PLAYER-1-UUID', ' player-1-uuid '), true);
  assert.equal(isTokenOwnedByPlayer('player-2-uuid', 'player-1-uuid'), false);
  assert.equal(isTokenOwnedByPlayer('Aragorn', null), false);
  assert.equal(isTokenOwnedByPlayer('Aragorn', ''), false);
  assert.equal(isTokenOwnedByPlayer('Aragorn', '   '), false);
  assert.equal(isTokenOwnedByPlayer('', 'player-1-uuid'), false);
  assert.equal(isTokenOwnedByPlayer(null, 'player-1-uuid'), false);
  assert.equal(isTokenOwnedByPlayer('', ''), false);
  assert.equal(isTokenOwnedByPlayer('__GM__', 'player-1-uuid'), false);
  assert.equal(isTokenOwnedByPlayer('__GM__', '__GM__'), false);

  // Dos jugadores distintos con el mismo nombre visible "Aragorn" no comparten controles ni borrado
  const aragorn1Ctx = {
    effectiveIsGm: false,
    userName: 'Aragorn',
    playerId: 'player-1-uuid',
    layersState: { furniture: { hidden: false, locked: true } },
  };
  const aragorn2Ctx = {
    effectiveIsGm: false,
    userName: 'Aragorn',
    playerId: 'player-2-uuid',
    layersState: { furniture: { hidden: false, locked: true } },
  };

  assert.equal(canDeleteTokenInClient(tokens[0], aragorn1Ctx), true);
  assert.equal(canDeleteTokenInClient(tokens[1], aragorn1Ctx), false);
  assert.equal(canDeleteTokenInClient(tokens[2], aragorn1Ctx), false);
  assert.equal(canDeleteTokenInClient(tokens[3], aragorn1Ctx), false);
  assert.equal(canDeleteTokenInClient(tokens[4], aragorn1Ctx), false);
  assert.equal(canDeleteTokenInClient(tokens[5], aragorn1Ctx), false);
  assert.equal(canDeleteTokenInClient(tokens[6], aragorn1Ctx), false);
  assert.equal(canDeleteTokenInClient(tokens[7], aragorn1Ctx), false);

  assert.equal(canControlTokenInClient(tokens[0], aragorn1Ctx), true);
  assert.equal(canControlTokenInClient(tokens[0], aragorn2Ctx), false);
  assert.equal(canControlTokenInClient(tokens[1], aragorn2Ctx), true);
  assert.equal(canControlTokenInClient(tokens[1], aragorn1Ctx), false);

  assert.deepEqual(
    getDeletableTokenIds(
      tokens.map((t) => t.id),
      null,
      tokens,
      aragorn1Ctx
    ),
    ['t-own']
  );
  assert.deepEqual(getDeletableTokenIds([], 't-own', tokens, aragorn1Ctx), ['t-own']);
  assert.deepEqual(getDeletableTokenIds([], 't-own', tokens, aragorn2Ctx), []);

  // Jugador sin playerId (undefined/null/vacío) no obtiene ningún permiso aunque coincida userName o falte owner
  for (const missingId of [undefined, null, '', '   ']) {
    const anonymousCtx = {
      effectiveIsGm: false,
      userName: 'Aragorn',
      playerId: missingId,
      layersState: {},
    };
    for (const tok of tokens) {
      assert.equal(canControlTokenInClient(tok, anonymousCtx), false);
      assert.equal(canControlTokenInClient(tok, { ...anonymousCtx, gmBypassesLayerLock: true }), false);
      assert.equal(canDeleteTokenInClient(tok, anonymousCtx), false);
    }
  }

  // Comparación estable en 2D (lock bloquea incluso al DM) vs 3D (DM conserva control en capas bloqueadas)
  const dmCtx = {
    effectiveIsGm: true,
    userName: 'DM',
    playerId: null,
    layersState: { furniture: { hidden: false, locked: true } },
  };
  assert.deepEqual(
    getDeletableTokenIds(
      ['t-own', 't-twin', 't-name-only', 't-free', 't-null-owner', 't-gm', 't-hidden', 't-locked'],
      null,
      tokens,
      dmCtx
    ),
    ['t-own', 't-twin', 't-name-only', 't-free', 't-null-owner', 't-gm', 't-hidden']
  );
  assert.equal(canControlTokenInClient(tokens[7], { ...dmCtx, gmBypassesLayerLock: false }), false);
  assert.equal(canControlTokenInClient(tokens[7], { ...dmCtx, gmBypassesLayerLock: true }), true);
  assert.equal(canControlTokenInClient(tokens[6], { ...dmCtx, gmBypassesLayerLock: true }), true);
  assert.equal(canControlTokenInClient(tokens[5], { ...dmCtx, gmBypassesLayerLock: true }), true);
});

test('cancelTemporaryInteraction cancels measuring, freehand, box select, pan, prop drag, and group token drag', () => {
  const tokenA = { x: 100, y: 100 };
  const tokenB = { x: 200, y: 150 };
  const propBox = { x: 420, y: 310 };
  const containers = new Map<string, { x: number; y: number }>([
    ['tA', tokenA],
    ['tB', tokenB],
  ]);

  let previewCleared = 0;
  let panCanceled = 0;
  let camera = { x: 420, y: 320 };
  const panStartCam = { x: 420, y: 320 };
  const callbacks = {
    getTokenContainer: (id: string) => containers.get(id),
    clearPreview: () => {
      previewCleared += 1;
    },
    onCancelPan: () => {
      camera.x = panStartCam.x;
      camera.y = panStartCam.y;
      panCanceled += 1;
    },
  };

  // Idle state does nothing (and normal completed pan keeps final camera position)
  camera = { x: 580, y: 490 };
  const idle: TemporaryInteractionState<{ id: string }> = {
    isMeasuring: false,
    isBoxSelecting: false,
    isPanning: false,
    draggingId: null,
    draggingProp: null,
    dragOriginWorld: { x: 0, y: 0 },
    groupDragOrigins: new Map(),
    freehandPoints: [],
    lastMeasureLabel: '',
  };
  assert.equal(cancelTemporaryInteraction(idle, callbacks), false);
  assert.equal(previewCleared, 0);
  assert.equal(panCanceled, 0);
  assert.deepEqual(camera, { x: 580, y: 490 });

  // Active wall / ruler / freehand / AoE preview
  const measuring: TemporaryInteractionState = {
    ...idle,
    isMeasuring: true,
    freehandPoints: [{ x: 10, y: 10 }, { x: 40, y: 50 }],
    lastMeasureLabel: 'Esfera 20 ft',
    groupDragOrigins: new Map(),
  };
  assert.equal(cancelTemporaryInteraction(measuring, callbacks), true);
  assert.equal(measuring.isMeasuring, false);
  assert.deepEqual(measuring.freehandPoints, []);
  assert.equal(measuring.lastMeasureLabel, '');
  assert.equal(previewCleared, 1);

  // Active box selection
  const boxSelect: TemporaryInteractionState = {
    ...idle,
    isBoxSelecting: true,
    groupDragOrigins: new Map(),
  };
  assert.equal(cancelTemporaryInteraction(boxSelect, callbacks), true);
  assert.equal(boxSelect.isBoxSelecting, false);
  assert.equal(previewCleared, 2);

  // Active pan restores original camera position to panStartCam
  camera = { x: 640, y: 510 };
  const panning: TemporaryInteractionState = {
    ...idle,
    isPanning: true,
    groupDragOrigins: new Map(),
  };
  assert.equal(cancelTemporaryInteraction(panning, callbacks), true);
  assert.equal(panning.isPanning, false);
  assert.equal(panCanceled, 1);
  assert.deepEqual(camera, panStartCam);

  // Active prop drag restores prop origin
  const propDrag: TemporaryInteractionState<{ id: string }> = {
    ...idle,
    draggingProp: {
      prop: { id: 'p1' },
      container: propBox,
      ox: 5,
      oy: 5,
      originX: 300,
      originY: 250,
    },
    groupDragOrigins: new Map(),
  };
  assert.equal(cancelTemporaryInteraction(propDrag, callbacks), true);
  assert.equal(propDrag.draggingProp, null);
  assert.deepEqual(propBox, { x: 300, y: 250 });

  // Active group token drag restores original positions for primary and secondary tokens
  tokenA.x = 555;
  tokenA.y = 666;
  tokenB.x = 655;
  tokenB.y = 716;
  const tokenDrag: TemporaryInteractionState = {
    ...idle,
    draggingId: 'tA',
    dragOriginWorld: { x: 125, y: 175 },
    groupDragOrigins: new Map([
      ['tA', { x: 125, y: 175 }],
      ['tB', { x: 225, y: 225 }],
    ]),
  };
  assert.equal(cancelTemporaryInteraction(tokenDrag, callbacks), true);
  assert.equal(tokenDrag.draggingId, null);
  assert.equal(tokenDrag.groupDragOrigins.size, 0);
  assert.deepEqual(tokenA, { x: 125, y: 175 });
  assert.deepEqual(tokenB, { x: 225, y: 225 });
});

test('shouldHandleDeleteShortcut activates only for Delete/Backspace outside editable fields when tokens are selected', () => {
  assert.equal(shouldHandleDeleteShortcut('Delete', { tagName: 'BODY' }, true), true);
  assert.equal(shouldHandleDeleteShortcut('Backspace', null, true), true);
  assert.equal(shouldHandleDeleteShortcut('Delete', { tagName: 'INPUT' }, true), false);
  assert.equal(shouldHandleDeleteShortcut('Backspace', { tagName: 'TEXTAREA' }, true), false);
  assert.equal(shouldHandleDeleteShortcut('Delete', { tagName: 'SELECT' }, true), false);
  assert.equal(
    shouldHandleDeleteShortcut('Delete', { tagName: 'DIV', isContentEditable: true }, true),
    false
  );
  assert.equal(shouldHandleDeleteShortcut('Delete', { tagName: 'BODY' }, false), false);
  assert.equal(shouldHandleDeleteShortcut('KeyQ', { tagName: 'BODY' }, true), false);
});

test('canToggleDoorInBoard and getDoorCursor block locked doors for players and allow after DM unlock', () => {
  assert.equal(canToggleDoorInBoard(false, true), false);
  assert.equal(getDoorCursor(false, true), 'not-allowed');

  assert.equal(canToggleDoorInBoard(false, false), true);
  assert.equal(canToggleDoorInBoard(false, undefined), true);
  assert.equal(getDoorCursor(false, false), 'pointer');

  assert.equal(canToggleDoorInBoard(true, true), true);
  assert.equal(getDoorCursor(true, true), 'pointer');
});
