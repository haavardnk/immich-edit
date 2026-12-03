import type { GeneratedMask } from '#lib/api/masks.ts';
import { editsToManifest } from '#lib/edits/manifest.ts';
import type { AssetDetail } from '#lib/types/asset.ts';
import { neutralEdits, type EditRecord } from '#lib/types/edits.ts';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  getAsset: vi.fn(),
  getEdits: vi.fn(),
  putEdits: vi.fn(),
  clickMask: vi.fn()
}));

vi.mock('#lib/api/assets.ts', () => ({ getAsset: mocks.getAsset }));
vi.mock('#lib/api/edits.ts', () => ({
  getEdits: mocks.getEdits,
  putEdits: mocks.putEdits,
  deleteEdits: vi.fn(() => Promise.resolve()),
  restoreEdits: vi.fn(),
  listEditHistory: vi.fn(() => Promise.resolve([])),
  autoEdits: vi.fn()
}));
vi.mock('#lib/api/masks.ts', () => ({
  clickMask: mocks.clickMask,
  generateMask: vi.fn(),
  rebakeMask: vi.fn()
}));
vi.mock('#lib/api/lensProfile.ts', () => ({ getLensProfile: vi.fn(() => Promise.resolve(null)) }));
vi.mock('#lib/api/preview.ts', async (original) => ({
  ...(await original<typeof import('#lib/api/preview.ts')>()),
  livePreview: vi.fn(() => new Promise<never>(() => undefined))
}));

import { editor } from '#lib/stores/editor.svelte.ts';

function asset(id: string): AssetDetail {
  return {
    id,
    originalFileName: `${id}.raw`,
    type: 'IMAGE',
    originalMimeType: 'image/x-raw',
    fileCreatedAt: null,
    updatedAt: null,
    checksum: null,
    isFavorite: false,
    exifInfo: null,
    tags: []
  };
}

function record(id: string): EditRecord {
  return {
    schema_version: 1,
    asset_id: id,
    renderer_version: 'test',
    manifest: editsToManifest(neutralEdits()),
    hash: `hash-${id}`,
    updated_at: '2026-12-01T00:00:00Z',
    immich_updated_at: null,
    immich_checksum: null
  };
}

describe('editor mask requests across photos', () => {
  beforeEach(async () => {
    editor.unload();
    vi.clearAllMocks();
    mocks.getAsset.mockImplementation((id: string) => Promise.resolve(asset(id)));
    mocks.getEdits.mockImplementation((id: string) => Promise.resolve(record(id)));
    await editor.load('asset-1');
  });

  it('opening another photo frees the busy flag and drops the pending result', async () => {
    let resolve = (_mask: GeneratedMask): void => undefined;
    mocks.clickMask.mockReturnValueOnce(new Promise<GeneratedMask>((done) => (resolve = done)));

    const pending = editor.addClickLayer([{ x: 0.5, y: 0.5, positive: true }]);
    expect(editor.maskGenerating).toBe(true);
    await editor.load('asset-2');
    expect(editor.maskGenerating).toBe(false);

    resolve({
      raster_id: 'stale',
      prob_raster_id: 'stale-prob',
      width: 1,
      height: 1,
      model_id: 'sam',
      backend: 'cpu',
      elapsed_ms: 1
    });

    await expect(pending).resolves.toBeNull();
    expect(editor.assetId).toBe('asset-2');
    expect(editor.edits.masks).toEqual([]);
    expect(editor.canUndo).toBe(false);
    expect(mocks.putEdits).not.toHaveBeenCalled();
  });
});
