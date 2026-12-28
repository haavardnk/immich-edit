import type { ImportRun } from '#lib/import/run.svelte.ts';
import type { CardScan } from '#lib/import/scan.svelte.ts';
import { fmtSize } from '#lib/utils/exif.ts';

export function importTitle(run: ImportRun | null): string {
  if (run?.settled) return run.job?.status === 'cancelled' ? 'Import stopped' : 'Import finished';
  return run?.active ? 'Importing' : 'Import';
}

export function chosenText(scan: CardScan): string {
  const size = fmtSize(scan.chosenSize);
  const chosen = `${scan.chosen.length} of ${scan.total} selected`;
  return size ? `${chosen} · ${size}` : chosen;
}
