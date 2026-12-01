import { allows, type CapabilityAsset } from '#lib/browse/capabilities.ts';
import { editorHref } from '#lib/editor/navigation.ts';

export function openHref(asset: CapabilityAsset, from: string): string {
  return allows(asset, 'develop') ? editorHref(asset.id, from) : from;
}
