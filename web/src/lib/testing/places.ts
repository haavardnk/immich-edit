import type { SavedPlace } from '#lib/api/places.ts';
import type { GeoPoint } from '#lib/browse/info/photoInfo.ts';

export const VOSS = { city: 'Voss', state: 'Vestland', country: 'Norway' };

export function savedPlace(id: string, at: GeoPoint, radius = 100, name = id): SavedPlace {
  return {
    id,
    name,
    radius_m: radius,
    lat: at.lat,
    lon: at.lon,
    ...VOSS,
    created_at: '2026-11-01T12:00:00.000Z',
    used_at: '2026-11-01T12:00:00.000Z'
  };
}

export function northOf(at: GeoPoint, metres: number): GeoPoint {
  return { lat: at.lat + metres / 111_195.08, lon: at.lon };
}
