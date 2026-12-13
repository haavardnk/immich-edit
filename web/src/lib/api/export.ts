import { request, sendJson, url } from '#lib/api/client.ts';
import type { ExportResize } from '#lib/panels/export/resize.ts';
import { isPrintMedia, type ExportSharpen } from '#lib/panels/export/sharpen.ts';
import type { ExportWatermark } from '#lib/panels/export/watermark.ts';
import type { Edits } from '#lib/types/edits.ts';
import { isIdentity } from '#lib/types/edits.ts';
import { v4 as uuidv4 } from 'uuid';

export type ExportFormat = 'jpeg' | 'png' | 'webp' | 'avif' | 'heic' | 'tiff' | 'jxl';
export type BitDepthOpt = '8' | '16';
export type PngCompressionOpt = 'fast' | 'default' | 'best';
export type TiffCompressionOpt = 'none' | 'lzw' | 'deflate';
export type PreviewSpace = 'srgb' | 'displayp3';
export type ColorSpaceOpt = PreviewSpace | 'adobergb' | 'prophoto';
export type ExportMetadata = 'all' | 'no-location' | 'none';

export interface ExportOptions {
  format: ExportFormat;
  quality: number;
  metadata: ExportMetadata;
  bitDepth: BitDepthOpt;
  pngCompression: PngCompressionOpt;
  tiffCompression: TiffCompressionOpt;
  lossless: boolean;
  colorSpace: ColorSpaceOpt;
  hdr: boolean;
  filenameTemplate: string;
  resize: ExportResize | null;
  sharpen: ExportSharpen | null;
  watermark: ExportWatermark | null;
}

export const EXTENSION_BY_FORMAT: Record<ExportFormat, string> = {
  jpeg: 'jpg',
  png: 'png',
  webp: 'webp',
  avif: 'avif',
  heic: 'heic',
  tiff: 'tif',
  jxl: 'jxl'
};

interface ResizeParams {
  resize_mode?: ExportResize['mode'];
  resize_width?: number;
  resize_height?: number;
  resize_megapixels?: number;
  resize_percent?: number;
  resize_enlarge?: boolean;
}

function resizeParams(resize: ExportResize | null): ResizeParams {
  if (!resize) return {};
  if (resize.mode === 'percent') return { resize_mode: 'percent', resize_percent: resize.percent };
  if (resize.mode === 'megapixels') {
    return {
      resize_mode: 'megapixels',
      resize_megapixels: resize.megapixels,
      resize_enlarge: resize.enlarge
    };
  }
  return {
    resize_mode: 'dimensions',
    ...(resize.width === null ? {} : { resize_width: resize.width }),
    ...(resize.height === null ? {} : { resize_height: resize.height }),
    resize_enlarge: resize.enlarge
  };
}

interface SharpenParams {
  output_sharpen_media?: ExportSharpen['media'];
  output_sharpen_amount?: ExportSharpen['amount'];
  output_sharpen_ppi?: number;
}

function sharpenParams(sharpen: ExportSharpen | null): SharpenParams {
  if (!sharpen) return {};
  const params: SharpenParams = {
    output_sharpen_media: sharpen.media,
    output_sharpen_amount: sharpen.amount
  };
  if (isPrintMedia(sharpen.media)) params.output_sharpen_ppi = sharpen.ppi;
  return params;
}

export type FinishParams = ResizeParams & SharpenParams & WatermarkParams;

interface WatermarkParams {
  watermark_id?: string;
  watermark_size?: number;
  watermark_opacity?: number;
  watermark_anchor?: ExportWatermark['anchor'];
  watermark_inset?: number;
}

function watermarkParams(watermark: ExportWatermark | null): WatermarkParams {
  if (!watermark) return {};
  return {
    watermark_id: watermark.id,
    watermark_size: watermark.size / 100,
    watermark_opacity: watermark.opacity / 100,
    watermark_anchor: watermark.anchor,
    watermark_inset: watermark.inset / 100
  };
}

export function finishParams(opts: ExportOptions): FinishParams {
  return {
    ...resizeParams(opts.resize),
    ...sharpenParams(opts.sharpen),
    ...watermarkParams(opts.watermark)
  };
}

