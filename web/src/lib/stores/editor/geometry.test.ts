import { afterEach, describe, expect, it, vi } from 'vitest';
import { livePreview } from '#lib/api/preview.ts';
import { neutralEdits, neutralGeometry, type AspectLock, type Edits } from '#lib/types/edits.ts';
import {
  aspectRatioFor,
  cropFits,
  cropPixelAspect,
  cropRectInsideWarpedSource,
  moveCropWithin,
  quarterTurnCrop,
  resizeCrop,
  rotatedBbox,
  scaleCropAboutCentre
} from '#lib/utils/geom.ts';
import { perspectiveInverse, type Point, type Quad } from '#lib/utils/perspective.ts';

vi.mock('#lib/api/preview.ts', () => ({
  livePreview: vi.fn(() => new Promise<never>(() => undefined))
}));

import {
  canReset,
  commit,
  cropIsDefault,
  endSession,
  flipAspect,
  refitDraftCrop,
  refreshFrame,
  reset,
  rotateStep,
  scheduleCropCommit,
  setAspect,
  sourceDims,
  startSession,
  syncSession,
  updateDraftAngle,
  updateDraftCrop,
  updateDraftPerspective,
  type GeometryCtx,
  type GeometrySession
} from './geometry.svelte';

type TestCtx = GeometryCtx & { actions: string[] };

let open: TestCtx | null = null;

afterEach(async () => {
  if (open) await endSession(open);
  open = null;
  vi.useRealTimers();
  vi.mocked(livePreview).mockClear();
});

function session(loaded = true): TestCtx {
  const c: TestCtx = {
    assetId: 'asset-1',
    initialised: true,
    edits: neutralEdits() as Edits,
    geometrySession: null,
    saving: false,
    error: null,
    actions: [],
    clearView: () => undefined,
    onCommit: async (action?: string) => {
      c.actions.push(action ?? '');
    }
  };
  startSession(c);
  open = c;
  if (loaded && c.geometrySession) {
    c.geometrySession.srcW = 600;
    c.geometrySession.srcH = 400;
  }
  return c;
}

