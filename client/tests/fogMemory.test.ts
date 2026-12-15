import test from 'node:test';
import assert from 'node:assert/strict';
import {
  applyFogMemoryDelta,
  applyFogMemorySnapshot,
  createEmptyFogMemoryState,
  isValidFogMemoryShape,
} from '../src/lib/fogMemory.ts';
import { createCleanCampaignSessionState } from '../src/lib/campaignSession.ts';
import type { FogMemoryShape } from '../src/lib/protocol.ts';

const tri = (dx = 0): FogMemoryShape => ({
  kind: 'polygon',
  points: [
    { x: 100 + dx, y: 100 },
    { x: 180 + dx, y: 100 },
    { x: 140 + dx, y: 180 },
  ],
});

test('isValidFogMemoryShape validates polygons and circles strictly', () => {
  assert.equal(isValidFogMemoryShape(tri()), true);
  assert.equal(isValidFogMemoryShape({ kind: 'circle', x: 50, y: 60, r: 100 }), true);
  assert.equal(isValidFogMemoryShape({ kind: 'circle', x: Number.NaN, y: 60, r: 100 }), false);
  assert.equal(isValidFogMemoryShape({ kind: 'circle', x: 50, y: 60, r: 0 }), false);
  assert.equal(
    isValidFogMemoryShape({ kind: 'polygon', points: [{ x: 0, y: 0 }, { x: 10, y: 0 }] }),
    false
  );
  assert.equal(
    isValidFogMemoryShape({
      kind: 'polygon',
      points: [{ x: 0, y: 0 }, { x: 10, y: Number.POSITIVE_INFINITY }, { x: 0, y: 10 }],
    }),
    false
  );
});

test('applyFogMemorySnapshot initializes scene state and filters corrupt shapes', () => {
  const state = applyFogMemorySnapshot(
    {
      scene_id: 'scene-a',
      revision: 3,
      shapes: [tri(), { kind: 'circle', x: Number.NaN, y: 0, r: 10 }],
    },
    'fallback'
  );
  assert.equal(state.sceneId, 'scene-a');
  assert.equal(state.revision, 3);
  assert.equal(state.shapes.length, 1);
});

test('applyFogMemoryDelta handles incremental revisions, duplicates, gaps, scene isolation, and reset', () => {
  let state = createEmptyFogMemoryState('scene-1');

  // Revision 1 incremental
  const r1 = applyFogMemoryDelta(
    state,
    { scene_id: 'scene-1', revision: 1, reset: false, added_shapes: [tri(0)] },
    'scene-1'
  );
  assert.equal(r1.fullRebuild, false);
  assert.equal(r1.needsResync, false);
  assert.equal(r1.state.revision, 1);
  assert.equal(r1.state.shapes.length, 1);
  state = r1.state;

  // Duplicate revision 1 is ignored
  const dup = applyFogMemoryDelta(
    state,
    { scene_id: 'scene-1', revision: 1, reset: false, added_shapes: [tri(50)] },
    'scene-1'
  );
  assert.equal(dup.state, state);
  assert.equal(dup.needsResync, false);

  // Wrong scene is ignored
  const foreign = applyFogMemoryDelta(
    state,
    { scene_id: 'scene-2', revision: 2, reset: false, added_shapes: [tri(100)] },
    'scene-1'
  );
  assert.equal(foreign.state, state);
  assert.equal(foreign.needsResync, false);

  // Gap (revision 3 when at 1) requests resync without corrupting shapes
  const gap = applyFogMemoryDelta(
    state,
    { scene_id: 'scene-1', revision: 3, reset: false, added_shapes: [tri(150)] },
    'scene-1'
  );
  assert.equal(gap.needsResync, true);
  assert.equal(gap.state.shapes.length, 1);

  // Explicit reset replaces shapes and marks fullRebuild
  const reset = applyFogMemoryDelta(
    state,
    { scene_id: 'scene-1', revision: 4, reset: true, added_shapes: [] },
    'scene-1'
  );
  assert.equal(reset.fullRebuild, true);
  assert.equal(reset.needsResync, false);
  assert.equal(reset.state.revision, 4);
  assert.equal(reset.state.shapes.length, 0);
});

test('createCleanCampaignSessionState initializes empty fogMemory', () => {
  const clean = createCleanCampaignSessionState('mesa-test');
  assert.deepEqual(clean.fogMemory, {
    sceneId: '',
    revision: 0,
    shapes: [],
  });
});
