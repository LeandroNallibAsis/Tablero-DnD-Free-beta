import test from 'node:test';
import assert from 'node:assert/strict';
import {
  BOARD_MAX_ZOOM,
  BOARD_MIN_ZOOM,
  canDeleteTokenInClient,
  clampBoardZoom,
  computeFitCamera,
  getDeletableTokenIds,
  isEditableElement,
  shouldRebuildTokenSprite,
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
});
