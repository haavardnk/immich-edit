import { describe, it, expect } from 'vitest';
import {
  defaultBrush,
  generatedLabel,
  groupParts,
  kindLabel,
  makeGeneratedLayer,
  makeLayer,
  manualKind,
  numberRepeats,
  paintsWithBrush,
  visibleSceneGroups
} from './masks';
import type { MaskKind } from '#lib/api/masks.ts';
import type { ManualTool } from './masks';

const GROUPS = [
  { id: 'landscape', name: 'Landscape' },
  { id: 'plants', name: 'Plants' },
  { id: 'animals', name: 'Animals & vehicles' }
];

const CLASSES = [
  { id: 'sky', name: 'Sky', group: 'landscape', available: true },
  { id: 'water', name: 'Water', group: 'landscape', available: true },
  { id: 'person', name: 'People', group: null, available: true },
  { id: 'animals', name: 'Animals', group: 'animals', available: true }
];

describe('visibleSceneGroups', () => {
  it.each([
    {
      kinds: ['sky'],
      expected: { landscape: ['water'], animals: ['animals'] }
    },
    {
      kinds: ['semantic'],
      expected: { landscape: ['sky', 'water'], animals: ['animals'] }
    }
  ])('hides $kinds duplicates and classes without a group', ({ kinds, expected }) => {
    const available = kinds.map((kind) => ({ kind: kind as MaskKind }));
    const groups = visibleSceneGroups(GROUPS, CLASSES, available);
    expect(Object.fromEntries(groups.map((g) => [g.id, g.classes.map((c) => c.id)]))).toEqual(
      expected
    );
  });

  it('hides classes the active Scene model cannot find', () => {
    const groups = visibleSceneGroups(
      GROUPS,
      [
        { id: 'water', name: 'Water', group: 'landscape', available: true },
        { id: 'snow', name: 'Snow', group: 'landscape', available: false },
        { id: 'tree', name: 'Trees', group: 'plants', available: false }
      ],
      []
    );
    expect(groups.map((g) => [g.id, g.classes.map((c) => c.id)])).toEqual([
      ['landscape', ['water']]
    ]);
  });

  it('keeps the group order and drops a group whose classes all hide', () => {
    const groups = visibleSceneGroups(
      GROUPS,
      [
        { id: 'sky', name: 'Sky', group: 'landscape', available: true },
        { id: 'tree', name: 'Trees', group: 'plants', available: true }
      ],
      [{ kind: 'sky' }]
    );
    expect(groups.map((g) => g.name)).toEqual(['Plants']);
  });
});

describe('groupParts', () => {
  it('lists parts under their groups in catalog order and drops empty groups', () => {
    const groups = groupParts(
      [
        { id: 'face', name: 'Face' },
        { id: 'body', name: 'Body' },
        { id: 'clothing', name: 'Clothing' }
      ],
      [
        { id: 'shoes', name: 'Shoes', group: 'clothing' },
        { id: 'lips', name: 'Lips', group: 'face' },
        { id: 'eyes', name: 'Eyes', group: 'face' },
        { id: 'tail', name: 'Tail', group: 'animal' }
      ]
    );
    expect(groups.map((g) => [g.name, g.parts.map((p) => p.name)])).toEqual([
      ['Face', ['Lips', 'Eyes']],
      ['Clothing', ['Shoes']]
    ]);
  });
});

describe('numberRepeats', () => {
  it.each([
    { labels: ['Brush', 'Sky', 'Brush'], expected: ['Brush 1', 'Sky', 'Brush 2'] },
    { labels: ['Brush', 'Sky'], expected: ['Brush', 'Sky'] },
    { labels: [], expected: [] }
  ])('numbers only repeated labels', ({ labels, expected }) => {
    expect(numberRepeats(labels)).toEqual(expected);
  });
});

describe('manualKind', () => {
  it.each([
    { tool: 'linear', expected: 'linear' },
    { tool: 'radial', expected: 'radial' },
    { tool: 'luma_range', expected: 'luma_range' },
    { tool: 'color_range', expected: 'color_range' },
    { tool: 'brush', expected: null },
    { tool: 'polygon', expected: null }
  ])('maps $tool to a default shape', ({ tool, expected }) => {
    expect(manualKind(tool as ManualTool)?.kind ?? null).toBe(expected);
  });
});

describe('labels', () => {
  it.each([
    { kind: 'linear', expected: 'Linear gradient' },
    { kind: 'brush', expected: 'Brush' },
    { kind: 'color_range', expected: 'Color range' }
  ])('names the $kind shape', ({ kind, expected }) => {
    expect(kindLabel(manualKind(kind as ManualTool) ?? { kind: 'brush', raster_id: '' })).toBe(
      expected
    );
  });

  it.each([
    { kind: 'semantic', expected: 'Scene' },
    { kind: 'people', expected: 'People' },
    { kind: 'parts', expected: 'Face and body' },
    { kind: 'sky', expected: 'Sky' },
    { kind: 'unknown', expected: 'unknown' }
  ])('names the $kind model', ({ kind, expected }) => {
    expect(generatedLabel(kind)).toBe(expected);
  });
});

describe('paintsWithBrush', () => {
  it('paints only on hand-drawn brush shapes', () => {
    const [brush] = makeLayer('Brush', defaultBrush('r1')).components;
    const [linear] = makeLayer('Linear').components;
    const [subject] = makeGeneratedLayer('Subject', 'r2', {
      model_id: 'ormbg',
      kind: 'subject',
      prob_raster_id: 'p2',
      grow: 0,
      feather: 0
    }).components;
    expect([brush, linear, subject].map((c) => (c ? paintsWithBrush(c) : null))).toEqual([
      true,
      false,
      false
    ]);
  });
});