function paramsObject(opts: ExportOptions): Record<string, string> {
  return {
    format: opts.format,
    quality: String(opts.quality),
    metadata: opts.metadata,
    bit_depth: opts.bitDepth,
    png_compression: opts.pngCompression,
    tiff_compression: opts.tiffCompression,
    lossless: String(opts.lossless),
    color_space: opts.colorSpace,
    hdr: String(opts.hdr),
    filename_template: opts.filenameTemplate,
    ...Object.fromEntries(
      Object.entries(finishParams(opts)).map(([key, value]) => [key, String(value)])
    )
  };
}

function queryString(opts: ExportOptions): string {
  return '?' + new URLSearchParams(paramsObject(opts)).toString();
}

export function exportUrlPersisted(assetId: string, opts: ExportOptions): string {
  return url`/api/assets/${assetId}/export` + queryString(opts);
}

export interface ExportDownload {
  blob: Blob;
  filename: string | null;
  warnings: string[];
}

export function headerWarnings(header: string | null): string[] {
  if (!header) return [];
  try {
    const parsed: unknown = JSON.parse(header);
    return Array.isArray(parsed) ? parsed.filter((w): w is string => typeof w === 'string') : [];
  } catch {
    return [];
  }
}

export function dispositionFilename(header: string | null): string | null {
  if (!header) return null;
  const encoded = /filename\*=UTF-8''([^;]+)/i.exec(header)?.[1];
  if (encoded) {
    try {
      return decodeURIComponent(encoded.trim());
    } catch {
      return null;
    }
  }
  return /filename="([^"]*)"/i.exec(header)?.[1] ?? null;
}

export function downloadName(
  assetId: string,
  download: ExportDownload,
  format: ExportFormat
): string {
  return download.filename ?? `${assetId}.${EXTENSION_BY_FORMAT[format]}`;
}

async function readDownload(resp: Response): Promise<ExportDownload> {
  return {
    blob: await resp.blob(),
    filename: dispositionFilename(resp.headers.get('content-disposition')),
    warnings: headerWarnings(resp.headers.get('x-export-warnings'))
  };
}

export async function downloadStoredExport(
  assetId: string,
  opts: ExportOptions
): Promise<ExportDownload> {
  return readDownload(await request(exportUrlPersisted(assetId, opts)));
}

export async function downloadExport(
  assetId: string,
  edits: Edits,
  opts: ExportOptions
): Promise<ExportDownload> {
  if (isIdentity(edits)) return downloadStoredExport(assetId, opts);
  const resp = await request(url`/api/assets/${assetId}/export`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({
      edits,
      format: opts.format,
      quality: opts.quality,
      metadata: opts.metadata,
      bit_depth: opts.bitDepth,
      png_compression: opts.pngCompression,
      tiff_compression: opts.tiffCompression,
      lossless: opts.lossless,
      color_space: opts.colorSpace,
      hdr: opts.hdr,
      filename_template: opts.filenameTemplate,
      ...finishParams(opts)
    })
  });
  return readDownload(resp);
}

export type StackPrimary = 'edited' | 'original';
export type OnConflict = 'keep_both' | 'skip' | 'replace';

export interface ImmichExportOptions extends ExportOptions {
  albumIds: string[];
  tagIds: string[];
  favorite: boolean;
  stackWithOriginal: boolean;
  stackPrimary: StackPrimary;
  replaceOriginal: boolean;
  onConflict: OnConflict;
  preset?: string;
}

export interface ImmichExportResult {
  asset_id: string;
  filename: string;
  status: string;
  warnings: string[];
  original_trashed: boolean;
  replaced_asset_id?: string;
}

export async function uploadToImmich(
  assetId: string,
  edits: Edits,
  opts: ImmichExportOptions,
  idempotencyKey: string = uuidv4()
): Promise<ImmichExportResult> {
  return sendJson<ImmichExportResult>(
    'POST',
    url`/api/assets/${assetId}/export/immich`,
    {
      edits,
      format: opts.format,
      quality: opts.quality,
      metadata: opts.metadata,
      bit_depth: opts.bitDepth,
      png_compression: opts.pngCompression,
      tiff_compression: opts.tiffCompression,
      lossless: opts.lossless,
      color_space: opts.colorSpace,
      hdr: opts.hdr,
      album_ids: opts.albumIds,
      tag_ids: opts.tagIds,
      favorite: opts.favorite,
      stack_with_original: opts.stackWithOriginal,
      stack_primary: opts.stackPrimary,
      replace_original: opts.replaceOriginal,
      on_conflict: opts.onConflict,
      preset: opts.preset,
      filename_template: opts.filenameTemplate,
      ...finishParams(opts)
    },
    { headers: { 'idempotency-key': idempotencyKey } }
  );
}
