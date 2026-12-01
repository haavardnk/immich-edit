import type { PlaceName } from '#lib/api/map.ts';
import type { SavedPlace } from '#lib/api/places.ts';
import { coordinateLabel, coordinates, type GeoPoint } from '#lib/browse/info/photoInfo.ts';
import type { GeoLocation } from '#lib/browse/locationOps.ts';
import { matchPlace } from '#lib/geotag/placeMatch.ts';
import { distanceText } from '#lib/geotag/spots.ts';
import type { ExifInfo } from '#lib/types/asset.ts';

export interface Place {
  name: string;
  saved: SavedPlace | null;
  distance: string | null;
  region: string | null;
  point: GeoPoint | null;
  coordinates: string | null;
}

function namesOf(parts: PlaceName | null): string[] {
  if (!parts) return [];
  return [parts.city, parts.state, parts.country].filter(
    (value): value is string => typeof value === 'string' && value.trim() !== ''
  );
}

function regionOf(names: readonly string[]): string | null {
  return names.length > 0 ? names.join(', ') : null;
}

function labelled(
  names: readonly string[],
  point: GeoPoint | null,
  saved: readonly SavedPlace[]
): Place | null {
  const coords = point ? coordinateLabel(point.lat, point.lon) : null;
  const match = point ? matchPlace(saved, point) : null;
  if (match) {
    return {
      name: match.place.name,
      saved: match.place,
      distance: distanceText(match.metres),
      region: regionOf(names),
      point,
      coordinates: coords
    };
  }
  const name = names[0] ?? coords;
  if (!name) return null;
  return {
    name,
    saved: null,
    distance: null,
    region: regionOf(names.slice(1)),
    point,
    coordinates: coords
  };
}

export function placeOf(exif: ExifInfo | null, saved: readonly SavedPlace[] = []): Place | null {
  if (!exif) return null;
  return labelled(namesOf(exif), coordinates(exif), saved);
}

export function placeText(place: Pick<Place, 'name' | 'distance'>): string {
  return place.distance ? `${place.name} · ${place.distance}` : place.name;
}

export function placeOfLocation(
  location: GeoLocation,
  saved: readonly SavedPlace[] = []
): Place | null {
  const point = coordinates({ latitude: location.lat, longitude: location.lon });
  return labelled(namesOf(location.place), point, saved);
}

export function locationName(location: GeoLocation, saved: readonly SavedPlace[] = []): string {
  const place = placeOfLocation(location, saved);
  return place ? placeText(place) : coordinateLabel(location.lat, location.lon);
}
