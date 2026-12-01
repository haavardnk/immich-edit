import { matchPlace } from '#lib/geotag/placeMatch.ts';
import { northOf, savedPlace } from '#lib/testing/places.ts';
import { describe, expect, it } from 'vitest';

const HYTTA = { lat: 60.6289, lon: 6.4153 };

describe('matchPlace', () => {
  it('matches a point inside the radius with its distance', () => {
    const hytta = savedPlace('Hytta', HYTTA);
    const match = matchPlace([hytta], northOf(HYTTA, 40));
    expect(match?.place).toBe(hytta);
    expect(match?.metres).toBeCloseTo(40, 0);
  });

  it('leaves a point just outside every radius unmatched', () => {
    expect(matchPlace([savedPlace('Hytta', HYTTA)], northOf(HYTTA, 101))).toBeNull();
    expect(matchPlace([], HYTTA)).toBeNull();
  });

  it('prefers the smallest containing radius over a nearer large centre', () => {
    const town = savedPlace('Voss', northOf(HYTTA, 30), 5000);
    const hytta = savedPlace('Hytta', HYTTA, 100);
    expect(matchPlace([town, hytta], northOf(HYTTA, 60))?.place).toBe(hytta);
  });

  it('takes the nearest centre between equal radii', () => {
    const south = savedPlace('South', HYTTA, 200);
    const north = savedPlace('North', northOf(HYTTA, 100), 200);
    expect(matchPlace([south, north], northOf(HYTTA, 70))?.place).toBe(north);
    expect(matchPlace([north, south], northOf(HYTTA, 30))?.place).toBe(south);
  });

  it('measures across longitude, not only latitude', () => {
    const hytta = savedPlace('Hytta', HYTTA, 100);
    expect(matchPlace([hytta], { lat: HYTTA.lat, lon: HYTTA.lon + 0.0015 })?.place).toBe(hytta);
    expect(matchPlace([hytta], { lat: HYTTA.lat, lon: HYTTA.lon + 0.003 })).toBeNull();
  });
});
