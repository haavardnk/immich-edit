import { library } from '#lib/stores/library.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import {
  DEFAULT_FILENAME_TEMPLATE,
  ORIGINAL_FILENAME_TEMPLATE,
  templateError
} from '#lib/editor/filenameTemplate.ts';
import {
  DEFAULT_RESIZE_BOX,
  DEFAULT_RESIZE_MEGAPIXELS,
  DEFAULT_RESIZE_PERCENT,
  EXPORT_MAX_EDGE,
  resizeError,
  type ExportResize,
  type ResizeMode
} from './resize';
import {
  SHARPEN_PPI,
  sharpenError,
  type ExportSharpen,
  type SharpenAmount,
  type SharpenMedia
} from './sharpen';
import {
  WATERMARK_ANCHORS,
  WATERMARK_PERCENT,
  pickPercent,
  type ExportWatermark,
  type WatermarkAnchor
} from './watermark';
import type {
  BitDepthOpt,
  ColorSpaceOpt,
  ExportFormat,
  ExportMetadata,
  ExportOptions,
  ImmichExportOptions,
  OnConflict,
  PngCompressionOpt,
  StackPrimary,
  TiffCompressionOpt
} from '#lib/api/export.ts';

export type Destination = 'download' | 'immich';

export interface ExportFormValues {
  format: ExportFormat;
  quality: number;
  qualities: Partial<Record<ExportFormat, number>>;
  metadata: ExportMetadata;
  bitDepth: BitDepthOpt;
  pngCompression: PngCompressionOpt;
  tiffCompression: TiffCompressionOpt;
  lossless: boolean;
  colorSpace: ColorSpaceOpt;
  hdr: boolean;
  albumIds: string[];
  tagIds: string[];
  favorite: boolean;
  stackWithOriginal: boolean;
  stackPrimary: StackPrimary;
  filenameTemplate: string;
  resizeMode: ResizeMode | 'none';
  resizeWidth: number | null;
  resizeHeight: number | null;
  resizeMegapixels: number;
  resizePercent: number;
  resizeEnlarge: boolean;
  sharpenMedia: SharpenMedia | 'none';
  sharpenAmount: SharpenAmount;
  sharpenPpi: number;
  watermarkId: string | null;
  watermarkSize: number;
  watermarkOpacity: number;
  watermarkAnchor: WatermarkAnchor;
  watermarkInset: number;
}

export interface Option<T extends string> {
  value: T;
  label: string;
  disabled?: boolean;
}

export const FORMATS: Option<ExportFormat>[] = [
  { value: 'jpeg', label: 'JPEG' },
  { value: 'png', label: 'PNG' },
  { value: 'webp', label: 'WebP' },
  { value: 'avif', label: 'AVIF' },
  { value: 'heic', label: 'HEIC' },
  { value: 'tiff', label: 'TIFF' },
  { value: 'jxl', label: 'JPEG XL' }
];

export const COLOR_SPACES: Option<ColorSpaceOpt>[] = [
  { value: 'srgb', label: 'sRGB' },
  { value: 'displayp3', label: 'Display P3' },
  { value: 'adobergb', label: 'Adobe RGB' },
  { value: 'prophoto', label: 'ProPhoto RGB' }
];

export const METADATA_OPTIONS: Option<ExportMetadata>[] = [
  { value: 'all', label: 'All' },
  { value: 'no-location', label: 'All but location' },
  { value: 'none', label: 'None' }
];

export const BIT_DEPTHS: Option<BitDepthOpt>[] = [
  { value: '8', label: '8-bit' },
  { value: '16', label: '16-bit' }
];

export const PNG_COMPRESSIONS: Option<PngCompressionOpt>[] = [
  { value: 'fast', label: 'Fast' },
  { value: 'default', label: 'Default' },
  { value: 'best', label: 'Best' }
];

export const TIFF_COMPRESSIONS: Option<TiffCompressionOpt>[] = [
  { value: 'none', label: 'None' },
  { value: 'lzw', label: 'LZW' },
  { value: 'deflate', label: 'Deflate' }
];

export const RESIZE_MODES: Option<ResizeMode | 'none'>[] = [
  { value: 'none', label: 'Full size' },
  { value: 'dimensions', label: 'Dimensions' },
  { value: 'megapixels', label: 'Megapixels' },
  { value: 'percent', label: 'Percentage' }
];

