import { getJson, postForBlob, request, url, type PreviewBlob } from './client';
import { frameHdrOf } from './frameHdr';
import { hdrDisplay } from '#lib/device/hdrDisplay.svelte.ts';
import { editedThumbs } from '#lib/stores/editedThumbs.svelte.ts';
import type { Edits } from '#lib/types/edits.ts';
import type { FrameHdr, PreviewMeta, ScopeGrid, ScopeKind } from '#lib/types/preview.ts';
import type { ColorSpaceOpt, PreviewSpace } from './export';

export type PreviewMode =
  | 'none'
  | 'sharpen_mask'
  | 'sharpen_radius'
  | 'sharpen_detail'
  | { mask_weight: { layer_id: string } };

export interface ProofOptions {
  colorSpace: PreviewSpace;
  proofSpace: ColorSpaceOpt | null;
  gamutWarn: boolean;
  clipWarn: boolean;
  hdr: boolean;
  hdrRange: boolean;
}

export type RenderLane =
  'base' | 'original' | 'reference' | 'weight' | 'mask_thumb' | 'roi' | 'geometry' | 'viewer';

export type Roi = [number, number, number, number];

export const MIN_RENDER_EDGE = 64;

export function renderEdge(maxEdge: number): number {
  return Math.max(MIN_RENDER_EDGE, Math.round(maxEdge));
}

export function maskWeightPreview(layerId: string): PreviewMode {
  return { mask_weight: { layer_id: layerId } };
}

export function previewModeIsNone(m: PreviewMode): boolean {
  return m === 'none';
}

export function persistedPreviewUrl(
  assetId: string,
  max: number,
  clipWarn = false,
  hdr = hdrDisplay.shows
): string {
  const asked = url`/api/assets/${assetId}/preview?max=${max}&clip=${clipWarn}`;
  const base = hdr ? `${asked}&hdr=true` : asked;
  const hash = editedThumbs.getHash(assetId);
  return hash ? base + url`&v=${hash}&r=${editedThumbs.getRevision(assetId)}` : base;
}

export async function livePreview(
  assetId: string,
  edits: Edits,
  maxEdge: number,
  previewMode: PreviewMode,
  proof?: ProofOptions,
  signal?: AbortSignal,
  lane: RenderLane = 'base',
  roi?: Roi,
  scopes = false
): Promise<PreviewBlob> {
  return postForBlob(
    url`/api/assets/${assetId}/preview`,
    {
      max_edge: renderEdge(maxEdge),
      edits,
      preview_mode: previewMode,
      output_color_space: proof?.colorSpace ?? 'srgb',
      proof_color_space: proof?.proofSpace ?? null,
      gamut_warn: proof?.gamutWarn ?? false,
      clip_warn: proof?.clipWarn ?? false,
      lane,
      roi: roi ?? null,
      scopes,
      hdr: proof?.hdr ?? false,
      hdr_range: proof?.hdrRange ?? false
    },
    signal
  );
}

export async function getFrameHdr(assetId: string, src: string): Promise<FrameHdr | null> {
  const asked = new URL(src, 'http://render.invalid').searchParams;
  const hdr = asked.get('hdr') === 'true';
  const clip = asked.get('clip') === 'true';
  const facts = await getJson<unknown>(
    url`/api/assets/${assetId}/preview/hdr?hdr=${hdr}&clip=${clip}`,
    undefined,
    { silent: true }
  );
  return frameHdrOf(facts);
}

export function getPreviewMeta(assetId: string, metaId: string): Promise<PreviewMeta> {
  return getJson(url`/api/assets/${assetId}/preview/meta/${metaId}`);
}

const SCOPE_MAGIC = 0x504f4353;
const SCOPE_HEADER_LEN = 20;

export async function getPreviewScope(
  assetId: string,
  metaId: string,
  kind: ScopeKind,
  signal?: AbortSignal
): Promise<ScopeGrid> {
  const resp = await request(
    url`/api/assets/${assetId}/preview/meta/${metaId}/scope/${kind}`,
    { signal },
    { silent: true }
  );
  const buffer = await resp.arrayBuffer();
  if (buffer.byteLength < SCOPE_HEADER_LEN) throw new Error('scope payload truncated');
  const header = new DataView(buffer, 0, SCOPE_HEADER_LEN);
  if (header.getUint32(0, true) !== SCOPE_MAGIC) throw new Error('scope payload malformed');
  const width = header.getUint16(8, true);
  const height = header.getUint16(10, true);
  const channels = header.getUint8(6);
  const data = new Uint8Array(buffer, SCOPE_HEADER_LEN);
  if (data.length !== width * height * channels) throw new Error('scope payload size mismatch');
  return {
    kind,
    width,
    height,
    channels,
    maxCount: header.getUint32(12, true),
    headroomStops: header.getFloat32(16, true),
    data
  };
}
