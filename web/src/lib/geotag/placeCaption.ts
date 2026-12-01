import type { Spot } from '#lib/api/places.ts';
import { coordinateLabel } from '#lib/browse/info/photoInfo.ts';
import { spotLine } from '#lib/geotag/placeSuggestions.ts';
import { countOf } from '#lib/utils/plural.ts';

export function placeCaption(count: number, spot: Spot): string {
  const photos = count === 0 ? 'No photos' : countOf(count, 'photo');
  return `${photos} · ${spotLine(spot) || coordinateLabel(spot.lat, spot.lon)}`;
}
