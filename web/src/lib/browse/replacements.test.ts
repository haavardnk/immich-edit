import { beforeEach, describe, expect, it, vi } from 'vitest';
import { assetSummaries } from '#lib/api/map.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { stubPager } from '#lib/testing/pager.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import { listedReplacements, replacedBy } from './replacements';

vi.mock('#lib/api/map.ts', () => ({ assetSummaries: vi.fn() }));

const A = '11111111-1111-1111-1111-111111111111';
const B = '22222222-2222-2222-2222-222222222222';

function listed(id: string): AssetSummary {
  return { id } as AssetSummary;
}

beforeEach(() => {
  vi.mocked(assetSummaries).mockReset();
  browsing.set([listed(A), listed(`${A}_1`)], stubPager());
});

describe('replacedBy', () => {
  it('names the original, else the earlier export, else nothing', () => {
    expect(replacedBy(`${A}_1`, { original_trashed: true, replaced_asset_id: B })).toBe(A);
    expect(replacedBy(A, { replaced_asset_id: B })).toBe(B);
    expect(replacedBy(A, {})).toBeNull();
  });
});

describe('listedReplacements', () => {
  it('fetches only uploads whose replaced photo is listed, in chunks of 100', async () => {
    vi.mocked(assetSummaries).mockImplementation(async (ids) => ids.map(listed));
    const many = Array.from({ length: 101 }, (_, i) => ({
      source: `${A}_1`,
      upload: { asset_id: `new-${i}`, replaced_asset_id: i === 0 ? A : `gone-${i}` }
    }));
    browsing.set([listed(A), ...many.slice(1).map((_, i) => listed(`gone-${i + 1}`))], stubPager());

    const found = await listedReplacements([
      ...many,
      { source: B, upload: { asset_id: 'new-b', original_trashed: true } }
    ]);

    expect(vi.mocked(assetSummaries).mock.calls.map(([ids]) => ids.length)).toEqual([100, 1]);
    expect(found.size).toBe(101);
    expect(found.get(A)?.id).toBe('new-0');
    expect(found.has(B)).toBe(false);
  });

  it('gives no successor when the lookup fails or the upload is not an image', async () => {
    vi.mocked(assetSummaries).mockRejectedValueOnce(new Error('down'));
    const upload = { source: A, upload: { asset_id: 'new', original_trashed: true } };
    expect((await listedReplacements([upload])).size).toBe(0);
    vi.mocked(assetSummaries).mockResolvedValueOnce([]);
    expect((await listedReplacements([upload])).size).toBe(0);
  });

  it('gives no successor the view does not hold', async () => {
    vi.mocked(assetSummaries).mockImplementation(async (ids) => ids.map(listed));
    browsing.set([listed(A), listed(B)], stubPager({ holds: async () => new Set(['new-b']) }));

    const found = await listedReplacements([
      { source: A, upload: { asset_id: 'new-a', original_trashed: true } },
      { source: B, upload: { asset_id: 'new-b', original_trashed: true } }
    ]);

    expect(assetSummaries).toHaveBeenCalledWith(['new-b']);
    expect([...found.keys()]).toEqual([B]);
  });

  it('gives no successor without a pager to ask', async () => {
    browsing.set([listed(A)]);
    const upload = { source: A, upload: { asset_id: 'new', original_trashed: true } };
    expect((await listedReplacements([upload])).size).toBe(0);
    expect(assetSummaries).not.toHaveBeenCalled();
  });
});
