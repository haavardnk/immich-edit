import { describe, expect, it } from 'vitest';
import {
  aiTools,
  PEOPLE_MODEL,
  quickTools,
  sceneGroupIcon,
  sceneGroupPreview
} from './maskToolCatalog';
import { mdiShapeOutline } from '@mdi/js';

describe('aiTools', () => {
  it('follows the picker order with Background, People and Box select beside their models', () => {
    const tools = aiTools(
      [
        { kind: 'click', installed: true },
        { kind: 'semantic', installed: true },
        { kind: 'depth', installed: false },
        { kind: 'sky', installed: true },
        { kind: 'subject', installed: true }
      ],
      { people: true, parts: false }
    );
    expect(tools.map((tool) => tool.label)).toEqual([
      'Subject',
      'Background',
      'People',
      'Sky',
      'Depth',
      'Scene',
      'Click to select',
      'Box select'
    ]);
    expect(tools.find((tool) => tool.id === 'depth')).toMatchObject({
      installed: false,
      hint: 'Needs a model download',
      name: 'Depth Needs a model download'
    });
    expect(tools.find((tool) => tool.id === 'sky')).toMatchObject({ hint: null, name: 'Sky' });
    expect(tools.find((tool) => tool.id === 'semantic')?.submenu).toBe('scene');
    expect(tools.find((tool) => tool.id === 'people')?.submenu).toBe('people');
  });

  it('hides the helpers of missing models', () => {
    expect(aiTools([{ kind: 'subject', installed: false }]).map((tool) => tool.id)).toEqual([
      'subject'
    ]);
  });

  it.each([
    {
      name: 'needs the Scene model when it is missing',
      installed: false,
      peopleMasks: false,
      expected: {
        installed: false,
        submenu: null,
        locked: null,
        name: 'People Needs a model download',
        pick: { kind: 'ai', mask: 'semantic', installed: false }
      }
    },
    {
      name: 'locks with the reason while the Scene model cannot separate people',
      installed: true,
      peopleMasks: false,
      expected: {
        installed: true,
        submenu: null,
        locked: PEOPLE_MODEL,
        name: 'People Needs EoMT Small',
        pick: { kind: 'locked' }
      }
    },
    {
      name: 'opens the people list on EoMT',
      installed: true,
      peopleMasks: true,
      expected: {
        installed: true,
        submenu: 'people',
        locked: null,
        name: 'People',
        pick: { kind: 'people' }
      }
    }
  ])('People $name', ({ installed, peopleMasks, expected }) => {
    const people = aiTools([{ kind: 'semantic', installed }], {
      people: peopleMasks,
      parts: false
    }).find((tool) => tool.id === 'people');
    expect(people).toMatchObject(expected);
  });

  it('leaves People out without a Scene model', () => {
    const ids = aiTools([{ kind: 'subject', installed: true }], { people: true, parts: false }).map(
      (tool) => tool.id
    );
    expect(ids).not.toContain('people');
  });

  it.each([
    { name: 'on SegFormer', kinds: [{ kind: 'semantic' as const, installed: true }] },
    { name: 'without a Scene model', kinds: [{ kind: 'subject' as const, installed: true }] }
  ])('opens People for parts $name', ({ kinds }) => {
    const people = aiTools(kinds, { people: false, parts: true }).find(
      (tool) => tool.id === 'people'
    );
    expect(people).toMatchObject({
      installed: true,
      submenu: 'people',
      locked: null,
      name: 'People',
      pick: { kind: 'people' }
    });
  });
});

describe('quickTools', () => {
  it('leads with installed AI tools and fills six slots with drawing tools', () => {
    const labels = (kinds: Parameters<typeof quickTools>[0]) =>
      quickTools(kinds).map((tool) => tool.label);
    expect(
      labels([
        { kind: 'sky', installed: true },
        { kind: 'subject', installed: true }
      ])
    ).toEqual(['Subject', 'Sky', 'Background', 'Brush', 'Linear', 'Radial']);
    expect(labels([{ kind: 'subject', installed: false }])).toEqual([
      'Brush',
      'Linear',
      'Radial',
      'Polygon',
      'Luminance',
      'Color'
    ]);
  });
});

describe('scene groups', () => {
  it('previews the classes a group offers', () => {
    const group = {
      id: 'plants',
      name: 'Plants',
      classes: [
        { id: 'tree', name: 'Trees', group: 'plants', available: true },
        { id: 'flower', name: 'Flowers', group: 'plants', available: true }
      ]
    };
    expect(sceneGroupPreview(group)).toBe('Trees, Flowers');
  });

  it('gives every server group an icon and falls back for unknown ones', () => {
    for (const id of ['landscape', 'plants', 'buildings', 'animals']) {
      expect(sceneGroupIcon(id)).not.toBe(mdiShapeOutline);
    }
    expect(sceneGroupIcon('ceiling')).toBe(mdiShapeOutline);
  });
});
