import { describe, expect, it } from 'vitest';
import type { ScopeGrid } from '#lib/types/preview.ts';
import { SDR_LEVELS, waveformLayout } from './waveformBand';

function grid(height: number, headroomStops: number): ScopeGrid {
  return {
    kind: 'waveform',
    width: 4,
    height,
    channels: 1,
    maxCount: 1,
    headroomStops,
    data: new Uint8Array(4 * height)
  };
}

describe('waveformLayout', () => {
  it('keeps the levels over the full height without a band', () => {
    const layout = waveformLayout(grid(SDR_LEVELS, 0));
    expect(layout.band).toBe(0);
    expect(layout.levels.map((m) => m.top)).toEqual([100, 75, 50, 25, 0]);
    expect(layout.stops).toEqual([]);
    expect(layout.tints).toEqual([]);
  });

  it('puts one row per stop above 100 and keeps 0 to 100 below it', () => {
    const layout = waveformLayout(grid(SDR_LEVELS + 100, 2));
    expect(layout.band).toBeCloseTo(28.09, 2);
    expect(layout.levels.at(-1)?.top).toBeCloseTo(layout.band, 6);
    expect(layout.levels[0]?.top).toBe(100);
    expect(layout.stops.map((m) => m.label)).toEqual(['+1', '+2']);
    expect(layout.stops[0]?.top).toBeCloseTo(layout.band / 2, 6);
    expect(layout.stops[1]?.top).toBeCloseTo(0, 6);
    expect(layout.tints.map((t) => t.height)).toEqual([layout.band / 2, layout.band / 2]);
  });

  it('gives a fractional limit a thinner last row', () => {
    const layout = waveformLayout(grid(SDR_LEVELS + 100, 2.5));
    expect(layout.stops.map((m) => m.label)).toEqual(['+1', '+2']);
    const [first, , last] = layout.tints;
    expect(layout.tints).toHaveLength(3);
    expect(last?.top).toBeCloseTo(0, 6);
    expect((last?.height ?? 0) / (first?.height ?? 1)).toBeCloseTo(0.5, 6);
  });
});
