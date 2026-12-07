import type { AssetFace } from '#lib/api/faces.ts';
import type { EditRecord } from '#lib/types/edits.ts';
import { describe, expect, it, vi } from 'vitest';

const api = vi.hoisted(() => ({
  getFaces: vi.fn<(id: string) => Promise<AssetFace[]>>(),
  getEdits: vi.fn<(id: string) => Promise<EditRecord>>()
}));

vi.mock('#lib/api/faces.ts', () => ({ getFaces: api.getFaces }));
vi.mock('#lib/api/edits.ts', () => ({ getEdits: api.getEdits }));

const { loadFaceData, cachedFaceData } = await import('./zoomTargets');
const { photoFaces } = await import('./photoFaces.svelte');

const SOURCE = '0b52e964-0000-4000-8000-000000000002';

function face(face_id: string, hidden: boolean): AssetFace {
  return {
    source_w: 100,
    source_h: 100,
    x: 0.1,
    y: 0.1,
    w: 0.2,
    h: 0.2,
    face_id,
    person_id: null,
    label: 'Person 1',
    named: false,
    hidden
  };
}

function record(id: string): EditRecord {
  return {
    schema_version: 1,
    asset_id: id,
    immich_updated_at: null,
    immich_checksum: null,
    renderer_version: 'test',
    manifest: { schema_version: 1, ops: {} },
    updated_at: '2024-01-01T00:00:00Z',
    hash: 'hash'
  };
}

describe('zoom face data', () => {
  it('reads faces from the shared store, hidden people included, once per source photo', async () => {
    const faces = [face('shown', false), face('hidden', true)];
    api.getFaces.mockResolvedValue(faces);
    api.getEdits.mockImplementation((id) => Promise.resolve(record(id)));

    const data = await loadFaceData(SOURCE);
    await loadFaceData(`${SOURCE}_2`);

    expect(data.faces).toEqual(faces);
    expect(api.getFaces).toHaveBeenCalledOnce();
    expect(api.getEdits).toHaveBeenCalledTimes(2);
    expect(photoFaces.of(SOURCE)).toEqual(faces);
    expect(cachedFaceData(`${SOURCE}_2`)?.faces).toEqual(faces);
  });

  it('caches nothing when the faces fail to load', async () => {
    api.getFaces.mockRejectedValueOnce(new Error('offline'));

    const data = await loadFaceData('other');

    expect(data.faces).toEqual([]);
    expect(cachedFaceData('other')).toBeNull();
  });
});