describe('live geometry', () => {
  it('commits a changed gesture once and skips an unchanged one', async () => {
    const c = session();
    updateDraftAngle(c, 5);
    await commit(c, 'Straighten');
    await commit(c, 'Straighten');
    expect(c.edits.geometry.rotate_angle).toBe(5);
    expect(c.actions).toEqual(['Straighten']);
  });

  it('commits rotate and aspect changes as their own steps', async () => {
    const c = session();
    rotateStep(c, 90);
    await setAspect(c, { kind: 'ratio', num: 1, den: 1 });
    expect(c.edits.geometry.rotate).toBe(90);
    expect(c.edits.geometry.aspect).toEqual({ kind: 'ratio', num: 1, den: 1 });
    expect(c.actions).toEqual(['Rotate', 'Aspect ratio']);
  });

  it('ignores draft gestures until the frame has loaded', async () => {
    const c = session(false);
    updateDraftAngle(c, 5);
    rotateStep(c, 90);
    await commit(c, 'Straighten');
    expect(c.edits.geometry.rotate).toBe(0);
    expect(c.actions).toEqual([]);
  });

  it('resets the drafts when the edits change outside the tab', async () => {
    const c = session();
    updateDraftAngle(c, 5);
    await commit(c, 'Straighten');
    c.edits = neutralEdits() as Edits;
    syncSession(c, c.edits.geometry);
    expect(c.geometrySession?.draftAngle).toBe(0);
  });

  it('keeps a hand-made crop when the edits already match the drafts', async () => {
    const c = session();
    updateDraftCrop(c, { x: 0.1, y: 0.1, w: 0.5, h: 0.5 });
    await commit(c, 'Crop');
    syncSession(c, c.edits.geometry);
    expect(c.geometrySession?.userEditedCrop).toBe(true);
  });

  it('flushes a pending wheel crop when the session ends', async () => {
    vi.useFakeTimers();
    const c = session();
    updateDraftCrop(c, { x: 0.1, y: 0.1, w: 0.5, h: 0.5 });
    scheduleCropCommit(c);
    const ended = endSession(c);
    expect(c.geometrySession).toBeNull();
    await ended;
    expect(c.actions).toEqual(['Crop']);
    await vi.runAllTimersAsync();
    expect(c.actions).toEqual(['Crop']);
  });

  it('makes a later end wait for the crop a teardown is still saving', async () => {
    vi.useFakeTimers();
    const c = session();
    const events: string[] = [];
    let release = (): void => undefined;
    c.onCommit = (action?: string) =>
      new Promise<void>((resolve) => {
        events.push(`commit ${action ?? ''}`);
        release = () => {
          events.push('saved');
          resolve();
        };
      });
    updateDraftCrop(c, { x: 0.1, y: 0.1, w: 0.5, h: 0.5 });
    scheduleCropCommit(c);

    void endSession(c);
    const routeEnd = endSession(c).then(() => void events.push('unload'));
    await Promise.resolve();
    await Promise.resolve();
    expect(events).toEqual(['commit Crop']);

    release();
    await routeEnd;
    expect(events).toEqual(['commit Crop', 'saved', 'unload']);
  });

  it('resolves an end with no session and nothing in flight at once', async () => {
    const c = session();
    await endSession(c);
    const events: string[] = [];
    await endSession(c).then(() => void events.push('unload'));
    expect(events).toEqual(['unload']);
    expect(c.actions).toEqual([]);
  });

  it('renders a new frame only when non-geometry edits change', () => {
    const c = session();
    const edits = neutralEdits() as Edits;
    refreshFrame(c, { ...edits, geometry: { ...edits.geometry, rotate: 90 } });
    expect(livePreview).toHaveBeenCalledTimes(1);
    refreshFrame(c, { ...edits, basic: { ...edits.basic, exposure_ev: 1 } });
    expect(livePreview).toHaveBeenCalledTimes(2);
    expect(vi.mocked(livePreview).mock.calls[1]?.[6]).toBe('geometry');
  });

  it.each([
    [60, 45],
    [-60, -45],
    [12.5, 12.5]
  ])('clamps a draft angle of %s to %s', (angle, want) => {
    const c = session();
    updateDraftAngle(c, angle);
    expect(c.geometrySession?.draftAngle).toBe(want);
  });

  it('flips a ratio crop between landscape and portrait and ignores square and free', async () => {
    const c = session();
    const sess = c.geometrySession;
    if (!sess) throw new Error('no session');
    await setAspect(c, { kind: 'ratio', num: 5, den: 4 });
    await flipAspect(c);
    expect(sess.draftAspect).toEqual({ kind: 'ratio', num: 4, den: 5 });
    expect(sess.draftCrop.w * 600).toBeLessThan(sess.draftCrop.h * 400);
    await setAspect(c, { kind: 'free' });
    await flipAspect(c);
    expect(sess.draftAspect).toEqual({ kind: 'free' });
  });

  it.each([
    ['an inset crop', { x: 0.1, y: 0.1, w: 0.5, h: 0.5 }, false],
    ['a crop dragged back to full', { x: -0.2, y: -0.1, w: 1.5, h: 1.3 }, true]
  ])('treats %s as default: %s', (_name, crop, want) => {
    const c = session();
    const sess = c.geometrySession;
    if (!sess) throw new Error('no session');
    sess.draftAspect = { kind: 'free' };
    updateDraftCrop(c, { x: 0.1, y: 0.1, w: 0.5, h: 0.5 }, false);
    updateDraftCrop(c, crop, false);
    expect(cropIsDefault(sess)).toBe(want);
    expect(sess.userEditedCrop).toBe(!want);
  });

  it.each([
    ['right', 90, false, { x: 0.4, y: 0.1, w: 0.4, h: 0.3 }],
    ['left', 270, false, { x: 0.2, y: 0.6, w: 0.4, h: 0.3 }],
    ['right while flipped', 90, true, { x: 0.2, y: 0.6, w: 0.4, h: 0.3 }]
  ] as const)('turns the crop with a quarter turn %s', (_name, delta, flip, want) => {
    const c = session();
    const sess = c.geometrySession;
    if (!sess) throw new Error('no session');
    sess.draftFlipH = flip;
    sess.draftAspect = { kind: 'ratio', num: 9, den: 8 };
    updateDraftCrop(c, { x: 0.1, y: 0.2, w: 0.3, h: 0.4 });
    rotateStep(c, delta);
    for (const key of ['x', 'y', 'w', 'h'] as const) {
      expect(sess.draftCrop[key]).toBeCloseTo(want[key]);
    }
    expect(sess.draftAspect).toEqual({ kind: 'ratio', num: 8, den: 9 });
  });

  it('resets all geometry in one step and keeps develop edits', async () => {
    const c = session();
    c.edits.basic.exposure_ev = 1;
    rotateStep(c, 90);
    updateDraftAngle(c, 5);
    await commit(c, 'Straighten');
    await reset(c);
    await reset(c);
    expect(c.edits.geometry).toEqual(neutralGeometry());
    expect(c.edits.basic.exposure_ev).toBe(1);
    expect(c.geometrySession?.draftAngle).toBe(0);
    expect(c.actions).toEqual(['Rotate', 'Straighten', 'Reset Geometry']);
  });

  it('does not reset geometry while a save is in flight', async () => {
    const c = session();
    rotateStep(c, 90);
    expect(canReset(c)).toBe(true);
    c.saving = true;

    expect(canReset(c)).toBe(false);
    await reset(c);

    expect(c.edits.geometry.rotate).toBe(90);
    expect(c.actions).toEqual(['Rotate']);
  });
});

