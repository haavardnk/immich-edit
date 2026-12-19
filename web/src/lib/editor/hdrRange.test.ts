import { describe, expect, it } from 'vitest';
import {
  HDR_RANGE_BANDS,
  HDR_RANGE_LIMIT,
  rangeLegend,
  reachesLimit,
  stopTicks
} from './hdrRange.ts';

describe('rangeLegend', () => {
  it('lists only the stops a limit leaves room for', () => {
    expect(rangeLegend(2).map((e) => e.label)).toEqual(['SDR', '+0–1', '+1–2', 'Limit']);
    expect(rangeLegend(2.5).map((e) => e.label)).toEqual(['SDR', '+0–1', '+1–2', '+2–3', 'Limit']);
    expect(rangeLegend(4).map((e) => e.color)).toEqual([
      'rgb(128 128 128)',
      ...HDR_RANGE_BANDS,
      HDR_RANGE_LIMIT
    ]);
    expect(rangeLegend(1).map((e) => e.label)).toEqual(['SDR', '+0–1', 'Limit']);
  });
});

describe('reachesLimit', () => {
  const bins = (tail: number): number[] => [500, ...Array<number>(62).fill(0), tail];

  it('flags pixels within a tenth of a stop of the limit above a thousandth', () => {
    expect(reachesLimit({ bins: bins(11), headroom_stops: 2 }, 10_000)).toBe(true);
    expect(reachesLimit({ bins: bins(9), headroom_stops: 2 }, 10_000)).toBe(false);
    expect(reachesLimit({ bins: bins(11), headroom_stops: 2 }, 0)).toBe(false);
  });
});

describe('stopTicks', () => {
  it('marks each whole stop up to the limit', () => {
    expect(stopTicks(2)).toEqual([1, 2]);
    expect(stopTicks(2.5)).toEqual([1, 2]);
    expect(stopTicks(4)).toEqual([1, 2, 3, 4]);
  });
});
