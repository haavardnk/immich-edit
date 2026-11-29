import { describe, expect, it, vi } from 'vitest';
import type { ImmichExportResult } from '#lib/api/export.ts';
import { assetSummaries } from '#lib/api/map.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { trash } from '#lib/stores/trash.svelte.ts';
import { stubPager } from '#lib/testing/pager.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import { reportUpload, uploadOutcome } from './uploadOutcome';

vi.mock('#lib/api/map.ts', () => ({ assetSummaries: vi.fn() }));
vi.mock('#lib/stores/trash.svelte.ts', () => ({ trash: { removeTrashed: vi.fn() } }));

function result(patch: Partial<ImmichExportResult> = {}): ImmichExportResult {
  return {
    asset_id: 'new',
    filename: 'IMG_0001_edit.jpg',
    status: 'created',
    warnings: [],
    original_trashed: false,
    ...patch
  };
}

describe('upload outcome', () => {
  it('reports a new upload', () => {
    expect(uploadOutcome(result())).toEqual({
      kind: 'success',
      message: 'Uploaded IMG_0001_edit.jpg to Immich'
    });
  });

  it('warns when nothing was uploaded', () => {
    expect(uploadOutcome(result({ status: 'skipped' }))).toEqual({
      kind: 'warning',
      message: 'Not uploaded: this photo is already in Immich from an earlier export'
    });
    expect(uploadOutcome(result({ status: 'duplicate' })).kind).toBe('warning');
  });

  it('says where the replaced export and the original went', () => {
    expect(uploadOutcome(result({ replaced_asset_id: 'old' })).message).toBe(
      'Uploaded IMG_0001_edit.jpg to Immich; the earlier export moved to the Immich trash'
    );
    expect(uploadOutcome(result({ original_trashed: true })).message).toBe(
      'Uploaded IMG_0001_edit.jpg to Immich; the original moved to the Immich trash'
    );
  });
});

describe('report upload', () => {
  const A = '11111111-1111-1111-1111-111111111111';

  it('hands the trash the listed upload and lands where the photo went', async () => {
    const upload = { id: 'new' } as AssetSummary;
    browsing.set([{ id: A } as AssetSummary], stubPager());
    vi.mocked(assetSummaries).mockResolvedValueOnce([upload]);
    vi.mocked(trash.removeTrashed).mockReturnValueOnce(new Map([[`${A}_1`, 'new']]));

    const report = await reportUpload(`${A}_1`, result({ original_trashed: true }));

    expect(assetSummaries).toHaveBeenCalledWith(['new']);
    expect(trash.removeTrashed).toHaveBeenCalledWith(
      [A],
      'Uploaded IMG_0001_edit.jpg to Immich; the original moved to the Immich trash',
      { successors: new Map([[A, upload]]), follow: [`${A}_1`] }
    );
    expect(report.landing).toBe('new');
    browsing.clear();
  });

  it('trashes nothing and lands nowhere for a plain upload', async () => {
    vi.mocked(trash.removeTrashed).mockClear();
    expect((await reportUpload(A, result())).landing).toBeNull();
    expect(trash.removeTrashed).not.toHaveBeenCalled();
  });
});
