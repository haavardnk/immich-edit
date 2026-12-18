import type { SourceHdr } from '#lib/types/edits.ts';

export interface PreviewMeta {
  asset_id: string;
  width: number;
  height: number;
  source_w: number;
  source_h: number;
  renderer: string;
  is_raw: boolean;
  source_hdr?: SourceHdr | null;
  histogram: Histogram;
  linear_histogram?: Histogram;
  hdr_histogram?: HdrHistogram;
  has_scopes: boolean;
}

export interface FrameHdr {
  source: SourceHdr | null;
  enabled: boolean;
  headroom_stops: number;
  frame: boolean;
}

export type ScopeKind = 'waveform' | 'parade' | 'vectorscope';

export interface ScopeGrid {
  kind: ScopeKind;
  width: number;
  height: number;
  channels: number;
  maxCount: number;
  headroomStops: number;
  data: Uint8Array;
}

export interface HdrHistogram {
  bins: number[];
  headroom_stops: number;
}

export interface Histogram {
  r: number[];
  g: number[];
  b: number[];
  l: number[];
}
