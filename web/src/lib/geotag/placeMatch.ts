import type { SavedPlace } from '#lib/api/places.ts';
import type { GeoPoint } from '#lib/browse/info/photoInfo.ts';
import { distanceMetres, EARTH_RADIUS_METRES } from '#lib/geotag/spots.ts';

export interface PlaceMatch {
  place: SavedPlace;
  metres: number;
}

const METRES_PER_DEGREE = (EARTH_RADIUS_METRES * Math.PI) / 180;

function before(a: PlaceMatch, b: PlaceMatch): boolean {
  return (a.place.radius_m - b.place.radius_m || a.metres - b.metres) < 0;
}

export function matchPlace(saved: readonly SavedPlace[], point: GeoPoint): PlaceMatch | null {
  let best: PlaceMatch | null = null;
  for (const place of saved) {
    if (Math.abs(place.lat - point.lat) * METRES_PER_DEGREE > place.radius_m) continue;
    const metres = distanceMetres(place, point);
    if (metres > place.radius_m) continue;
    const match = { place, metres };
    if (!best || before(match, best)) best = match;
  }
  return best;
}
