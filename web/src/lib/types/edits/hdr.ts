export interface HdrEdits {
  enabled: boolean;
  headroom_stops: number;
}

export const HDR_HEADROOM = { min: 1, max: 4, default: 2 } as const;

export const NEUTRAL_HDR: HdrEdits = { enabled: false, headroom_stops: HDR_HEADROOM.default };

export function hdrIsDefault(e: HdrEdits): boolean {
  return !e.enabled && e.headroom_stops === NEUTRAL_HDR.headroom_stops;
}
