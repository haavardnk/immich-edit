import { sourceId } from '#lib/browse/assetKey.ts';
import { allows } from '#lib/browse/capabilities.ts';
import { mediaCount, nounOf } from '#lib/browse/mediaNoun.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';

export function ownedOnly<T extends AssetSummary>(assets: readonly T[]): T[] | null {
  const owned = assets.filter((asset) => allows(asset, 'metadata'));
  if (owned.length === 0) {
    toasts.push('warn', `Another Immich user owns these ${nounOf(assets)}s`);
    return null;
  }
  const others = assets.filter((asset) => !allows(asset, 'metadata'));
  const left = new Set(others.map((asset) => sourceId(asset.id))).size;
  if (left > 0) toasts.push('info', `${mediaCount(others, left)} owned by someone else left out`);
  return owned;
}
