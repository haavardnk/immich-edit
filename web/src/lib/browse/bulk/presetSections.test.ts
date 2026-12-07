import { describe, expect, it } from 'vitest';
import type { Preset } from '#lib/api/presets.ts';
import { DEFAULT_PRESET_SELECTION } from '#lib/editor/copyTools.ts';
import { presetSections } from './presetSections.ts';

function preset(name: string, group_name: string | null = null, favorite = false): Preset {
  return {
    id: name,
    name,
    group_name,
    favorite,
    manifest: {} as Preset['manifest'],
    tools: DEFAULT_PRESET_SELECTION,
    created_at: '',
    updated_at: ''
  };
}

function titles(list: Preset[], query = ''): [string, string[]][] {
  return presetSections(list, query).map((s) => [s.title, s.items.map((p) => p.name)]);
}

describe('presetSections', () => {
  it('puts favourites first, then groups A to Z with ungrouped last', () => {
    const list = [
      preset('Loose'),
      preset('Warm', 'Film', true),
      preset('Mono', 'B&W'),
      preset('Kodak', 'Film')
    ];
    expect(titles(list)).toEqual([
      ['Favourites', ['Warm']],
      ['B&W', ['Mono']],
      ['Film', ['Kodak']],
      ['Ungrouped', ['Loose']]
    ]);
  });

  it('titles a lone ungrouped section All presets', () => {
    expect(titles([preset('A'), preset('B', null, true)])).toEqual([
      ['Favourites', ['B']],
      ['All presets', ['A']]
    ]);
  });

  it('keeps the ungrouped title while a query hides the named groups', () => {
    expect(titles([preset('Loose'), preset('Mono', 'B&W')], 'loo')).toEqual([
      ['Ungrouped', ['Loose']]
    ]);
  });

  it('matches names ignoring case and accents and drops empty sections', () => {
    const list = [preset('Café', 'Warm'), preset('Cold', 'Cool', true)];
    expect(titles(list, 'CAFE')).toEqual([['Warm', ['Café']]]);
    expect(titles(list, 'zzz')).toEqual([]);
  });
});
