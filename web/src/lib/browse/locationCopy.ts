import type { SavedPlace } from '#lib/api/places.ts';
import { resolveAssets } from '#lib/browse/assetLookup.ts';
import { applyLocation, locationOf } from '#lib/browse/locationOps.ts';
import { locationName } from '#lib/geotag/placeLabel.ts';
import { locationOfSpot } from '#lib/geotag/spots.ts';
import { locationClipboard } from '#lib/stores/locationClipboard.svelte.ts';
import { places } from '#lib/stores/places.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';

export const NO_LOCATION_COPIED = 'Copy a location first';

export const NO_LOCATION_TO_COPY = 'This photo has no location';

export function copyLocationOf(asset: AssetSummary): void {
  const location = locationOf(asset.exifInfo);
  if (!location) {
    toasts.push('info', NO_LOCATION_TO_COPY);
    return;
  }
  locationClipboard.copy(location);
  toasts.push('success', `Copied ${locationName(location, places.saved)}`);
}

export function copySavedPlace(place: SavedPlace): void {
  locationClipboard.copy(locationOfSpot(place));
  toasts.push('success', `Copied ${place.name}`);
}

export async function pasteLocationOnto(assets: readonly AssetSummary[]): Promise<boolean> {
  const copied = locationClipboard.copied;
  if (!copied) {
    toasts.push('info', NO_LOCATION_COPIED);
    return false;
  }
  return applyLocation(assets, copied);
}

async function resolved(ids: readonly string[]): Promise<AssetSummary[] | null> {
  try {
    return await resolveAssets(ids);
  } catch (error) {
    toasts.fail('Location', error);
    return null;
  }
}

export async function copyLocationFrom(id: string): Promise<void> {
  const asset = (await resolved([id]))?.[0];
  if (asset) copyLocationOf(asset);
}

export async function pasteLocationTo(ids: readonly string[]): Promise<boolean> {
  if (ids.length === 0) return false;
  if (!locationClipboard.copied) return pasteLocationOnto([]);
  const assets = await resolved(ids);
  return assets ? pasteLocationOnto(assets) : false;
}
