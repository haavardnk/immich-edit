import type { FrameHdr } from '#lib/types/preview.ts';

const KIND = { gain_map: 'Gain map', pq: 'PQ', hlg: 'HLG' } as const;

function stops(value: number): string {
  return `+${value.toFixed(1)} stops`;
}

export function hdrRowText(hdr: FrameHdr | null): string | null {
  if (hdr?.source) return `${KIND[hdr.source.kind]} · ${stops(hdr.source.headroom_stops)}`;
  if (hdr?.enabled) return `On · ${stops(hdr.headroom_stops)}`;
  return null;
}
