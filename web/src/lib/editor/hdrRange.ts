import type { HdrHistogram } from '#lib/types/preview.ts';

export const HDR_RANGE_BANDS = [
  'rgb(240 190 70)',
  'rgb(236 120 50)',
  'rgb(214 66 120)',
  'rgb(140 80 220)'
] as const;
export const HDR_RANGE_LIMIT = 'rgb(70 210 230)';
export const HDR_RANGE_SDR = 'rgb(128 128 128)';
export const LIMIT_MARGIN_STOPS = 0.1;
export const SDR_SHARE = 0.72;
const AT_LIMIT_SHARE = 0.001;

export type LegendEntry = { label: string; color: string };

export function rangeLegend(headroomStops: number): LegendEntry[] {
  const bands = Math.min(
    HDR_RANGE_BANDS.length,
    Math.max(0, Math.ceil(headroomStops - LIMIT_MARGIN_STOPS))
  );
  return [
    { label: 'SDR', color: HDR_RANGE_SDR },
    ...HDR_RANGE_BANDS.slice(0, bands).map((color, i) => ({ label: `+${i}–${i + 1}`, color })),
    { label: 'Limit', color: HDR_RANGE_LIMIT }
  ];
}

export function reachesLimit(hist: HdrHistogram, pixels: number): boolean {
  if (pixels <= 0) return false;
  const bins = hist.bins.length;
  const tail = Math.max(1, Math.ceil((LIMIT_MARGIN_STOPS / hist.headroom_stops) * bins));
  const atLimit = hist.bins.slice(bins - tail).reduce((sum, n) => sum + n, 0);
  return atLimit / pixels > AT_LIMIT_SHARE;
}

export function stopTicks(headroomStops: number): number[] {
  return Array.from({ length: Math.floor(headroomStops) }, (_, i) => i + 1);
}