type Step = (c: TestCtx, sess: GeometrySession, rand: () => number) => void;

function seeded(seed: number): () => number {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function between(rand: () => number, lo: number, hi: number): number {
  return lo + (hi - lo) * rand();
}

function corners(rand: () => number): Quad {
  const corner = (): Point => [between(rand, -0.08, 0.08), between(rand, -0.08, 0.08)];
  return [corner(), corner(), corner(), corner()];
}

function lockRatio(sess: GeometrySession): number {
  const { sw, sh } = sourceDims(sess);
  const ratio = aspectRatioFor(sess.draftAspect, sw, sh);
  if (ratio === null) throw new Error('not locked');
  return ratio;
}

function pixelAspect(sess: GeometrySession): number {
  const { sw, sh } = sourceDims(sess);
  return cropPixelAspect(sess.draftCrop, sw, sh, sess.draftAngle);
}

function expectLockedAndInside(sess: GeometrySession): void {
  const { sw, sh } = sourceDims(sess);
  const crop = sess.draftCrop;
  expect(Math.abs(pixelAspect(sess) / lockRatio(sess) - 1)).toBeLessThan(1e-6);
  expect(crop.w).toBeGreaterThan(0.01);
  expect(crop.x).toBeGreaterThanOrEqual(-1e-9);
  expect(crop.y).toBeGreaterThanOrEqual(-1e-9);
  expect(crop.x + crop.w).toBeLessThanOrEqual(1 + 1e-9);
  expect(crop.y + crop.h).toBeLessThanOrEqual(1 + 1e-9);
  const persp = sess.draftPerspective;
  const inside = cropRectInsideWarpedSource(
    crop,
    sw,
    sh,
    sess.draftAngle,
    perspectiveInverse(persp)
  );
  expect(inside).toBe(true);
}

function rotateWithin(c: TestCtx, sess: GeometrySession, delta: 90 | 270): void {
  const turned = quarterTurnCrop(sess.draftCrop, delta === 90);
  rotateStep(c, delta);
  expect(sess.draftCrop.w).toBeLessThanOrEqual(turned.w + 1e-9);
  expect(sess.draftCrop.h).toBeLessThanOrEqual(turned.h + 1e-9);
}

const LOCKS: [string, AspectLock][] = [
  ['Original', { kind: 'original' }],
  ['3:2', { kind: 'ratio', num: 3, den: 2 }],
  ['1:1', { kind: 'ratio', num: 1, den: 1 }],
  ['9:16', { kind: 'ratio', num: 9, den: 16 }]
];

const STEPS: [string, Step][] = [
  ['rotate right', (c, s) => rotateWithin(c, s, 90)],
  ['rotate left', (c, s) => rotateWithin(c, s, 270)],
  ['straighten', (c, _s, r) => updateDraftAngle(c, between(r, -15, 15))],
  ['vertical', (c, _s, r) => updateDraftPerspective(c, { vertical: between(r, -60, 60) })],
  ['horizontal', (c, _s, r) => updateDraftPerspective(c, { horizontal: between(r, -60, 60) })],
  ['perspective aspect', (c, _s, r) => updateDraftPerspective(c, { aspect: between(r, -60, 60) })],
  ['corners', (c, _s, r) => updateDraftPerspective(c, { corners: corners(r) })],
  [
    'upright',
    (_c, s, r) => {
      s.draftAngle = between(r, -8, 8);
      s.draftPerspective = {
        ...s.draftPerspective,
        vertical: between(r, -40, 40),
        horizontal: between(r, -40, 40),
        corners: corners(r)
      };
      refitDraftCrop(s);
    }
  ],
  [
    'resize past the edge',
    (c, s) => {
      const { sw, sh } = sourceDims(s);
      const bbox = rotatedBbox(sw, sh, s.draftAngle);
      const ratio = aspectRatioFor(s.draftAspect, sw, sh);
      const stageAspect = bbox.w / bbox.h;
      updateDraftCrop(
        c,
        resizeCrop(s.draftCrop, 'se', 0.7, 0.7, { ratio, fromCentre: false, stageAspect }),
        true
      );
    }
  ],
  ['zoom out', (c, s) => updateDraftCrop(c, scaleCropAboutCentre(s.draftCrop, 1.8))],
  ['move into a corner', (c, s) => updateDraftCrop(c, moveCropWithin(s.draftCrop, -1, -1), true)],
  [
    'a crop that no longer fits',
    (c, s, r) => {
      s.draftPerspective = { ...s.draftPerspective, vertical: between(r, -50, 50) };
      updateDraftCrop(c, moveCropWithin(s.draftCrop, 0.01, 0.01), true);
    }
  ]
];

type Start = { scale: [number, number]; move: number };

const STARTS: [string, Start][] = [
  ['a near-full crop', { scale: [0.9, 1], move: 0.05 }],
  ['a small crop near an edge', { scale: [0.15, 0.5], move: 1 }]
];

const CASES = LOCKS.flatMap(([lock, aspect]) =>
  STEPS.flatMap(([step, run]) =>
    STARTS.flatMap(([start, shape]) =>
      [1, 2, 3, 4, 5].map((seed) => [lock, step, start, seed, aspect, run, shape] as const)
    )
  )
);

describe('locked crop ratio', () => {
  it.each(CASES)(
    'keeps %s through %s from %s (seed %i)',
    async (_lock, _step, _start, seed, aspect, run, shape) => {
      const rand = seeded(seed);
      const c = session();
      const sess = c.geometrySession;
      if (!sess) throw new Error('no session');
      await setAspect(c, aspect);
      updateDraftAngle(c, between(rand, -1, 1));
      updateDraftPerspective(c, {
        vertical: between(rand, -15, 15),
        horizontal: between(rand, -15, 15),
        aspect: between(rand, -40, 40)
      });
      const [lo, hi] = shape.scale;
      updateDraftCrop(c, scaleCropAboutCentre(sess.draftCrop, between(rand, lo, hi)));
      const move = () => between(rand, -shape.move, shape.move);
      updateDraftCrop(c, moveCropWithin(sess.draftCrop, move(), move()), true);
      expectLockedAndInside(sess);
      run(c, sess, rand);
      expectLockedAndInside(sess);
    }
  );

  it('turns the crop box with the photo when it still fits', () => {
    const c = session();
    const sess = c.geometrySession;
    if (!sess) throw new Error('no session');
    sess.draftAspect = { kind: 'ratio', num: 3, den: 2 };
    updateDraftAngle(c, 4);
    updateDraftCrop(c, scaleCropAboutCentre(sess.draftCrop, 0.5));
    updateDraftCrop(c, moveCropWithin(sess.draftCrop, 0.05, -0.04), true);
    const turned = quarterTurnCrop(sess.draftCrop, true);
    rotateStep(c, 90);
    expect(sess.draftCrop).toEqual(turned);
  });

  it('shrinks a turned crop about its centre when perspective pushes it out', () => {
    const c = session();
    const sess = c.geometrySession;
    if (!sess) throw new Error('no session');
    sess.draftAspect = { kind: 'ratio', num: 3, den: 2 };
    updateDraftPerspective(c, { aspect: 20 });
    updateDraftCrop(c, scaleCropAboutCentre(sess.draftCrop, 0.95));
    updateDraftCrop(c, moveCropWithin(sess.draftCrop, 0.03, 0.02), true);
    const turned = quarterTurnCrop(sess.draftCrop, true);
    rotateStep(c, 90);
    const { sw, sh } = sourceDims(sess);
    expect(cropFits(turned, sw, sh, 0, perspectiveInverse(sess.draftPerspective))).toBe(false);
    expectLockedAndInside(sess);
    expect(pixelAspect(sess)).toBeCloseTo(2 / 3, 6);
    expect(sess.draftCrop.w).toBeLessThan(turned.w);
    expect(sess.draftCrop.x + sess.draftCrop.w / 2).toBeCloseTo(turned.x + turned.w / 2, 6);
    expect(sess.draftCrop.y + sess.draftCrop.h / 2).toBeCloseTo(turned.y + turned.h / 2, 6);
  });

  it('restores the lock on the next gesture for a crop saved off ratio', () => {
    const c = session();
    const sess = c.geometrySession;
    if (!sess) throw new Error('no session');
    sess.draftAspect = { kind: 'ratio', num: 3, den: 2 };
    sess.draftCrop = { x: 0.2, y: 0.2, w: 0.5, h: 0.6 };
    updateDraftCrop(c, moveCropWithin(sess.draftCrop, 0.02, 0), true);
    expectLockedAndInside(sess);
    expect(sess.draftCrop.w).toBeLessThanOrEqual(0.5 + 1e-9);
    expect(sess.draftCrop.h).toBeLessThanOrEqual(0.6 + 1e-9);
  });

  it.each<[string, (c: TestCtx, sess: GeometrySession) => void]>([
    [
      'a rotate whose turned centre leaves the frame',
      (c, sess) => {
        updateDraftPerspective(c, { vertical: -29.9, horizontal: 28, aspect: -28.1 });
        sess.draftCrop = { x: 0.26, y: 0.024, w: 0.2, h: 0.2 };
        rotateStep(c, 90);
      }
    ],
    [
      'a straighten that swings a corner crop off the photo',
      (c, sess) => {
        sess.draftCrop = { x: 0, y: 0, w: 0.15, h: 0.15 };
        updateDraftAngle(c, 10);
      }
    ],
    [
      'a move of an off-ratio crop past a straightened edge',
      (c, sess) => {
        updateDraftAngle(c, 15);
        sess.draftCrop = { x: 0.3, y: 0.3, w: 0.1, h: 0.25 };
        updateDraftCrop(c, moveCropWithin(sess.draftCrop, -0.25, -0.25), true);
      }
    ]
  ])('never collapses the crop on %s', (_name, run) => {
    const c = session();
    const sess = c.geometrySession;
    if (!sess) throw new Error('no session');
    sess.draftAspect = { kind: 'ratio', num: 3, den: 2 };
    run(c, sess);
    expectLockedAndInside(sess);
  });

  it('turns a free crop at its own shape', () => {
    const c = session();
    const sess = c.geometrySession;
    if (!sess) throw new Error('no session');
    sess.draftAspect = { kind: 'free' };
    updateDraftCrop(c, { x: 0.1, y: 0.1, w: 0.7, h: 0.4 });
    updateDraftPerspective(c, { aspect: 20 });
    const { sw, sh } = sourceDims(sess);
    const shape = cropPixelAspect(sess.draftCrop, sw, sh, sess.draftAngle);
    rotateStep(c, 90);
    expect(pixelAspect(sess)).toBeCloseTo(1 / shape, 6);
  });
});
