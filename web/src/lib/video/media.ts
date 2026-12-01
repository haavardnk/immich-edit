import type { AssetType } from '#lib/types/asset.ts';

export function isVideo(asset: { type?: AssetType } | null | undefined): boolean {
  return asset?.type === 'VIDEO';
}
