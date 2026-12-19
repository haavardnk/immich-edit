import { describe, expect, it, vi } from 'vitest';
import {
  assetPlaceholder,
  assetThumbUrl,
  editedThumbUrl,
  immichPreviewUrl,
  thumbUrl
} from '#lib/api/assets.ts';
import { hdrDisplay } from '#lib/device/hdrDisplay.svelte.ts';
import { editedThumbs } from '#lib/stores/editedThumbs.svelte.ts';

const HDR_FILE = '0b7c3c1e-5f2a-4c8e-9d1b-2a3f4e5d6c7b';

vi.mock('#lib/api/edits.ts', () => ({ listEditedAssets: vi.fn() }));
vi.mock('#lib/device/hdrDisplay.svelte.ts', () => ({ hdrDisplay: { grid: false } }));
vi.mock('#lib/stores/hdrFiles.svelte.ts', () => ({
  hdrFiles: { has: (id: string) => id === '0b7c3c1e-5f2a-4c8e-9d1b-2a3f4e5d6c7b' }
}));

describe('Immich thumbnail URLs', () => {
  it('carry a version built from the thumbhash and the checksum', () => {
    expect(assetThumbUrl({ id: 'a', thumbhash: '1QcS+HQ/h4=', checksum: 'sha1' })).toBe(
      '/api/assets/a/thumb?size=thumbnail&c=8dfd58d57b6a2c14'
    );
    expect(immichPreviewUrl({ id: 'a', thumbhash: 'h', checksum: 's' })).toBe(
      '/api/assets/a/thumb?size=preview&c=ed0c3757f60c4582'
    );
  });

  it('change version when only the checksum changes', () => {
    const before = assetThumbUrl({ id: 'a', thumbhash: '1QcS+HQ/h4=', checksum: 'sha1' });
    const after = assetThumbUrl({ id: 'a', thumbhash: '1QcS+HQ/h4=', checksum: 'sha2' });
    expect(after).toBe('/api/assets/a/thumb?size=thumbnail&c=8dfd58d57e6a30cd');
    expect(after).not.toBe(before);
  });

  it('stay unversioned without both a thumbhash and a checksum', () => {
    expect(assetThumbUrl({ id: 'a' })).toBe('/api/assets/a/thumb?size=thumbnail');
    expect(assetThumbUrl({ id: 'a', thumbhash: 'h' })).toBe('/api/assets/a/thumb?size=thumbnail');
    expect(assetThumbUrl({ id: 'a', thumbhash: null, checksum: 's' })).toBe(
      '/api/assets/a/thumb?size=thumbnail'
    );
    expect(thumbUrl('a', 'preview', '')).toBe('/api/assets/a/thumb?size=preview');
  });

  it('share the master version between a virtual copy and its master', () => {
    const master = '0b7c3c1e-5f2a-4c8e-9d1b-2a3f4e5d6c7b';
    expect(immichPreviewUrl({ id: `${master}_1`, thumbhash: 'h', checksum: 's' })).toBe(
      `/api/assets/${master}/thumb?size=preview&c=ed0c3757f60c4582`
    );
  });
});

describe('editedThumbUrl', () => {
  it('asks for hdr only where the grid shows it', () => {
    expect(editedThumbUrl('a', 'h1', 'r1', 400, true)).toBe(
      '/api/assets/a/edited-thumb?h=h1&r=r1&size=400&hdr=true'
    );
    expect(editedThumbUrl('a', 'h1', 'r1', 400, false)).toBe(
      '/api/assets/a/edited-thumb?h=h1&r=r1&size=400'
    );
  });
});

describe('assetPlaceholder', () => {
  const thumbhash = '1QcSHQRnh493V4dIh4eXh1h4kJUI';

  it('paints the decoded thumbhash', () => {
    expect(assetPlaceholder({ id: 'p1', thumbhash })).toMatch(
      /^url\("data:image\/png;base64,.+"\)$/
    );
  });

  it('is absent without a thumbhash', () => {
    expect(assetPlaceholder({ id: 'p2' })).toBeUndefined();
    expect(assetPlaceholder({ id: 'p2', thumbhash: null })).toBeUndefined();
  });

  it('is absent for an edited asset whose thumbnail no longer matches the hash', () => {
    editedThumbs.upsert('p3', 'edit-hash', '2026-01-01T00:00:00Z');
    expect(assetPlaceholder({ id: 'p3', thumbhash })).toBeUndefined();
    editedThumbs.remove('p3');
    expect(assetPlaceholder({ id: 'p3', thumbhash })).toBeDefined();
  });
});

describe('thumbnails of hdr files', () => {
  const file = { id: HDR_FILE, thumbhash: 'h', checksum: 's' };
  const display = hdrDisplay as { grid: boolean };

  it('come from our render only while the grid shows hdr', async () => {
    const { listEditedAssets } = await import('#lib/api/edits.ts');
    vi.mocked(listEditedAssets).mockResolvedValue({ render_revision: 'r9', items: [] });
    await editedThumbs.refresh();
    expect(assetThumbUrl(file)).toBe(
      `/api/assets/${HDR_FILE}/thumb?size=thumbnail&c=ed0c3757f60c4582`
    );
    display.grid = true;
    expect(assetThumbUrl(file)).toBe(`/api/assets/${HDR_FILE}/hdr-thumb?r=r9&size=400`);
    expect(assetThumbUrl({ ...file, id: `${HDR_FILE}_2` })).toBe(
      `/api/assets/${HDR_FILE}_2/hdr-thumb?r=r9&size=400`
    );
    expect(assetThumbUrl({ id: 'sdr' })).toBe('/api/assets/sdr/thumb?size=thumbnail');
    editedThumbs.upsert(HDR_FILE, 'e1', '2026-12-18T00:00:00Z');
    expect(assetThumbUrl(file)).toBe(
      `/api/assets/${HDR_FILE}/edited-thumb?h=e1&r=r9&size=400&hdr=true`
    );
    editedThumbs.remove(HDR_FILE);
    display.grid = false;
  });
});
