import type { FogMemoryShape, FogMemorySnapshot } from './protocol';

export interface ClientFogMemoryState {
  sceneId: string;
  revision: number;
  shapes: FogMemoryShape[];
}

export interface FogMemoryDeltaResult {
  state: ClientFogMemoryState;
  fullRebuild: boolean;
  needsResync: boolean;
}

export function createEmptyFogMemoryState(sceneId = ''): ClientFogMemoryState {
  return {
    sceneId,
    revision: 0,
    shapes: [],
  };
}

export function isValidFogMemoryShape(shape: FogMemoryShape | null | undefined): boolean {
  if (!shape || typeof shape !== 'object') return false;
  if (shape.kind === 'circle') {
    return (
      Number.isFinite(shape.x) &&
      Number.isFinite(shape.y) &&
      Number.isFinite(shape.r) &&
      shape.r >= 1
    );
  }
  if (shape.kind === 'polygon') {
    return (
      Array.isArray(shape.points) &&
      shape.points.length >= 3 &&
      shape.points.every(
        (pt) => pt !== null && typeof pt === 'object' && Number.isFinite(pt.x) && Number.isFinite(pt.y)
      )
    );
  }
  return false;
}

export function applyFogMemorySnapshot(
  snapshot: FogMemorySnapshot | undefined,
  fallbackSceneId: string
): ClientFogMemoryState {
  const sceneId = snapshot?.scene_id?.trim() ? snapshot.scene_id : fallbackSceneId;
  const revision =
    typeof snapshot?.revision === 'number' && Number.isFinite(snapshot.revision) && snapshot.revision >= 0
      ? Math.floor(snapshot.revision)
      : 0;
  const shapes = Array.isArray(snapshot?.shapes)
    ? snapshot.shapes.filter(isValidFogMemoryShape)
    : [];
  return {
    sceneId,
    revision,
    shapes,
  };
}

export function applyFogMemoryDelta(
  current: ClientFogMemoryState,
  msg: {
    scene_id: string;
    revision: number;
    reset?: boolean;
    added_shapes?: FogMemoryShape[];
  },
  activeSceneId: string
): FogMemoryDeltaResult {
  if (activeSceneId && msg.scene_id !== activeSceneId) {
    return { state: current, fullRebuild: false, needsResync: false };
  }

  const incomingRev =
    typeof msg.revision === 'number' && Number.isFinite(msg.revision) && msg.revision >= 0
      ? Math.floor(msg.revision)
      : 0;
  const validAdded = Array.isArray(msg.added_shapes)
    ? msg.added_shapes.filter(isValidFogMemoryShape)
    : [];

  if (msg.reset) {
    if (current.sceneId === msg.scene_id && incomingRev < current.revision) {
      return { state: current, fullRebuild: false, needsResync: false };
    }
    return {
      state: {
        sceneId: msg.scene_id,
        revision: incomingRev,
        shapes: validAdded,
      },
      fullRebuild: true,
      needsResync: false,
    };
  }

  if (current.sceneId && current.sceneId !== msg.scene_id) {
    return { state: current, fullRebuild: false, needsResync: true };
  }

  if (incomingRev <= current.revision) {
    return { state: current, fullRebuild: false, needsResync: false };
  }

  if (incomingRev > current.revision + 1) {
    return { state: current, fullRebuild: false, needsResync: true };
  }

  return {
    state: {
      sceneId: msg.scene_id,
      revision: incomingRev,
      shapes: [...current.shapes, ...validAdded],
    },
    fullRebuild: false,
    needsResync: false,
  };
}
