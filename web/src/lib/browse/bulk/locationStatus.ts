import { locationName } from '#lib/browse/locationCopy.ts';
import { locationOf } from '#lib/browse/locationOps.ts';
import type { AssetSummary } from '#lib/types/album.ts';

export function locationStatus(known: readonly AssetSummary[], selected: number): string | null {
  if (selected === 0 || known.length < selected) return null;
  if (selected === 1) {
    const location = locationOf(known[0]?.exifInfo ?? null);
    return location ? `In ${locationName(location)}` : 'No location';
  }
  const located = known.filter((asset) => locationOf(asset.exifInfo) !== null).length;
  return `${located} of ${selected} have a location`;
}
