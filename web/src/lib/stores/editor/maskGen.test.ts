import type { GeneratedMask } from '#lib/api/masks.ts';
import type { fetchRaster, RasterMeta } from '#lib/api/rasters.ts';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  clickMask: vi.fn(),
  generateMask: vi.fn(),
  rebakeMask: vi.fn(),
  uploadRaster: vi.fn(),
  fetchRaster: vi.fn(() => Promise.resolve({ width: 1, height: 1, bytes: new Uint8Array(1) }))
}));

vi.mock('#lib/api/masks.ts', () => ({
  clickMask: mocks.clickMask,
  generateMask: mocks.generateMask,
  rebakeMask: mocks.rebakeMask
}));
vi.mock('#lib/api/rasters.ts', () => ({
  uploadRaster: mocks.uploadRaster,
  fetchRaster: mocks.fetchRaster
}));

import {
  addBrushLayer,
  addClickLayer,
  addGeneratedComponent,
  addGeneratedLayer,
  type MaskGenCtx
} from '#lib/stores/editor/maskGen.ts';
import { endMaskSession } from '#lib/stores/editor/maskRequest.ts';
import { photoFaces } from '#lib/stores/photoFaces.svelte.ts';
import { ApiError } from '#lib/api/client.ts';
import { neutralEdits } from '#lib/types/edits.ts';
import { makeLayer } from '#lib/types/masks.ts';

function deferred<T>(): {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (error: Error) => void;
} {
  let resolve!: (value: T) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

function mask(id: string): GeneratedMask {
  return {
    raster_id: id,
    prob_raster_id: `${id}-prob`,
    width: 1,
    height: 1,
    model_id: 'sam',
    backend: 'cpu',
    elapsed_ms: 1
  };
}

function makeCtx(assetId: string): MaskGenCtx {
  return {
    assetId,
    edits: neutralEdits(),
    meta: null,
    error: null,
    maskGenerating: false,
    maskError: null,
    maskRetry: null,
    activeLayerId: null,
    activeMaskComponentId: null,
    brushBuffers: {},
    brushBufferSource: {},
    clickTool: { layerId: null, mode: 'add', negative: false },
    patchMaskLayer: vi.fn(),
    patchMaskComponent: vi.fn(),
    updateMaskComponentKind: vi.fn(),
    addMaskComponent: vi.fn(() => Promise.resolve(null)),
    removeMaskComponent: vi.fn(() => Promise.resolve()),
    onCommit: vi.fn(() => Promise.resolve())
  };
}

function switchPhoto(ctx: MaskGenCtx, assetId: string): void {
  endMaskSession(ctx);
  ctx.assetId = assetId;
  ctx.edits = neutralEdits();
  ctx.clickTool = { layerId: null, mode: 'add', negative: false };
}

const point = [{ x: 0.5, y: 0.5, positive: true }];

describe('mask results for a previous photo', () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it('are dropped while the new photo owns the busy flag', async () => {
    const stale = deferred<GeneratedMask>();
    const fresh = deferred<GeneratedMask>();
    mocks.clickMask.mockReturnValueOnce(stale.promise).mockReturnValueOnce(fresh.promise);
    const ctx = makeCtx('a');

    const first = addClickLayer(ctx, point);
    expect(ctx.maskGenerating).toBe(true);
    switchPhoto(ctx, 'b');
    expect(ctx.maskGenerating).toBe(false);
    const second = addClickLayer(ctx, point);
    expect(mocks.clickMask).toHaveBeenLastCalledWith('b', point, 0, 0, undefined, false, undefined);

    stale.resolve(mask('stale'));
    await expect(first).resolves.toBeNull();
    expect(ctx.edits.masks).toEqual([]);
    expect(ctx.clickTool.layerId).toBeNull();
    expect(ctx.onCommit).not.toHaveBeenCalled();
    expect(ctx.maskGenerating).toBe(true);

    fresh.resolve(mask('fresh'));
    const layerId = await second;
    expect(ctx.edits.masks.map((layer) => layer.id)).toEqual([layerId]);
    expect(ctx.onCommit).toHaveBeenCalledOnce();
    expect(ctx.maskGenerating).toBe(false);
  });

  it('are dropped after returning to the same photo', async () => {
    const stale = deferred<GeneratedMask>();
    mocks.clickMask.mockReturnValueOnce(stale.promise);
    const ctx = makeCtx('a');

    const first = addClickLayer(ctx, point);
    switchPhoto(ctx, 'b');
    switchPhoto(ctx, 'a');
    stale.resolve(mask('stale'));

    await expect(first).resolves.toBeNull();
    expect(ctx.edits.masks).toEqual([]);
    expect(ctx.onCommit).not.toHaveBeenCalled();
  });

  it('are dropped when the switch lands while the raster loads', async () => {
    const raster = deferred<Awaited<ReturnType<typeof fetchRaster>>>();
    mocks.clickMask.mockResolvedValueOnce(mask('stale'));
    mocks.fetchRaster.mockReturnValueOnce(raster.promise);
    const ctx = makeCtx('a');

    const first = addClickLayer(ctx, point);
    await vi.waitFor(() => expect(mocks.fetchRaster).toHaveBeenCalledWith('stale'));
    switchPhoto(ctx, 'b');
    raster.resolve({ width: 1, height: 1, bytes: new Uint8Array(1) });

    await expect(first).resolves.toBeNull();
    expect(ctx.brushBuffers).toEqual({});
    expect(ctx.onCommit).not.toHaveBeenCalled();
  });

  it('do not report their failure on the new photo', async () => {
    const stale = deferred<GeneratedMask>();
    mocks.clickMask.mockReturnValueOnce(stale.promise);
    const ctx = makeCtx('a');

    const first = addClickLayer(ctx, point);
    switchPhoto(ctx, 'b');
    stale.reject(new Error('model crashed'));

    await expect(first).resolves.toBeNull();
    expect(ctx.maskError).toBeNull();
    expect(ctx.maskRetry).toBeNull();
    expect(ctx.maskGenerating).toBe(false);
  });

  it('include a brush raster uploaded for the previous photo', async () => {
    const upload = deferred<RasterMeta>();
    mocks.uploadRaster.mockReturnValueOnce(upload.promise);
    const ctx = makeCtx('a');

    const added = addBrushLayer(ctx);
    switchPhoto(ctx, 'b');
    upload.resolve({ raster_id: 'r', width: 1, height: 1, size: 1, created_at: '' });

    await expect(added).resolves.toBeNull();
    expect(ctx.edits.masks).toEqual([]);
    expect(ctx.onCommit).not.toHaveBeenCalled();
  });

  it('still land on the photo that asked for them', async () => {
    mocks.clickMask.mockResolvedValueOnce(mask('kept'));
    const ctx = makeCtx('a');

    const layerId = await addClickLayer(ctx, point);

    expect(ctx.edits.masks.map((layer) => layer.id)).toEqual([layerId]);
    expect(ctx.clickTool.layerId).toBe(layerId);
    expect(ctx.onCommit).toHaveBeenCalledWith('Masks');
    expect(ctx.maskGenerating).toBe(false);
  });
});

