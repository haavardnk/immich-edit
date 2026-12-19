import type { ExportFormat } from '#lib/api/export.ts';
import { formatLabel, type ExportFormValues } from '#lib/panels/export/settings.ts';

export type HdrPhotos = 'on' | 'off' | 'mixed';

type HdrMethod = 'gain map' | 'PQ';

const METHODS: Partial<Record<ExportFormat, HdrMethod>> = {
  jpeg: 'gain map',
  avif: 'PQ',
  heic: 'PQ',
  jxl: 'PQ'
};

const OFF = 'This photo has HDR off, so it exports SDR.';

const CAPTIONS: Record<HdrMethod, Record<HdrPhotos, string>> = {
  'gain map': {
    on: 'SDR viewers see the normal photo; HDR screens show the highlights.',
    off: OFF,
    mixed: 'Photos with HDR on export HDR; the rest export SDR.'
  },
  PQ: {
    on: 'HDR photos export as Rec.2020 PQ. SDR screens tone-map them, so check the result there.',
    off: OFF,
    mixed:
      'Photos with HDR on export as Rec.2020 PQ, which SDR screens tone-map; the rest export SDR.'
  }
};

export function hdrMethod(format: ExportFormat): HdrMethod | null {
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
  const method = hdrMethod(form.format);
  return form.hdr && method ? CAPTIONS[method][photos] : null;
}

export function carriesHdr(
  form: Pick<ExportFormValues, 'format' | 'hdr'>,
  photos: HdrPhotos
): boolean {
  return form.hdr && hdrMethod(form.format) !== null && photos !== 'off';
}
