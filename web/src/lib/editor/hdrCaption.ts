import type { SourceHdr } from '#lib/types/edits.ts';

const SIGNAL = { pq: 'PQ', hlg: 'HLG' } as const;

export function fileHdrCaption(source: SourceHdr | null, enabled: boolean): string | null {
  if (!source) return null;
  if (source.kind !== 'gain_map') {
    return `This file is ${SIGNAL[source.kind]} HDR with no SDR version, so its SDR uses the Camera Profile tone curve.`;
  }
  if (!enabled) return "This photo is HDR. Off, it shows and exports the file's SDR version.";
  return `This photo is HDR. The file reaches +${source.headroom_stops.toFixed(1)} stops.`;
}
