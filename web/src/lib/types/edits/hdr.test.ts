import { describe, expect, it } from 'vitest';
import { defaultHeadroom, resolveHdr } from './hdr';

const file = (headroom_stops: number) => ({ kind: 'gain_map' as const, headroom_stops });

describe('resolveHdr', () => {
  it('turns HDR on for an HDR file and off for an SDR one until the edit says otherwise', () => {
    expect(resolveHdr({}, file(2.6))).toEqual({ enabled: true, headroom_stops: 2.6 });
    expect(resolveHdr({}, null)).toEqual({ enabled: false, headroom_stops: 2 });
    expect(resolveHdr({ enabled: false }, file(2.6)).enabled).toBe(false);
    expect(resolveHdr({ enabled: true, headroom_stops: 3.5 }, null)).toEqual({
      enabled: true,
      headroom_stops: 3.5
    });
  });

  it.each([
    [2.57, 2.6],
    [2.6, 2.6],
    [2.60001, 2.6],
    [1.31, 1.4],
    [0.4, 1],
    [6, 4],
    [Number.NaN, 2]
  ])('rounds a %f stop file up to a %f limit on the slider', (stops, limit) => {
    expect(defaultHeadroom(file(stops))).toBe(limit);
  });
});
