import { session } from '#lib/stores/session.svelte.ts';

export function ownsAsset(asset: { ownerId?: string }): boolean {
  return !asset.ownerId || asset.ownerId === session.user?.id;
}
