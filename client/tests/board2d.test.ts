import test from 'node:test';
import assert from 'node:assert/strict';
import {
  BOARD_MAX_ZOOM,
  BOARD_MIN_ZOOM,
  canDeleteTokenInClient,
  cancelTemporaryInteraction,
  clampBoardZoom,
  computeFitCamera,
  getDeletableTokenIds,
  isEditableElement,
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

test('canDeleteTokenInClient and getDeletableTokenIds respect ownership, GM role, and locked layers', () => {
  const tokens = [
    { id: 't-own', layer: 'tokens' as const, owner: 'Aventurero' },
    { id: 't-free', layer: 'rivals' as const, owner: '' },
    { id: 't-other', layer: 'tokens' as const, owner: 'OtroJugador' },
    { id: 't-gm', layer: 'tokens' as const, owner: '__GM__' },
    { id: 't-hidden', layer: 'gm' as const, owner: '' },
    { id: 't-locked', layer: 'furniture' as const, owner: 'Aventurero' },
  ];

  const playerCtx = {
    effectiveIsGm: false,
    userName: 'aventurero',
    layersState: { furniture: { hidden: false, locked: true } },
  };
  assert.equal(canDeleteTokenInClient(tokens[0], playerCtx), true);
  assert.equal(canDeleteTokenInClient(tokens[1], playerCtx), true);
  assert.equal(canDeleteTokenInClient(tokens[2], playerCtx), false);
  assert.equal(canDeleteTokenInClient(tokens[3], playerCtx), false);
  assert.equal(canDeleteTokenInClient(tokens[4], playerCtx), false);
  assert.equal(canDeleteTokenInClient(tokens[5], playerCtx), false);

  assert.deepEqual(
    getDeletableTokenIds(['t-own', 't-other', 't-gm', 't-free', 't-locked', 't-own'], null, tokens, playerCtx),
    ['t-own', 't-free']
  );

  // Fallback to single selectedTokenId when selectedTokenIds is empty
  assert.deepEqual(getDeletableTokenIds([], 't-own', tokens, playerCtx), ['t-own']);

  // GM can delete any unlocked token (including __GM__, gm layer, other owner), still respects locked layer
  const gmCtx = {
    effectiveIsGm: true,
    userName: 'DM',
    layersState: { furniture: { hidden: false, locked: true } },
  };
  assert.deepEqual(
    getDeletableTokenIds(
      ['t-own', 't-other', 't-gm', 't-hidden', 't-locked'],
      null,
      tokens,
      gmCtx
    ),
    ['t-own', 't-other', 't-gm', 't-hidden']
  );

  // When playerId is present, ownership uses playerId strictly (not duplicate display names) and unowned tokens are protected
  const strictPlayerCtx = {
    effectiveIsGm: false,
    userName: 'Aventurero',
    playerId: 'player-uuid-1',
    layersState: {},
  };
  assert.equal(
    canDeleteTokenInClient({ layer: 'tokens', owner: 'player-uuid-1' }, strictPlayerCtx),
    true
  );
  assert.equal(
    canDeleteTokenInClient({ layer: 'tokens', owner: 'Aventurero' }, strictPlayerCtx),
    false
  );
  assert.equal(
    canDeleteTokenInClient({ layer: 'tokens', owner: '' }, strictPlayerCtx),
    false
  );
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
