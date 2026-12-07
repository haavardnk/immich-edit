import type { MaskLayer } from '#lib/types/edits.ts';
import { defaultLinear, makeComponent } from '#lib/types/masks.ts';
import { describe, expect, it } from 'vitest';
import { shapeLabels, shapeSubtitle, type MaskNames } from './maskShapeText';

function names(classes: [string, string][] = [], parts: [string, string][] = []): MaskNames {
  return { classes: new Map(classes), parts: new Map(parts) };
}

describe('shapeSubtitle', () => {
  it('describes a gradient by its feather and a hidden shape as hidden', () => {
    const comp = makeComponent(defaultLinear());
    expect(shapeSubtitle(comp)).toBe('Feather 0.50');
    expect(shapeSubtitle({ ...comp, invert: true })).toBe('Feather 0.50 · Inverted');
    expect(shapeSubtitle({ ...comp, enabled: false })).toBe('Hidden');
  });

  it('describes an AI shape by its points, grow and feather', () => {
    const comp = {
      ...makeComponent({ kind: 'brush', raster_id: 'r' }),
      generated: {
        model_id: 'sam',
        kind: 'click',
        prob_raster_id: 'p',
        grow: 4,
        feather: 6,
        points: [{ x: 0.5, y: 0.5, positive: true }]
      }
    };
    expect(shapeSubtitle(comp)).toBe('AI · 1 point · Grow 4 · Feather 6');
  });
});

describe('shapeLabels', () => {
  it('names a generated shape by its kind and class', () => {
    const brush = makeComponent({ kind: 'brush', raster_id: 'r' });
    const scene = (maskClass?: string) => ({
      ...brush,
      generated: {
        model_id: 'seg',
        kind: 'semantic',
        prob_raster_id: 'p',
        grow: 0,
        feather: 0,
        ...(maskClass ? { class: maskClass } : {})
      }
    });
    const layer = {
      components: [scene('earth'), scene('earth'), scene('gone'), scene()]
    } as unknown as MaskLayer;
    expect(shapeLabels(layer, names([['earth', 'Ground']]))).toEqual([
      'Scene · Ground 1',
      'Scene · Ground 2',
      'Scene · gone',
      'Scene'
    ]);
  });

  it('names a people shape by its person and leaves everyone plain', () => {
    const brush = makeComponent({ kind: 'brush', raster_id: 'r' });
    const people = (label?: string) => ({
      ...brush,
      generated: {
        model_id: 'eomt',
        kind: 'people',
        prob_raster_id: 'p',
        grow: 0,
        feather: 0,
        ...(label ? { person: { face_id: label, person_id: null, label } } : {})
      }
    });
    const layer = {
      components: [people('Hanne Kristiansen'), people('Person 3'), people(), people('Person 3')]
    } as unknown as MaskLayer;
    expect(shapeLabels(layer, names())).toEqual([
      'People · Hanne Kristiansen',
      'People · Person 3 1',
      'People',
      'People · Person 3 2'
    ]);
  });

  it('names a part by the part, then the person it belongs to', () => {
    const brush = makeComponent({ kind: 'brush', raster_id: 'r' });
    const part = (maskClass: string, label?: string) => ({
      ...brush,
      generated: {
        model_id: 'sam3_parts',
        kind: 'parts',
        prob_raster_id: 'p',
        grow: 0,
        feather: 0,
        class: maskClass,
        ...(label ? { person: { face_id: label, person_id: null, label } } : {})
      }
    });
    const layer = {
      components: [part('lips', 'Hanne Kristiansen'), part('lips'), part('shoes')]
    } as unknown as MaskLayer;
    expect(
      shapeLabels(
        layer,
        names(
          [['lips', 'Scene lips']],
          [
            ['lips', 'Lips'],
            ['shoes', 'Shoes']
          ]
        )
      )
    ).toEqual(['Lips · Hanne Kristiansen', 'Lips', 'Shoes']);
  });
});