export const SHARPEN_MEDIA: Option<SharpenMedia | 'none'>[] = [
  { value: 'none', label: 'None' },
  { value: 'screen', label: 'Screen' },
  { value: 'matte', label: 'Matte paper' },
  { value: 'glossy', label: 'Glossy paper' }
];

export const SHARPEN_AMOUNTS: Option<SharpenAmount>[] = [
  { value: 'low', label: 'Low' },
  { value: 'standard', label: 'Standard' },
  { value: 'high', label: 'High' }
];

const STACK_PRIMARIES: StackPrimary[] = ['edited', 'original'];

function pickOption<T extends string>(value: unknown, options: Option<T>[], fallback: T): T {
  return options.find((o) => o.value === value)?.value ?? fallback;
}

function pickBoolean(value: unknown, fallback: boolean): boolean {
  return typeof value === 'boolean' ? value : fallback;
}

function pickMetadata(
  value: unknown,
  legacyInclude: unknown,
  fallback: ExportMetadata
): ExportMetadata {
  const picked = METADATA_OPTIONS.find((o) => o.value === value)?.value;
  if (picked) return picked;
  if (typeof legacyInclude === 'boolean') return legacyInclude ? 'all' : 'none';
  return fallback;
}

function pickIds(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((id): id is string => typeof id === 'string') : [];
}

function pickTemplate(template: unknown, legacySuffix: unknown): string {
  if (typeof template === 'string') return template;
  if (typeof legacySuffix === 'string' && legacySuffix.trim())
    return `{name}${legacySuffix.trim()}`;
  return DEFAULT_FILENAME_TEMPLATE;
}

function pickEdge(value: unknown, fallback: number | null): number | null {
  if (value === null) return null;
  return typeof value === 'number' &&
    Number.isInteger(value) &&
    value >= 1 &&
    value <= EXPORT_MAX_EDGE
    ? value
    : fallback;
}

function pickPositive(value: unknown, fallback: number): number {
  return typeof value === 'number' && Number.isFinite(value) && value > 0 ? value : fallback;
}

export const QUALITY_DEFAULTS: Partial<Record<ExportFormat, number>> = {
  jpeg: 90,
  webp: 85,
  avif: 60,
  heic: 65
};

export function changeFormat(form: ExportFormValues, next: ExportFormat): void {
  if (QUALITY_DEFAULTS[form.format] !== undefined) {
    form.qualities = { ...form.qualities, [form.format]: form.quality };
  }
  const incoming = form.qualities[next] ?? QUALITY_DEFAULTS[next];
  if (incoming !== undefined) form.quality = incoming;
  form.format = next;
  fitColorSpace(form);
}

export function changeColorSpace(form: ExportFormValues, next: ColorSpaceOpt): void {
  form.colorSpace = next;
  fitColorSpace(form);
}

function fitColorSpace(form: ExportFormValues): void {
  if (form.colorSpace !== 'prophoto') return;
  if (bitDepthShown(form.format)) form.bitDepth = '16';
  else form.colorSpace = 'adobergb';
}

export function colorSpaceOptions(format: ExportFormat): Option<ColorSpaceOpt>[] {
  if (bitDepthShown(format)) return COLOR_SPACES;
  return COLOR_SPACES.map((option) =>
    option.value === 'prophoto'
      ? { ...option, label: 'ProPhoto RGB (16-bit)', disabled: true }
      : option
  );
}

export function bitDepthOptions(colorSpace: ColorSpaceOpt): Option<BitDepthOpt>[] {
  if (colorSpace !== 'prophoto') return BIT_DEPTHS;
  return BIT_DEPTHS.map((option) =>
    option.value === '8'
      ? { ...option, label: '8-bit (not with ProPhoto)', disabled: true }
      : option
  );
}

function pickQuality(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value)
    ? Math.min(100, Math.max(1, Math.round(value)))
    : null;
}

function pickQualities(value: unknown): Partial<Record<ExportFormat, number>> {
  if (typeof value !== 'object' || value === null) return {};
  const entries = Object.entries(value).flatMap(([key, raw]): [ExportFormat, number][] => {
    const format = FORMATS.find((f) => f.value === key)?.value;
    const quality = pickQuality(raw);
    return format && QUALITY_DEFAULTS[format] !== undefined && quality !== null
      ? [[format, quality]]
      : [];
  });
  return Object.fromEntries(entries);
}

