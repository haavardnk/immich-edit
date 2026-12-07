import type { AssetFace } from '#lib/api/faces.ts';
import { describe, expect, it } from 'vitest';
import { partPick, scopeLabel, silhouetteCaption } from './maskParts';

function face(label: string, named: boolean): AssetFace {
  return {
    source_w: 100,
    source_h: 100,
    x: 0.4,
    y: 0.4,
    w: 0.2,
    h: 0.2,
    face_id: `face-${label}`,
    person_id: named ? `person-${label}` : null,
    label,
    named,
    hidden: false
  };
}

describe('mask parts', () => {
  it('picks a part for one person, or for everyone without a face', () => {
    expect(partPick('lips', face('Hanne Kristiansen', true))).toEqual({
      kind: 'parts',
      part: 'lips',
      person: {
        face_id: 'face-Hanne Kristiansen',
        person_id: 'person-Hanne Kristiansen',
        label: 'Hanne Kristiansen'
      }
    });
    expect(partPick('shoes', null)).toEqual({ kind: 'parts', part: 'shoes' });
  });

  it.each([
    [face('Hanne Kristiansen', true), 'Hanne Kristiansen', "Hanne's silhouette"],
    [face('Person 3', false), 'Person 3', "Person 3's silhouette"],
    [null, 'Everyone', 'Every person in this photo']
  ])('labels the scope of %o', (scope, label, caption) => {
    expect(scopeLabel(scope)).toBe(label);
    expect(silhouetteCaption(scope)).toBe(caption);
  });
});
