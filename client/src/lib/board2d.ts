import type { LayerConfig, Token, TokenLayer } from './protocol';

export const BOARD_MIN_ZOOM = 0.25;
export const BOARD_MAX_ZOOM = 3;
export const BOARD_ZOOM_STEP = 1.2;

const VALID_BOARD_LAYERS = new Set<TokenLayer>([
  'floor',
  'furniture',
  'rivals',
  'tokens',
  'environment',
  'roofs',
  'gm',
]);

export interface TokenSpriteFingerprint {
  size: number;
  color: string;
  display2d: 'circle' | 'image';
  gridSize: number;
  hasAvatar: boolean;
}

export interface WorldBounds {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

export interface BoardTokenControlContext {
  effectiveIsGm: boolean;
  playerId?: string | null;
  layersState: Record<string, LayerConfig>;
  gmBypassesLayerLock?: boolean;
}

export interface BoardDeleteContext {
  effectiveIsGm: boolean;
  userName?: string;
  playerId?: string | null;
  layersState: Record<string, LayerConfig>;
}

/**
 * Clamps camera zoom within supported 2D board bounds.
 */
export function clampBoardZoom(zoom: number): number {
  if (!Number.isFinite(zoom) || zoom <= 0) return 1;
  return Math.min(BOARD_MAX_ZOOM, Math.max(BOARD_MIN_ZOOM, zoom));
}

/**
 * Returns true when visual token sprite geometry or background needs to be rebuilt.
 */
export function shouldRebuildTokenSprite(
  prev: TokenSpriteFingerprint,
  next: TokenSpriteFingerprint
): boolean {
  if (
    prev.size !== next.size ||
    prev.color !== next.color ||
    prev.display2d !== next.display2d ||
    prev.gridSize !== next.gridSize
  ) {
    return true;
  }
  if (next.display2d === 'image' && prev.hasAvatar !== next.hasAvatar) {
    return true;
  }
  return false;
}

/**
 * Computes camera center and zoom to fit the given world bounds inside the viewport.
 */
export function computeFitCamera(
  viewportW: number,
  viewportH: number,
  bounds: WorldBounds | null,
  padding = 36
): { x: number; y: number; zoom: number } {
  const safeW = Math.max(100, viewportW);
  const safeH = Math.max(100, viewportH);

  if (bounds) {
    const bw = bounds.maxX - bounds.minX;
    const bh = bounds.maxY - bounds.minY;
    if (Number.isFinite(bw) && Number.isFinite(bh) && bw > 0 && bh > 0) {
      const availW = Math.max(60, safeW - padding * 2);
      const availH = Math.max(60, safeH - padding * 2);
      const fitZoom = Math.min(availW / bw, availH / bh, 1.5);
      return {
        x: (bounds.minX + bounds.maxX) / 2,
        y: (bounds.minY + bounds.maxY) / 2,
        zoom: clampBoardZoom(fitZoom),
      };
    }
  }

  return {
    x: Math.max(200, safeW / 2),
    y: Math.max(180, safeH / 2),
    zoom: 1,
  };
}

/**
 * Checks whether keyboard shortcuts should be ignored because an editable element has focus.
 */
export function isEditableElement(
  el: { tagName?: string; isContentEditable?: boolean } | null | undefined
): boolean {
  if (!el) return false;
  if (el.isContentEditable) return true;
  const tag = (el.tagName ?? '').toUpperCase();
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';
}

function normalizeBoardLayer(layer?: string): TokenLayer {
  return VALID_BOARD_LAYERS.has(layer as TokenLayer) ? (layer as TokenLayer) : 'tokens';
}

/**
 * Checks strict token ownership against a stable server-issued playerId (never display name).
 */
export function isTokenOwnedByPlayer(
  tokenOwner: string | null | undefined,
  playerId: string | null | undefined
): boolean {
  const pid = (playerId ?? '').trim();
  if (!pid) return false;
  const owner = (tokenOwner ?? '').trim();
  if (!owner || owner === '__GM__') return false;
  return owner.toLowerCase() === pid.toLowerCase();
}

/**
 * Checks client-side permissions, GM role, layer lock, and stable playerId ownership to control a token.
 */
export function canControlTokenInClient(
  token: Pick<Token, 'layer' | 'owner'>,
  ctx: BoardTokenControlContext
): boolean {
  const layer = normalizeBoardLayer(token.layer);
  const locked = Boolean(ctx.layersState[layer]?.locked);
  if (locked && !(ctx.effectiveIsGm && ctx.gmBypassesLayerLock)) return false;
  if (ctx.effectiveIsGm) return true;
  if (layer === 'gm') return false;
  return isTokenOwnedByPlayer(token.owner, ctx.playerId);
}

/**
 * Checks client-side permissions and layer lock before deleting a token.
 */
export function canDeleteTokenInClient(
  token: Pick<Token, 'layer' | 'owner'>,
  ctx: BoardDeleteContext
): boolean {
  return canControlTokenInClient(token, {
    effectiveIsGm: ctx.effectiveIsGm,
    playerId: ctx.playerId,
    layersState: ctx.layersState,
    gmBypassesLayerLock: false,
  });
}

/**
 * Resolves the subset of currently selected token IDs that the user is allowed to delete.
 */
export function getDeletableTokenIds(
  selectedTokenIds: string[],
  selectedTokenId: string | null,
  tokens: Pick<Token, 'id' | 'layer' | 'owner'>[],
  ctx: BoardDeleteContext
): string[] {
  const candidates =
    selectedTokenIds.length > 0
      ? Array.from(new Set(selectedTokenIds))
      : selectedTokenId
        ? [selectedTokenId]
        : [];
  if (candidates.length === 0) return [];
  const byId = new Map(tokens.map((t) => [t.id, t]));
  const result: string[] = [];
  for (const id of candidates) {
    const tok = byId.get(id);
    if (tok && canDeleteTokenInClient(tok, ctx)) {
      result.push(id);
    }
  }
  return result;
}

export interface TemporaryInteractionState<
  TProp = unknown,
  TContainer extends { x: number; y: number } = { x: number; y: number },
> {
  isMeasuring: boolean;
  isBoxSelecting: boolean;
  isPanning: boolean;
  draggingId: string | null;
  draggingProp: {
    prop: TProp;
    container: TContainer;
    ox: number;
    oy: number;
    originX: number;
    originY: number;
  } | null;
  dragOriginWorld: { x: number; y: number };
  groupDragOrigins: Map<string, { x: number; y: number }>;
  freehandPoints: unknown[];
  lastMeasureLabel: string;
}

export interface CancelInteractionCallbacks {
  getTokenContainer: (id: string) => { x: number; y: number } | undefined;
  clearPreview: () => void;
  onCancelPan?: () => void;
}

/**
 * Cancels any in-progress temporary 2D board interaction, restoring original positions
 * and clearing preview graphics/points without persisting uncommitted changes.
 */
export function cancelTemporaryInteraction<
  TProp,
  TContainer extends { x: number; y: number } = { x: number; y: number },
>(
  state: TemporaryInteractionState<TProp, TContainer>,
  callbacks: CancelInteractionCallbacks
): boolean {
  let canceled = false;

  if (state.isPanning) {
    state.isPanning = false;
    callbacks.onCancelPan?.();
    canceled = true;
  }

  if (state.isBoxSelecting) {
    state.isBoxSelecting = false;
    callbacks.clearPreview();
    canceled = true;
  }

  if (state.isMeasuring || state.freehandPoints.length > 0 || state.lastMeasureLabel !== '') {
    state.isMeasuring = false;
    state.freehandPoints = [];
    state.lastMeasureLabel = '';
    callbacks.clearPreview();
    canceled = true;
  }

  if (state.draggingProp) {
    state.draggingProp.container.x = state.draggingProp.originX;
    state.draggingProp.container.y = state.draggingProp.originY;
    state.draggingProp = null;
    canceled = true;
  }

  if (state.draggingId) {
    const primary = callbacks.getTokenContainer(state.draggingId);
    if (primary) {
      primary.x = state.dragOriginWorld.x;
      primary.y = state.dragOriginWorld.y;
    }
    for (const [gid, orig] of state.groupDragOrigins.entries()) {
      const container = callbacks.getTokenContainer(gid);
      if (container) {
        container.x = orig.x;
        container.y = orig.y;
      }
    }
    state.groupDragOrigins.clear();
    state.draggingId = null;
    canceled = true;
  } else if (state.groupDragOrigins.size > 0) {
    state.groupDragOrigins.clear();
  }

  return canceled;
}

/**
 * Returns true when Delete or Backspace should remove currently selected tokens.
 */
export function shouldHandleDeleteShortcut(
  key: string,
  activeElement: { tagName?: string; isContentEditable?: boolean } | null | undefined,
  hasSelection: boolean
): boolean {
  if (!hasSelection) return false;
  if (key !== 'Delete' && key !== 'Backspace') return false;
  return !isEditableElement(activeElement);
}

/**
 * Returns true when a user is allowed to click-toggle a door on the board (2D/3D).
 * Non-DM players cannot toggle locked doors; DMs can toggle any door.
 */
export function canToggleDoorInBoard(isGm: boolean, locked: boolean | undefined): boolean {
  return isGm || !locked;
}

/**
 * Returns the cursor style to indicate whether a door is interactive or locked.
 */
export function getDoorCursor(isGm: boolean, locked: boolean | undefined): 'pointer' | 'not-allowed' {
  return canToggleDoorInBoard(isGm, locked) ? 'pointer' : 'not-allowed';
}
