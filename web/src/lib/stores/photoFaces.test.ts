import type { AssetFace } from '#lib/api/faces.ts';
import { describe, expect, it, vi } from 'vitest';

const api = vi.hoisted(() => ({ getFaces: vi.fn<(id: string) => Promise<AssetFace[]>>() }));

vi.mock('#lib/api/faces.ts', () => ({ getFaces: api.getFaces }));

const { photoFaces } = await import('./photoFaces.svelte');

const FACE: AssetFace = {
  source_w: 100,
  source_h: 100,
  x: 0.1,
  y: 0.1,
  w: 0.2,
  h: 0.2,
  face_id: 'f1',
  person_id: null,
  label: 'Person 1',
  named: false,
  hidden: false
};

const SOURCE = '0b52e964-0000-4000-8000-000000000001';

describe('photoFaces', () => {
  it('loads a photo once and serves it from the cache', async () => {
    api.getFaces.mockResolvedValue([FACE]);

    expect(photoFaces.of('a')).toBeNull();
    await Promise.all([photoFaces.load('a'), photoFaces.load('a')]);
    await photoFaces.load('a');

    expect(api.getFaces).toHaveBeenCalledTimes(1);
    expect(photoFaces.of('a')).toEqual([FACE]);
    expect(photoFaces.of('b')).toBeNull();
    expect(photoFaces.of(null)).toBeNull();
  });

  it('retries a photo whose faces failed to load', async () => {
    api.getFaces.mockRejectedValueOnce(new Error('offline')).mockResolvedValueOnce([]);

    await photoFaces.load('c');
    expect(photoFaces.of('c')).toBeNull();

    await photoFaces.load('c');
    expect(photoFaces.of('c')).toEqual([]);
  });

  it('shares one fetch between a photo and its virtual copies', async () => {
    api.getFaces.mockClear();
    api.getFaces.mockResolvedValue([FACE]);

    await photoFaces.load(`${SOURCE}_2`);
    await photoFaces.load(SOURCE);

    expect(api.getFaces).toHaveBeenCalledOnce();
    expect(api.getFaces).toHaveBeenCalledWith(SOURCE);
    expect(photoFaces.of(`${SOURCE}_3`)).toEqual([FACE]);
  });

  it('refetches a forgotten photo and drops a fetch that was in flight', async () => {
    api.getFaces.mockClear();
    let finish: (faces: AssetFace[]) => void = () => undefined;
    api.getFaces.mockReturnValueOnce(new Promise((resolve) => (finish = resolve)));

    const stale = photoFaces.load('d');
    photoFaces.forget('d');
    finish([FACE]);
    await stale;
    expect(photoFaces.of('d')).toBeNull();

    api.getFaces.mockResolvedValueOnce([]);
    await photoFaces.load('d');
    expect(photoFaces.of('d')).toEqual([]);
    photoFaces.forget('d');
    expect(photoFaces.of('d')).toBeNull();
    expect(api.getFaces).toHaveBeenCalledTimes(2);
  });
});
