import { locationName, placeOf, placeText } from '#lib/geotag/placeLabel.ts';
import { exif } from '#lib/testing/assets.ts';
import { northOf, savedPlace } from '#lib/testing/places.ts';
import { describe, expect, it } from 'vitest';

const HYTTA = { lat: 60.6289, lon: 6.4153 };
const AT_HYTTA = northOf(HYTTA, 40);
const VOSS_PARTS = { city: 'Voss', state: 'Vestland', country: 'Norway' };

describe('placeOf', () => {
  it('names the city and lists the region under it', () => {
    expect(
      placeOf(
        exif({
          city: 'Bergen',
          state: 'Vestland',
          country: 'Norway',
          latitude: 60.39,
          longitude: 5.32
        })
      )
    ).toEqual({
      name: 'Bergen',
      saved: null,
      distance: null,
      region: 'Vestland, Norway',
      point: { lat: 60.39, lon: 5.32 },
      coordinates: '60.3900° N, 5.3200° E'
    });
  });

  it('falls back to the coordinates and has no point without them', () => {
    expect(placeOf(exif({ latitude: -33.8568, longitude: 151.2153 }))?.name).toBe(
      '33.8568° S, 151.2153° E'
    );
    expect(placeOf(exif({ country: 'Norway' }))).toEqual({
      name: 'Norway',
      saved: null,
      distance: null,
      region: null,
      point: null,
      coordinates: null
    });
    expect(placeOf(exif({ latitude: 95, longitude: 10 }))).toBeNull();
    expect(placeOf(exif({}))).toBeNull();
    expect(placeOf(null)).toBeNull();
  });

  it('names a photo inside a saved place after it and keeps the whole town as region', () => {
    const hytta = savedPlace('hytta', HYTTA, 100, 'Hytta');
    const place = placeOf(
      exif({ ...VOSS_PARTS, latitude: AT_HYTTA.lat, longitude: AT_HYTTA.lon }),
      [hytta]
    );
    expect(place).toMatchObject({
      name: 'Hytta',
      saved: hytta,
      distance: '40 m',
      region: 'Voss, Vestland, Norway'
    });
  });

  it('keeps the city name outside every saved radius', () => {
    const far = northOf(HYTTA, 500);
    const place = placeOf(exif({ ...VOSS_PARTS, latitude: far.lat, longitude: far.lon }), [
      savedPlace('hytta', HYTTA, 100, 'Hytta')
    ]);
    expect(place).toMatchObject({ name: 'Voss', saved: null, distance: null });
  });

  it('names a saved place for a photo Immich has not named yet', () => {
    const place = placeOf(exif({ latitude: AT_HYTTA.lat, longitude: AT_HYTTA.lon }), [
      savedPlace('hytta', HYTTA, 100, 'Hytta')
    ]);
    expect(place).toMatchObject({ name: 'Hytta', distance: '40 m', region: null });
  });
});

describe('placeText', () => {
  it('adds the distance after a saved name', () => {
    expect(placeText({ name: 'Hytta', distance: '40 m' })).toBe('Hytta · 40 m');
    expect(placeText({ name: 'Bergen', distance: null })).toBe('Bergen');
  });
});

describe('locationName', () => {
  const BERGEN = { lat: 60.39, lon: 5.32, place: { ...VOSS_PARTS, city: 'Bergen' } };

  it('names a location by its most specific place, else its coordinates', () => {
    expect(locationName(BERGEN)).toBe('Bergen');
    expect(
      locationName({ ...BERGEN, place: { city: null, state: 'Vestland', country: null } })
    ).toBe('Vestland');
    expect(locationName({ lat: -1, lon: -2, place: null })).toBe('1.0000° S, 2.0000° W');
  });

  it('names a location inside a saved place after it', () => {
    const at = { ...AT_HYTTA, place: VOSS_PARTS };
    expect(locationName(at, [savedPlace('hytta', HYTTA, 100, 'Hytta')])).toBe('Hytta · 40 m');
  });
});
