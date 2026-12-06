import type { ExportPreset } from '#lib/api/exportPresets.ts';
import { describe, expect, it } from 'vitest';
import { presetEdited, presetNameTaken, sortPresets } from '#lib/panels/export/presetState.ts';
import { defaultExportForm } from '#lib/panels/export/settings.ts';

function preset(id: string, name: string, form: Record<string, unknown> = {}): ExportPreset {
  return {
    id,
    name,
    form,
    destination: 'download',
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z'
  };
}

describe('presetEdited', () => {
  const web = preset('web', 'Web', { format: 'webp', quality: 80 });
  const applied = { ...defaultExportForm(), format: 'webp' as const, quality: 80 };

  it('is false for the form the preset applies', () => {
    expect(presetEdited(web, applied, 'download')).toBe(false);
  });

  it('is true once a field or the destination changes', () => {
    expect(presetEdited(web, { ...applied, quality: 70 }, 'download')).toBe(true);
    expect(presetEdited(web, applied, 'immich')).toBe(true);
  });

  it('reads a stored form the way applying it does', () => {
    expect(presetEdited(preset('old', 'Old', {}), defaultExportForm(), 'download')).toBe(false);
  });

  it('ignores the qualities a format round trip remembers', () => {
    const jpeg = preset('jpeg', 'JPEG', {});
    const form = { ...defaultExportForm(), qualities: { jpeg: 90, webp: 85 } };
    expect(presetEdited(jpeg, form, 'download')).toBe(false);
  });

  it('compares album ids the same way on both sides before the library loads', () => {
    const album = preset('album', 'Album', { albumIds: ['gone'] });
    expect(presetEdited(album, { ...defaultExportForm(), albumIds: ['gone'] }, 'download')).toBe(
      false
    );
    expect(presetEdited(album, defaultExportForm(), 'download')).toBe(true);
  });
});

describe('presetNameTaken', () => {
  const presets = [preset('a', 'Web'), preset('b', 'Print TIFF')];

  it('matches names ignoring case and surrounding spaces', () => {
    expect(presetNameTaken(presets, '  web ')).toBe(true);
    expect(presetNameTaken(presets, 'print tiff')).toBe(true);
    expect(presetNameTaken(presets, 'Webs')).toBe(false);
  });

  it('folds only ASCII letters, as the server does', () => {
    expect(presetNameTaken([preset('c', 'Café')], 'CAFÉ')).toBe(false);
    expect(presetNameTaken([preset('c', 'Café')], 'cAFé')).toBe(true);
  });

  it('lets a preset keep its own name', () => {
    expect(presetNameTaken(presets, 'WEB', 'a')).toBe(false);
    expect(presetNameTaken(presets, 'Web', 'b')).toBe(true);
  });
});

describe('sortPresets', () => {
  it('orders by name ignoring case, as the server lists them', () => {
    const sorted = sortPresets([preset('1', 'web'), preset('2', 'Archive'), preset('3', 'Print')]);
    expect(sorted.map((p) => p.name)).toEqual(['Archive', 'Print', 'web']);
  });
});
