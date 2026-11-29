import type { ImmichExportResult } from '#lib/api/export.ts';
import { sourceId } from '#lib/browse/assetKey.ts';
import { listedReplacements } from '#lib/browse/replacements.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import { trash } from '#lib/stores/trash.svelte.ts';

const NOT_UPLOADED: Record<string, string> = {
  skipped: 'Not uploaded: this photo is already in Immich from an earlier export',
  duplicate: 'Not uploaded: identical asset already exists in Immich (matched by content hash)'
};

export function uploadOutcome(result: ImmichExportResult): {
  kind: 'success' | 'warning';
  message: string;
} {
  const skipped = NOT_UPLOADED[result.status.toLowerCase()];
  const outcome =
    skipped ??
    (result.replaced_asset_id
      ? `Uploaded ${result.filename} to Immich; the earlier export moved to the Immich trash`
      : `Uploaded ${result.filename} to Immich`);
  return {
    kind: skipped ? 'warning' : 'success',
    message: result.original_trashed
      ? `${outcome}; the original moved to the Immich trash`
      : outcome
  };
}

export interface UploadReport {
  kind: 'success' | 'warning';
  message: string;
  landing: string | null;
}

export async function reportUpload(
  assetId: string,
  result: ImmichExportResult
): Promise<UploadReport> {
  const outcome = uploadOutcome(result);
  const trashed = [
    ...(result.original_trashed ? [sourceId(assetId)] : []),
    ...(result.replaced_asset_id ? [result.replaced_asset_id] : [])
  ];
  if (trashed.length > 0) {
    const successors = await listedReplacements([{ source: assetId, upload: result }]);
    const landings = trash.removeTrashed(trashed, outcome.message, {
      successors,
      follow: [assetId]
    });
    return { ...outcome, landing: landings.get(assetId) ?? null };
  }
  const warned = outcome.kind === 'warning' || result.warnings.length > 0;
  toasts.push(warned ? 'warn' : 'success', outcome.message, {
    description: result.warnings.length > 0 ? result.warnings.join('\n') : undefined
  });
  return { ...outcome, landing: null };
}
