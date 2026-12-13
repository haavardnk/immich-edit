import type { ExportFormat } from '#lib/api/export.ts';
import { formatLabel, type ExportFormValues } from '#lib/panels/export/settings.ts';

export type HdrPhotos = 'on' | 'off' | 'mixed';

const METHODS: Partial<Record<ExportFormat, string>> = { jpeg: 'gain map' };

const CAPTIONS: Record<HdrPhotos, string> = {
  on: 'SDR viewers see the normal photo; HDR screens show the highlights.',
  off: 'This photo has HDR off, so it exports SDR.',
  mixed: 'Photos with HDR on export HDR; the rest export SDR.'
};

export function hdrMethod(format: ExportFormat): string | null {
  return METHODS[format] ?? null;
}

export function hdrSuffix(format: ExportFormat): string {
  const method = hdrMethod(format);
  return method ? ` · ${method}` : ` (not with ${formatLabel(format)})`;
}

export function hdrCaption(
  form: Pick<ExportFormValues, 'format' | 'hdr'>,
  photos: HdrPhotos
): string | null {
  return form.hdr && hdrMethod(form.format) ? CAPTIONS[photos] : null;
}

export function carriesHdr(
  form: Pick<ExportFormValues, 'format' | 'hdr'>,
  photos: HdrPhotos
): boolean {
  return form.hdr && hdrMethod(form.format) !== null && photos !== 'off';
}
