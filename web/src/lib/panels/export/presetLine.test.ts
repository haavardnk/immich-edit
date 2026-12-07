import type { ExportPreset } from '#lib/api/exportPresets.ts';
import { presetLine, summaryText } from '#lib/panels/export/presetLine.ts';
import { describe, expect, it } from 'vitest';

function preset(patch: Partial<ExportPreset>): ExportPreset {
  return {
    id: 'p',
    name: 'P',
    form: { resizeMode: 'dimensions', sharpenMedia: 'screen' },
    destination: 'download',
    replace_original: false,
    is_default: false,
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    ...patch
  };
}

describe('presetLine', () => {
  it('leads with Replaces original and keeps three facts in all', () => {
    const line = presetLine(preset({ destination: 'immich', replace_original: true }));
    expect(line.replaces).toBe(true);
    expect(line.summary).toBe('JPEG 90 · to Immich');
    expect(summaryText(line)).toBe('Replaces original · JPEG 90 · to Immich');
  });

  it('ignores a stored replace on a download preset', () => {
    const line = presetLine(preset({ replace_original: true }));
    expect(line.replaces).toBe(false);
    expect(summaryText(line)).toBe('JPEG 90 · 2048 × 2048 · Sharpen Screen');
  });
});
