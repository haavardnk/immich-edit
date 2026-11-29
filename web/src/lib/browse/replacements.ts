import type { ImmichExportResult } from '#lib/api/export.ts';
import { assetSummaries } from '#lib/api/map.ts';
import { sourceId } from '#lib/browse/assetKey.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import { chunked } from '#lib/utils/chunked.ts';

const SUMMARY_CHUNK = 100;

export type ReplacingUpload = Partial<
  Pick<ImmichExportResult, 'asset_id' | 'original_trashed' | 'replaced_asset_id'>
>;

export function replacedBy(source: string, upload: ReplacingUpload): string | null {
  if (upload.original_trashed) return sourceId(source);
  return upload.replaced_asset_id ?? null;
}

export async function listedReplacements(
  uploads: readonly { source: string; upload: ReplacingUpload }[]
): Promise<Map<string, AssetSummary>> {
  const listed = new Set(browsing.assets.map((asset) => sourceId(asset.id)));
  const pairs = uploads.flatMap(({ source, upload }) => {
    const replaced = replacedBy(source, upload);
    return replaced && upload.asset_id && listed.has(replaced)
      ? [{ replaced, next: upload.asset_id }]
      : [];
  });
  const held = await browsing.holds(pairs.map(({ next }) => next));
  const found = new Map<string, AssetSummary>();
  for (const chunk of chunked(
    pairs.filter(({ next }) => held.has(next)),
    SUMMARY_CHUNK
  )) {
    const fetched = await assetSummaries(chunk.map(({ next }) => next)).catch(() => []);
    const byId = new Map(fetched.map((asset) => [asset.id, asset]));
    for (const { replaced, next } of chunk) {
      const asset = byId.get(next);
      if (asset) found.set(replaced, asset);
    }
  }
  return found;
}