export function defaultExportForm(): ExportFormValues {
  return {
    format: 'jpeg',
    quality: 90,
    qualities: {},
    metadata: 'all',
    bitDepth: '8',
    pngCompression: 'default',
    tiffCompression: 'lzw',
    lossless: false,
    colorSpace: 'srgb',
    hdr: true,
    albumIds: [],
    tagIds: [],
    favorite: false,
    stackWithOriginal: false,
    stackPrimary: 'edited',
    filenameTemplate: DEFAULT_FILENAME_TEMPLATE,
    resizeMode: 'none',
    resizeWidth: DEFAULT_RESIZE_BOX,
    resizeHeight: DEFAULT_RESIZE_BOX,
    resizeMegapixels: DEFAULT_RESIZE_MEGAPIXELS,
    resizePercent: DEFAULT_RESIZE_PERCENT,
    resizeEnlarge: false,
    sharpenMedia: 'none',
    sharpenAmount: 'standard',
    sharpenPpi: SHARPEN_PPI.default,
    watermarkId: null,
    watermarkSize: WATERMARK_PERCENT.size.default,
    watermarkOpacity: WATERMARK_PERCENT.opacity.default,
    watermarkAnchor: 'bottom_right',
    watermarkInset: WATERMARK_PERCENT.inset.default
  };
}

export function restoreExportForm(
  stored:
    | (Partial<Record<keyof ExportFormValues, unknown>> & {
        filenameSuffix?: unknown;
        includeExif?: unknown;
      })
    | undefined
): ExportFormValues {
  const form = defaultExportForm();
  if (!stored) return form;
  const sharpenPpi = stored.sharpenPpi;
  const restored: ExportFormValues = {
    format: pickOption(stored.format, FORMATS, form.format),
    quality: pickQuality(stored.quality) ?? form.quality,
    qualities: pickQualities(stored.qualities),
    metadata: pickMetadata(stored.metadata, stored.includeExif, form.metadata),
    bitDepth: pickOption(stored.bitDepth, BIT_DEPTHS, form.bitDepth),
    pngCompression: pickOption(stored.pngCompression, PNG_COMPRESSIONS, form.pngCompression),
    tiffCompression: pickOption(stored.tiffCompression, TIFF_COMPRESSIONS, form.tiffCompression),
    lossless: pickBoolean(stored.lossless, form.lossless),
    colorSpace: pickOption(stored.colorSpace, COLOR_SPACES, form.colorSpace),
    hdr: pickBoolean(stored.hdr, form.hdr),
    albumIds: pickIds(stored.albumIds),
    tagIds: pickIds(stored.tagIds),
    favorite: pickBoolean(stored.favorite, form.favorite),
    stackWithOriginal: pickBoolean(stored.stackWithOriginal, form.stackWithOriginal),
    stackPrimary: STACK_PRIMARIES.find((p) => p === stored.stackPrimary) ?? form.stackPrimary,
    filenameTemplate: pickTemplate(stored.filenameTemplate, stored.filenameSuffix),
    resizeMode: pickOption(stored.resizeMode, RESIZE_MODES, form.resizeMode),
    resizeWidth: pickEdge(stored.resizeWidth, form.resizeWidth),
    resizeHeight: pickEdge(stored.resizeHeight, form.resizeHeight),
    resizeMegapixels: pickPositive(stored.resizeMegapixels, form.resizeMegapixels),
    resizePercent: pickPositive(stored.resizePercent, form.resizePercent),
    resizeEnlarge: pickBoolean(stored.resizeEnlarge, form.resizeEnlarge),
    sharpenMedia: pickOption(stored.sharpenMedia, SHARPEN_MEDIA, form.sharpenMedia),
    sharpenAmount: pickOption(stored.sharpenAmount, SHARPEN_AMOUNTS, form.sharpenAmount),
    sharpenPpi:
      typeof sharpenPpi === 'number' && Number.isInteger(sharpenPpi) && sharpenPpi > 0
        ? sharpenPpi
        : form.sharpenPpi,
    watermarkId: typeof stored.watermarkId === 'string' ? stored.watermarkId : null,
    watermarkSize: pickPercent(stored.watermarkSize, WATERMARK_PERCENT.size, form.watermarkSize),
    watermarkOpacity: pickPercent(
      stored.watermarkOpacity,
      WATERMARK_PERCENT.opacity,
      form.watermarkOpacity
    ),
    watermarkAnchor: pickOption(stored.watermarkAnchor, WATERMARK_ANCHORS, form.watermarkAnchor),
    watermarkInset: pickPercent(stored.watermarkInset, WATERMARK_PERCENT.inset, form.watermarkInset)
  };
  fitColorSpace(restored);
  return restored;
}

