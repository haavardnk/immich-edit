import type { Model } from '#lib/api/models.ts';
import {
  formatSeconds,
  formatSize,
  installPercent,
  kindDescription,
  kindLabel,
  licenceSummary,
  licenceTitle,
  modelActionFailure,
  modelDetail,
  needsGpu,
  needsLicence,
  recommendedDownloads,
  tierBadge
} from '#lib/utils/models.ts';
import { describe, expect, it } from 'vitest';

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
  name: 'SAM 3',
  kind: 'parts',
  tier: 'optional',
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
    ['parts', 'Face and body'],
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
    [2_460_000_000, '2.5 GB'],
    [1_812_000_000_000, '1.8 TB']
  ])('formats %i bytes as %s', (bytes, expected) => {
    expect(formatSize(bytes)).toBe(expected);
  });
});

describe('kind descriptions', () => {
  it.each([
    ['subject', 'Main subject and background'],
    ['sky', 'The sky on its own'],
    ['depth', 'Near and far by distance'],
    ['semantic', 'People, sky, water, plants, buildings and more by name'],
    ['click', 'Any object you click or box'],
    ['parts', 'Skin, hair, eyes, lips, teeth, hands and clothing, per person'],
    ['denoise', 'Cleaner RAW photos at high ISO'],
    ['unknown-kind', null]
  ])('describes %s', (kind, expected) => {
    expect(kindDescription(kind)).toBe(expected);
  });

  it.each([
    ['recommended', 'recommended'],
    ['optional', 'optional'],
    ['alternative', null],
    ['low_memory', null]
  ] as const)('badges the %s tier as %s', (tier, expected) => {
    expect(tierBadge(entry('x', { tier }))).toBe(expected);
  });
});

describe('model detail', () => {
  it.each([
    [
      { gpu_mb: 400, gpu_ms: 500, cpu_ms: 4000 },
      '100 MB · 400 MB VRAM · ~500 ms GPU · ~4.0 s CPU · MIT'
    ],
    [{ gpu_mb: 400, gpu_ms: 500, cpu_ms: 0 }, '100 MB · 400 MB VRAM · ~500 ms GPU · MIT'],
    [
      { gpu_mb: 2460, gpu_ms: 1320, cpu_ms: 8900, gpu_only: true },
      '100 MB · 2.5 GB VRAM · ~1.3 s GPU · MIT'
    ],
    [
      { kind: 'denoise', input_edge: 512, gpu_mb: 1000, gpu_ms: 80, cpu_ms: 900 },
      '100 MB · 1.0 GB VRAM · ~80 ms GPU · ~900 ms CPU per 512 px tile · MIT'
    ]
  ] as const)('reads %o as %s', (patch, expected) => {
    expect(modelDetail(entry('x', patch))).toBe(expected);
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
  it('never includes an optional model, even one without a licence or GPU need', () => {
    const optional = entry('extra', { tier: 'optional' });
    expect(recommendedDownloads([entry('ormbg'), optional, SAM3], 'gpu').map((m) => m.id)).toEqual([
      'ormbg'
    ]);
  });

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
    expect(licenceTitle(SAM3)).toBe('Download SAM 3?');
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

describe('model action failure', () => {
  it.each([
    [{}, "Couldn't download BiRefNet Lite: HTTP 400"],
    [{ installing: true }, "Couldn't cancel the BiRefNet Lite download: HTTP 400"],
    [{ installed: true }, "Couldn't remove BiRefNet Lite: HTTP 400"]
  ])('names the action for %o', (patch, expected) => {
    const failed = entry('birefnet_lite', { name: 'BiRefNet Lite', ...patch });
    expect(modelActionFailure(failed, 'HTTP 400')).toBe(expected);
  });
});
