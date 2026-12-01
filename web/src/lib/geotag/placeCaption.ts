import type { Spot } from '#lib/api/places.ts';
import { coordinateLabel } from '#lib/browse/info/photoInfo.ts';
import { listedCount } from '#lib/browse/listedMedia.ts';
import { spotLine } from '#lib/geotag/placeSuggestions.ts';

export function placeCaption(ids: readonly string[], spot: Spot): string {
  const items = ids.length === 0 ? 'No photos' : listedCount(ids, ids.length, { unlisted: 'item' });
  return `${items} · ${spotLine(spot) || coordinateLabel(spot.lat, spot.lon)}`;
}
