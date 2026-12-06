import { describe, expect, it } from 'vitest';
import { aiTools, quickTools, sceneGroupIcon, sceneGroupPreview } from './maskToolCatalog';
import { mdiShapeOutline } from '@mdi/js';

describe('aiTools', () => {
  it('follows the picker order with Background and Box select beside their models', () => {
    const tools = aiTools([
      { kind: 'click', installed: true },
      { kind: 'semantic', installed: true },
      { kind: 'depth', installed: false },
      { kind: 'sky', installed: true },
      { kind: 'subject', installed: true }
    ]);
    expect(tools.map((tool) => tool.label)).toEqual([
      'Subject',
      'Background',
      'Sky',
      'Depth',
      'Scene',
      'Click to select',
      'Box select'
    ]);
    expect(tools.find((tool) => tool.id === 'depth')?.installed).toBe(false);
    expect(tools.find((tool) => tool.id === 'semantic')?.scene).toBe(true);
  });

  it('hides the helpers of missing models', () => {
    expect(aiTools([{ kind: 'subject', installed: false }]).map((tool) => tool.id)).toEqual([
      'subject'
    ]);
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
    for (const id of ['landscape', 'plants', 'buildings', 'people']) {
      expect(sceneGroupIcon(id)).not.toBe(mdiShapeOutline);
    }
    expect(sceneGroupIcon('ceiling')).toBe(mdiShapeOutline);
  });
});
