import type { ColorSpaceOpt, PreviewSpace } from '#lib/api/export.ts';
import type { PreviewMode, Roi } from '#lib/api/preview.ts';
import type { Edits, SourceHdr } from '#lib/types/edits.ts';
import type { ScopeGrid } from '#lib/types/preview.ts';

export interface RenderView {
  max_edge: number;
  output_color_space?: PreviewSpace;
  proof_color_space?: ColorSpaceOpt | null;
  preview_mode?: PreviewMode;
  gamut_warn?: boolean;
  clip_warn?: boolean;
  histogram?: boolean;
  scopes?: boolean;
  hdr?: boolean;
  hdr_range?: boolean;
  roi?: Roi;
  tile?: boolean;
}

export interface SourceInfo {
  width: number;
  height: number;
  frame_width: number;
  frame_height: number;
  is_raw: boolean;
  model: string;
  source_hdr: SourceHdr | null;
  context: boolean;
}

export interface GpuLimits {
  max_texture_dimension_2d: number;
  max_buffer_size: number;
}

export interface Started {
  adapter: string;
  limits: GpuLimits;
}

export interface TickSample {
  ms: number;
  pixels: number;
}

export interface RenderInputs {
  sensor_key: string;
  window_key: string;
  context_key: string;
  rasters: string[];
  lut: string | null;
}

export interface HistogramBins {
  r: Uint32Array;
  g: Uint32Array;
  b: Uint32Array;
  l: Uint32Array;
}

export interface StageTiming {
  stage: string;
  wall_ms: number;
  gpu_ms?: number;
}

export interface HdrHistogramBins {
  bins: Uint32Array;
  headroom_stops: number;
}

export interface RenderedFrame {
  bitmap?: ImageBitmap;
  jpeg?: Blob;
  width: number;
  height: number;
  source_w: number;
  source_h: number;
  histogram?: HistogramBins;
  linear_histogram?: HistogramBins;
  hdr_histogram?: HdrHistogramBins;
  scopes?: { waveform: ScopeGrid; parade: ScopeGrid; vectorscope: ScopeGrid };
  timings: StageTiming[];
}

export type Call =
  | { op: 'init' }
  | { op: 'inputs'; edits: Edits; maxEdge: number }
  | { op: 'setSource'; bytes: ArrayBuffer }
  | { op: 'setTile'; bytes: ArrayBuffer }
  | { op: 'dropTile' }
  | { op: 'setRaster'; id: string; width: number; height: number; bytes: ArrayBuffer }
  | { op: 'dropRaster'; id: string }
  | { op: 'setLut'; id: string; bytes: ArrayBuffer }
  | { op: 'dropLut'; id: string }
  | { op: 'setDcp'; bytes: ArrayBuffer | null }
  | { op: 'render'; edits: Edits; view: RenderView }
  | { op: 'benchmark'; edge: number };

export interface Request {
  id: number;
  call: Call;
}

export type Reply =
  { id: number; ok: true; value: unknown } | { id: number; ok: false; error: string };
