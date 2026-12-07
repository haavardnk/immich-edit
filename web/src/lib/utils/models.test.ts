import type { Model } from '#lib/api/models.ts';
import { describe, expect, it } from 'vitest';
import {
  formatSeconds,
  formatSize,
  installPercent,
  kindLabel,
  licenceSummary,
  licenceTitle,
  needsGpu,
  needsLicence,
  recommendedDownloads
} from './models';

function model(size_bytes: number, progress_bytes: number): Model {
  return { size_bytes, progress_bytes } as Model;
}

function entry(id: string, patch: Partial<Model> = {}): Model {
  return {
    id,
    name: id,
    kind: 'subject',
    tier: 'recommended',
    license: 'MIT',
    licence_url: null,
    licence_terms: null,
    requires_acceptance: false,
    gpu_only: false,
    size_bytes: 100_000_000,
    file_count: 1,
    installed: false,
    installing: false,
    ...patch
  } as Model;
}

const SAM3 = entry('sam3_parts', {
  name: 'SAM 3 Parts',
  license: 'SAM License',
  licence_url: 'https://example.net/LICENSE',
  licence_terms:
    "This model is under Meta's SAM License, not an open-source licence. Whoever downloads it agrees to its terms, including trade-control and sanctions rules.",
  requires_acceptance: true,
  gpu_only: true,
  size_bytes: 1_039_142_186,
  file_count: 3
});

describe('models', () => {
  it.each([
    ['semantic', 'Scene classes'],
    ['click', 'Click to select'],
    ['denoise', 'AI Denoise'],
    ['unknown-kind', 'unknown-kind']
  ])('labels %s as %s', (kind, expected) => {
    expect(kindLabel(kind)).toBe(expected);
  });

  it.each([
    [0, 0, 0],
    [200, 100, 50],
    [200, 400, 100],
    [1_039_142_186, 519_571_093, 50]
  ])('reports %i/%i bytes as %i%%', (size, progress, expected) => {
    expect(installPercent(model(size, progress))).toBe(expected);
  });

  it.each([
    [999, '999 ms'],
    [1000, '1.0 s'],
    [3200, '3.2 s']
  ])('formats %i ms as %s', (ms, expected) => {
    expect(formatSeconds(ms)).toBe(expected);
  });

  it.each([
    [1_500_000, '2 MB'],
    [999_000_000, '999 MB'],
    [1_039_142_186, '1.0 GB'],
    [2_460_000_000, '2.5 GB']
  ])('formats %i bytes as %s', (bytes, expected) => {
    expect(formatSize(bytes)).toBe(expected);
  });
});

describe('GPU-only models', () => {
  it.each([
    ['gpu', false],
    ['auto', false],
    ['cpu', true],
    ['off', true]
  ])('on a %s runtime needs a GPU: %s', (runtime, expected) => {
    expect(needsGpu(SAM3, runtime)).toBe(expected);
    expect(needsGpu(entry('ormbg'), runtime)).toBe(false);
  });
});

describe('recommended downloads', () => {
  it('skips installed, installing, licensed and unusable models', () => {
    const models = [
      entry('ormbg'),
      entry('skyseg', { installed: true }),
      entry('depth', { installing: true }),
      entry('alt', { tier: 'alternative' }),
      SAM3,
      entry('gpu_free', { requires_acceptance: false, gpu_only: true })
    ];
    expect(recommendedDownloads(models, 'gpu').map((m) => m.id)).toEqual(['ormbg', 'gpu_free']);
    expect(recommendedDownloads(models, 'cpu').map((m) => m.id)).toEqual(['ormbg']);
  });
});

describe('licence confirm', () => {
  it('asks before downloading a licensed model, never once it is on its way', () => {
    expect(needsLicence(SAM3)).toBe(true);
    expect(needsLicence({ ...SAM3, installing: true })).toBe(false);
    expect(needsLicence({ ...SAM3, installed: true })).toBe(false);
    expect(needsLicence(entry('ormbg'))).toBe(false);
  });

  it('names the model and gives its size, file count and GPU need', () => {
    expect(licenceTitle(SAM3)).toBe('Download SAM 3 Parts?');
    expect(licenceSummary(SAM3)).toBe('1.0 GB in 3 files · runs on the GPU only');
  });

  it.each([
    [{ file_count: 1, gpu_only: true }, '96 MB · runs on the GPU only'],
    [{ file_count: 2, gpu_only: false }, '96 MB in 2 files'],
    [{ file_count: 1, gpu_only: false }, '96 MB']
  ])('summarises %o as %s', (patch, expected) => {
    expect(licenceSummary(entry('x', { size_bytes: 96_000_000, ...patch }))).toBe(expected);
  });
});
