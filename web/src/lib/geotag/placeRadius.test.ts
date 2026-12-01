import {
  decadeFrom,
  DEFAULT_RADIUS_METRES,
  RADIUS_STEPS,
  radiusAt,
  radiusIndex,
  radiusText
} from '#lib/geotag/placeRadius.ts';
import { describe, expect, it } from 'vitest';

describe('radius steps', () => {
  it('snaps a radius to the nearest round step on the log scale', () => {
    expect(radiusAt(radiusIndex(DEFAULT_RADIUS_METRES))).toBe(100);
    expect(radiusAt(radiusIndex(240))).toBe(250);
    expect(radiusAt(radiusIndex(1))).toBe(10);
    expect(radiusAt(radiusIndex(50_000))).toBe(10_000);
  });

  it('clamps an index to the scale', () => {
    expect(radiusAt(-3)).toBe(10);
    expect(radiusAt(RADIUS_STEPS.length + 4)).toBe(10_000);
  });

  it('jumps a decade up or down and stops at the ends', () => {
    expect(radiusAt(decadeFrom(radiusIndex(100), 1))).toBe(1000);
    expect(radiusAt(decadeFrom(radiusIndex(250), -1))).toBe(30);
    expect(radiusAt(decadeFrom(radiusIndex(5000), 1))).toBe(10_000);
    expect(radiusAt(decadeFrom(radiusIndex(15), -1))).toBe(10);
  });

  it('reads metres below a kilometre and kilometres above', () => {
    expect(radiusText(75)).toBe('75 m');
    expect(radiusText(1000)).toBe('1 km');
    expect(radiusText(1500)).toBe('1.5 km');
    expect(radiusText(10_000)).toBe('10 km');
  });
});
