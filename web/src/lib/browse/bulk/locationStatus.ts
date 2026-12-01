import type { SavedPlace } from '#lib/api/places.ts';
import { locationOf } from '#lib/browse/locationOps.ts';
import { placeOfLocation, placeText } from '#lib/geotag/placeLabel.ts';
import type { AssetSummary } from '#lib/types/album.ts';

export function locationStatus(
  known: readonly AssetSummary[],
  selected: number,
  saved: readonly SavedPlace[] = []
): string | null {
  if (selected === 0 || known.length < selected) return null;
  if (selected === 1) {
    const location = locationOf(known[0]?.exifInfo ?? null);
    const place = location ? placeOfLocation(location, saved) : null;
    if (!place) return 'No location';
    return `${place.saved ? 'At' : 'In'} ${placeText(place)}`;
  }
  const located = known.filter((asset) => locationOf(asset.exifInfo) !== null).length;
  return `${located} of ${selected} have a location`;
}
