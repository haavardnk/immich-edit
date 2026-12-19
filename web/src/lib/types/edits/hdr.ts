export interface HdrEdits {
  enabled?: boolean;
  headroom_stops?: number;
}

export type SourceHdrKind = 'gain_map' | 'pq' | 'hlg';

export interface SourceHdr {
  kind: SourceHdrKind;
  headroom_stops: number;
}

export interface ResolvedHdr {
  enabled: boolean;
  headroom_stops: number;
}

export const HDR_HEADROOM = { min: 1, max: 4, default: 2, step: 0.1 } as const;

const ROUNDING = 1e-4;

export const NEUTRAL_HDR: HdrEdits = {};

export function hdrIsDefault(e: HdrEdits): boolean {
  return e.enabled === undefined && e.headroom_stops === undefined;
}

export function clampHeadroom(stops: number): number {
  return Math.min(HDR_HEADROOM.max, Math.max(HDR_HEADROOM.min, stops));
}

export function defaultHeadroom(source: SourceHdr | null): number {
  if (!source || !Number.isFinite(source.headroom_stops)) return HDR_HEADROOM.default;
  const steps = Math.ceil(source.headroom_stops / HDR_HEADROOM.step - ROUNDING);
  return clampHeadroom(Math.round(steps) / 10);
}

export function resolveHdr(e: HdrEdits, source: SourceHdr | null): ResolvedHdr {
  return {
    enabled: e.enabled ?? source !== null,
    headroom_stops: e.headroom_stops ?? defaultHeadroom(source)
  };
}