describe('people masks', () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it('ask for the picked face and keep the person on the new layer', async () => {
    mocks.generateMask.mockResolvedValueOnce(mask('person'));
    const ctx = makeCtx('a');
    const person = { face_id: 'face-2', person_id: 'p-2', label: 'Ola Nordmann' };

    await addGeneratedLayer(ctx, { kind: 'people', person });

    expect(mocks.generateMask).toHaveBeenCalledWith('a', { kind: 'people', face_id: 'face-2' });
    expect(ctx.edits.masks[0]?.components[0]?.generated).toEqual({
      model_id: 'sam',
      kind: 'people',
      prob_raster_id: 'person-prob',
      grow: 0,
      feather: 0,
      person
    });
  });

  it('ask for everyone without a face when added to a layer', async () => {
    mocks.generateMask.mockResolvedValueOnce(mask('everyone'));
    const ctx = makeCtx('a');
    const layer = makeLayer('Mask 1');
    ctx.edits = { ...ctx.edits, masks: [layer] };

    await addGeneratedComponent(ctx, layer.id, { kind: 'people' }, 'subtract');

    expect(mocks.generateMask).toHaveBeenCalledWith('a', { kind: 'people' });
    const patch = vi.mocked(ctx.patchMaskLayer).mock.calls[0]?.[1];
    const added = patch?.components?.at(-1);
    expect(added?.mode).toBe('subtract');
    expect(added?.generated).toEqual({
      model_id: 'sam',
      kind: 'people',
      prob_raster_id: 'everyone-prob',
      grow: 0,
      feather: 0
    });
  });

  it.each([
    { message: 'unknown face', forgets: true },
    { message: 'no person found at this face', forgets: false }
  ])('forget the photo faces after "$message": $forgets', async ({ message, forgets }) => {
    const forget = vi.spyOn(photoFaces, 'forget');
    mocks.generateMask.mockRejectedValueOnce(new ApiError(400, 'bad_request', message));
    const ctx = makeCtx('a');
    const person = { face_id: 'gone', person_id: null, label: 'Person 2' };

    await addGeneratedLayer(ctx, { kind: 'people', person });

    expect(ctx.maskError).toBe(message);
    expect(forget).toHaveBeenCalledTimes(forgets ? 1 : 0);
    if (forgets) expect(forget).toHaveBeenCalledWith('a');
    forget.mockRestore();
  });
});

describe('part masks', () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it('ask for the part of the picked person and keep both on the shape', async () => {
    mocks.generateMask.mockResolvedValueOnce(mask('lips'));
    const ctx = makeCtx('a');
    const layer = makeLayer('Mask 1');
    ctx.edits = { ...ctx.edits, masks: [layer] };
    const person = { face_id: 'face-1', person_id: 'p-1', label: 'Hanne Kristiansen' };

    await addGeneratedComponent(
      ctx,
      layer.id,
      { kind: 'parts', maskClass: 'lips', person },
      'intersect'
    );

    expect(mocks.generateMask).toHaveBeenCalledWith('a', {
      kind: 'parts',
      class: 'lips',
      face_id: 'face-1'
    });
    const added = vi.mocked(ctx.patchMaskLayer).mock.calls[0]?.[1]?.components?.at(-1);
    expect(added?.mode).toBe('intersect');
    expect(added?.generated).toMatchObject({ kind: 'parts', class: 'lips', person });
  });

  it('ask for a part of everyone without a face', async () => {
    mocks.generateMask.mockResolvedValueOnce(mask('shoes'));
    const ctx = makeCtx('a');

    await addGeneratedLayer(ctx, { kind: 'parts', maskClass: 'shoes' });

    expect(mocks.generateMask).toHaveBeenCalledWith('a', { kind: 'parts', class: 'shoes' });
    expect(ctx.edits.masks[0]?.components[0]?.generated).not.toHaveProperty('person');
  });
});
