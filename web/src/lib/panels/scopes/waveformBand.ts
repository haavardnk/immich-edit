import { HDR_RANGE_BANDS, stopTicks } from '#lib/editor/hdrRange.ts';
import type { ScopeGrid } from '#lib/types/preview.ts';

export const SDR_LEVELS = 256;
const LEVEL_MARKS = [0, 25, 50, 75, 100];

export type Mark = { label: string; top: number };
export type Tint = { top: number; height: number; color: string };

export type WaveformLayout = {
  band: number;
  levels: Mark[];
  stops: Mark[];
  tints: Tint[];
};

export function waveformLayout(grid: ScopeGrid): WaveformLayout {
  const headroom = grid.headroomStops;
  const band = headroom > 0 && grid.height > SDR_LEVELS ? 100 * (1 - SDR_LEVELS / grid.height) : 0;
  const sdr = 100 - band;
  const stopTop = (stops: number) => band * (1 - stops / headroom);
  return {
    band,
    levels: LEVEL_MARKS.map((level) => ({
      label: String(level),
      top: band + sdr * (1 - level / 100)
    })),
    stops: band ? stopTicks(headroom).map((s) => ({ label: `+${s}`, top: stopTop(s) })) : [],
    tints: band
      ? Array.from({ length: Math.ceil(headroom) }, (_, i) => ({
          top: stopTop(Math.min(i + 1, headroom)),
          height: (band * Math.min(1, headroom - i)) / headroom,
          color: HDR_RANGE_BANDS[Math.min(i, HDR_RANGE_BANDS.length - 1)] ?? HDR_RANGE_BANDS[0]
        }))
      : []
  };
}