export function formatLabel(format: ExportFormat): string {
  return FORMATS.find((f) => f.value === format)?.label ?? format;
}

export function qualityShown(f: Pick<ExportFormValues, 'format' | 'lossless'>): boolean {
  return (
    f.format === 'jpeg' ||
    f.format === 'avif' ||
    f.format === 'heic' ||
    (f.format === 'webp' && !f.lossless)
  );
}

export function bitDepthShown(format: ExportFormat): boolean {
  return format === 'png' || format === 'tiff' || format === 'jxl';
}

export function spaceLabel(space: ColorSpaceOpt): string {
  return COLOR_SPACES.find((c) => c.value === space)?.label ?? space;
}

export function formResize(f: ExportFormValues): ExportResize | null {
  if (f.resizeMode === 'none') return null;
  if (f.resizeMode === 'percent') return { mode: 'percent', percent: f.resizePercent };
  if (f.resizeMode === 'megapixels') {
    return { mode: 'megapixels', megapixels: f.resizeMegapixels, enlarge: f.resizeEnlarge };
  }
  return {
    mode: 'dimensions',
    width: f.resizeWidth,
    height: f.resizeHeight,
    enlarge: f.resizeEnlarge
  };
}

export function formSharpen(f: ExportFormValues): ExportSharpen | null {
  if (f.sharpenMedia === 'none') return null;
  return { media: f.sharpenMedia, amount: f.sharpenAmount, ppi: f.sharpenPpi };
}

export function formWatermark(f: ExportFormValues): ExportWatermark | null {
  if (!f.watermarkId) return null;
  return {
    id: f.watermarkId,
    size: f.watermarkSize,
    opacity: f.watermarkOpacity,
    anchor: f.watermarkAnchor,
    inset: f.watermarkInset
  };
}

export function formInvalid(f: ExportFormValues): boolean {
  return (
    templateError(f.filenameTemplate) !== null ||
    resizeError(formResize(f)) !== null ||
    sharpenError(formSharpen(f)) !== null
  );
}

export function baseOptions(f: ExportFormValues): ExportOptions {
  return {
    format: f.format,
    quality: f.quality,
    metadata: f.metadata,
    bitDepth: f.bitDepth,
    pngCompression: f.pngCompression,
    tiffCompression: f.tiffCompression,
    lossless: f.lossless,
    colorSpace: f.colorSpace,
    hdr: f.hdr,
    filenameTemplate: f.filenameTemplate,
    resize: formResize(f),
    sharpen: formSharpen(f),
    watermark: formWatermark(f)
  };
}

export function immichOptions(
  f: ExportFormValues,
  {
    stackable = true,
    replaceOriginal = false,
    onConflict = 'keep_both',
    replaceExports = true
  }: {
    stackable?: boolean;
    replaceOriginal?: boolean;
    onConflict?: OnConflict;
    replaceExports?: boolean;
  } = {}
): ImmichExportOptions {
  const base = baseOptions(f);
  return {
    ...base,
    filenameTemplate: replaceOriginal ? ORIGINAL_FILENAME_TEMPLATE : base.filenameTemplate,
    albumIds: liveIds(f.albumIds, 'albums'),
    tagIds: liveIds(f.tagIds, 'tags'),
    favorite: f.favorite,
    stackWithOriginal: stackable && !replaceOriginal && f.stackWithOriginal,
    stackPrimary: f.stackPrimary,
    replaceOriginal,
    onConflict: onConflict === 'replace' && !replaceExports ? 'keep_both' : onConflict
  };
}

export function albumNames(ids: readonly string[]): string[] {
  return library.albums.filter((album) => ids.includes(album.id)).map((album) => album.albumName);
}

function liveIds(ids: readonly string[], view: 'albums' | 'tags'): string[] {
  if (!library.isLoaded(view)) return [...ids];
  const known: readonly { id: string }[] = view === 'albums' ? library.albums : library.tags;
  return ids.filter((id) => known.some((entry) => entry.id === id));
}

export function pruneLibraryIds(form: ExportFormValues): void {
  form.albumIds = liveIds(form.albumIds, 'albums');
  form.tagIds = liveIds(form.tagIds, 'tags');
}

export function ensureLibraryLoaded(form: ExportFormValues): void {
  for (const view of ['albums', 'tags'] as const) {
    library
      .ensure(view)
      .then(() => pruneLibraryIds(form))
      .catch((e: unknown) => toasts.fail(view, e));
  }
}
