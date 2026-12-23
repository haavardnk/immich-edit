import { describe, expect, it } from 'vitest';
import { presetNameTaken, sortPresets, type NamedPreset } from '#lib/namedPresets/presetNames.ts';

function preset(id: string, name: string): NamedPreset {
  return { id, name };
}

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
