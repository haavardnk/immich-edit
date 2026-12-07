import type { AssetFace } from '#lib/api/faces.ts';
import { describe, expect, it } from 'vitest';
import {
  everyoneCaption,
  everyoneName,
  faceAvatar,
  faceCrop,
  faceName,
  peoplePick,
  pickableFaces
} from './maskPeople';

function face(overrides: Partial<AssetFace> = {}): AssetFace {
  return {
    source_w: 1000,
    source_h: 1000,
    x: 0.4,
    y: 0.4,
    w: 0.2,
    h: 0.2,
    face_id: 'f1',
    person_id: 'p1',
    label: 'Hanne Kristiansen',
    named: true,
    hidden: false,
    ...overrides
  };
}

describe('peoplePick', () => {
  it('picks everyone without a person and a face with its person', () => {
    expect(peoplePick()).toEqual({ kind: 'people' });
    expect(peoplePick(face({ person_id: null, label: 'Person 3' }))).toEqual({
      kind: 'people',
      person: { face_id: 'f1', person_id: null, label: 'Person 3' }
    });
  });
});

describe('names', () => {
  it.each([
    { faces: 0, expected: 'Everyone' },
    { faces: 3, expected: 'Everyone 3 people in this photo' }
  ])('names everyone with its caption for $faces faces', ({ faces, expected }) => {
    expect(everyoneName(faces)).toBe(expected);
  });

  it.each([
    { label: 'Hanne Kristiansen', named: true, expected: 'Hanne Kristiansen' },
    { label: 'Person 2', named: true, expected: 'Person 2' },
    { label: 'Person 3', named: false, expected: 'Person 3 Not named in Immich' }
  ])('names $label with its visible caption', ({ label, named, expected }) => {
    expect(faceName(face({ label, named }))).toBe(expected);
  });
});

describe('pickableFaces', () => {
  it('leaves hidden people out', () => {
    const shown = face({ face_id: 'shown' });
    expect(pickableFaces([shown, face({ face_id: 'hidden', hidden: true })])).toEqual([shown]);
  });
});

describe('everyoneCaption', () => {
  it.each([
    { faces: 1, expected: '1 person in this photo' },
    { faces: 3, expected: '3 people in this photo' }
  ])('$faces', ({ faces, expected }) => {
    expect(everyoneCaption(faces)).toBe(expected);
  });
});

describe('faceCrop', () => {
  it('centres a square around the face with some margin', () => {
    expect(faceCrop(face())).toEqual({
      left: '-106.25%',
      top: '-106.25%',
      width: '312.5%',
      height: '312.5%'
    });
  });

  it('keeps the square inside the photo at an edge', () => {
    const crop = faceCrop(face({ x: 0, y: 0.9, w: 0.1, h: 0.1 }));
    expect(crop.left).toBe('0%');
    expect(crop.top).toBe('-525%');
  });

  it('caps a close-up face at the short edge so the avatar stays filled', () => {
    const crop = faceCrop(
      face({ source_w: 1000, source_h: 800, x: 0.05, y: 0.05, w: 0.9, h: 0.9 })
    );
    expect(crop).toEqual({ left: '-12.5%', top: '0%', width: '125%', height: '100%' });
  });

  it('keeps the square inside the photo at the far edge', () => {
    const crop = faceCrop(face({ x: 0.95, y: 0, w: 0.05, h: 0.05 }));
    expect(crop).toEqual({ left: '-1150%', top: '0%', width: '1250%', height: '1250%' });
  });

  it('keeps the square square on a wide photo', () => {
    const crop = faceCrop(face({ source_w: 2000, source_h: 1000, x: 0.45, w: 0.1, h: 0.2 }));
    expect(crop.width).toBe('625%');
    expect(crop.height).toBe('312.5%');
  });
});

describe('faceAvatar', () => {
  it('uses the Immich person thumbnail when the face has a person', () => {
    expect(faceAvatar('asset', face())).toEqual({ kind: 'person', src: '/api/people/p1/thumb' });
  });

  it('crops the face from the source preview otherwise', () => {
    const avatar = faceAvatar('0b52e964-0000-4000-8000-000000000001_2', face({ person_id: null }));
    expect(avatar).toMatchObject({
      kind: 'crop',
      src: '/api/assets/0b52e964-0000-4000-8000-000000000001/thumb?size=preview',
      width: '312.5%'
    });
  });
});
