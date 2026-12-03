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

import { addBrushLayer, addClickLayer, type MaskGenCtx } from '#lib/stores/editor/maskGen.ts';
import { endMaskSession } from '#lib/stores/editor/maskRequest.ts';
import { neutralEdits } from '#lib/types/edits.ts';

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
