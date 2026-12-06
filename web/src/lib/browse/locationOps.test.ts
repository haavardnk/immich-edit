import {
  applyLocation,
  applyLocations,
  locationOf,
  planLocation,
  removeLocation,
  type GeoLocation
} from '#lib/browse/locationOps.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { session } from '#lib/stores/session.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import { asset } from '#lib/testing/assets.ts';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  setAssetLocations: vi.fn((_items: unknown[]) => Promise.resolve({ failed: [] as string[] })),
  removeAssetLocation: vi.fn((_ids: string[]) => Promise.resolve()),
  consent: { value: true }
}));

vi.mock('#lib/api/map.ts', () => ({
  setAssetLocations: h.setAssetLocations,
  removeAssetLocation: h.removeAssetLocation
}));
vi.mock('#lib/stores/metadataConsent.svelte.ts', () => ({
  metadataConsent: { gate: () => Promise.resolve(h.consent.value) }
}));

const ME = 'user-me';
const A = '00000000-0000-4000-8000-00000000000a';
const BERGEN = {
  lat: 60.39,
  lon: 5.32,
  place: { city: 'Bergen', state: 'Vestland', country: 'Norway' }
};
const BERLIN = { lat: 52.52, lon: 13.405, place: { city: 'Berlin', state: null, country: null } };
const NOON = '2026-07-15T12:00:00.000Z';

function mine(
  id: string,
  exif: Partial<NonNullable<ReturnType<typeof asset>['exifInfo']>> | null = null
) {
  const base = asset(id);
  return {
    ...base,
    ownerId: ME,
    exifInfo: exif ? ({ ...base.exifInfo, ...exif } as typeof base.exifInfo) : base.exifInfo
  };
}

function unzoned(id: string) {
  return { ...mine(id, { dateTimeOriginal: NOON }), localDateTime: NOON };
}

beforeEach(() => {
  h.setAssetLocations.mockReset();
  h.setAssetLocations.mockResolvedValue({ failed: [] });
  h.removeAssetLocation.mockReset();
  h.removeAssetLocation.mockResolvedValue();
  h.consent.value = true;
  session.set({ id: ME, email: 'me@x', name: 'Me', is_admin: false, auth_kind: 'password' });
  toasts.items = [];
});

describe('location operations', () => {
  it('reads a location and splits owned photos from others', () => {
    expect(locationOf(null)).toBeNull();
    expect(locationOf(mine('a', { latitude: 1, longitude: 2, city: 'X' }).exifInfo)).toEqual({
      lat: 1,
      lon: 2,
      place: { city: 'X', state: null, country: null }
    });
    const other = { ...asset('b'), ownerId: 'someone' };
    expect(planLocation([mine('a'), other])).toEqual({ owned: [mine('a')], refused: 1 });
  });

  it('writes owned photos once, patches them and offers Undo', async () => {
    const a = mine(`${A}_1`);
    const b = mine('b', { latitude: 59.9, longitude: 10.7, city: 'Oslo' });
    browsing.set([a, b]);
    expect(await applyLocation([a, b], BERGEN)).toBe(true);
    expect(h.setAssetLocations).toHaveBeenCalledWith([
      { id: A, latitude: 60.39, longitude: 5.32 },
      { id: 'b', latitude: 60.39, longitude: 5.32 }
    ]);
    expect(browsing.find('b')?.exifInfo?.city).toBe('Bergen');
    const toast = toasts.items.at(-1);
    expect(toast?.message).toBe('Location set for 2 photos');
    toast?.action?.run();
    await vi.waitFor(() => expect(browsing.find('b')?.exifInfo?.city).toBe('Oslo'));
    expect(h.setAssetLocations).toHaveBeenLastCalledWith([
      { id: 'b', latitude: 59.9, longitude: 10.7 }
    ]);
    expect(h.removeAssetLocation).toHaveBeenCalledWith([A]);
    expect(browsing.find(`${A}_1`)?.exifInfo?.latitude ?? null).toBeNull();
    expect(toasts.items.some((item) => item.kind === 'warn')).toBe(false);
  });

  it('removes the location of owned placed photos and Undo puts it back', async () => {
    const a = mine(`${A}_1`, { latitude: 59.9, longitude: 10.7, city: 'Oslo', country: 'Norway' });
    const b = mine('b');
    const theirs = { ...mine('c', { latitude: 1, longitude: 2 }), ownerId: 'someone' };
    browsing.set([a, b, theirs]);
    expect(await removeLocation([a, b, theirs])).toBe(true);
    expect(h.removeAssetLocation).toHaveBeenCalledWith([A]);
    expect(browsing.find(`${A}_1`)?.exifInfo).toMatchObject({
      latitude: null,
      longitude: null,
      city: null,
      country: null
    });
    const toast = toasts.items.at(-1);
    expect(toast?.message).toBe('Location removed');
    expect(toast?.description).toBe('1 photo owned by someone else kept theirs');
    toast?.action?.run();
    await vi.waitFor(() => expect(browsing.find(`${A}_1`)?.exifInfo?.city).toBe('Oslo'));
    expect(h.setAssetLocations).toHaveBeenLastCalledWith([
      { id: A, latitude: 59.9, longitude: 10.7 }
    ]);
  });

  it('puts the location back when the removal fails', async () => {
    const a = mine('a', { latitude: 1, longitude: 1, city: 'Old' });
    browsing.set([a]);
    h.removeAssetLocation.mockRejectedValueOnce(new Error('boom'));
    expect(await removeLocation([a])).toBe(false);
    expect(browsing.find('a')?.exifInfo?.city).toBe('Old');
    expect(toasts.items.at(-1)?.message).toBe('Remove location: boom');
  });

  it('removes nothing from photos without a location', async () => {
    expect(await removeLocation([mine('b')])).toBe(false);
    expect(h.removeAssetLocation).not.toHaveBeenCalled();
    expect(toasts.items).toEqual([]);
  });

  it('undoes a removal only for the photos Immich takes back', async () => {
    const a = mine('a', { latitude: 1, longitude: 1, city: 'One' });
    const b = mine('b', { latitude: 2, longitude: 2, city: 'Two' });
    browsing.set([a, b]);
    await removeLocation([a, b]);
    h.setAssetLocations.mockResolvedValueOnce({ failed: ['b'] });
    toasts.items.at(-1)?.action?.run();
    await vi.waitFor(() => expect(browsing.find('a')?.exifInfo?.city).toBe('One'));
    expect(browsing.find('b')?.exifInfo?.city ?? null).toBeNull();
    expect(toasts.items.at(-1)?.message).toBe('1 photo could not be put back');
  });

  it('keeps the photos already moved back when the rest of an undo fails', async () => {
    const a = mine('a');
    const b = mine('b', { latitude: 59.9, longitude: 10.7, city: 'Oslo' });
    browsing.set([a, b]);
    await applyLocation([a, b], BERGEN);
    h.removeAssetLocation.mockRejectedValueOnce(new Error('boom'));
    toasts.items.at(-1)?.action?.run();
    await vi.waitFor(() => expect(toasts.items.at(-1)?.message).toBe('Undo location: boom'));
    expect(browsing.find('b')?.exifInfo?.city).toBe('Oslo');
    expect(browsing.find('a')?.exifInfo?.city).toBe('Bergen');
  });

  it('places each photo at its own point and rolls back the ones Immich refused', async () => {
    const a = mine('a');
    const b = mine('b', { latitude: 59.9, longitude: 10.7, city: 'Oslo' });
    const c = mine('c');
    browsing.set([a, b, c]);
    h.setAssetLocations.mockResolvedValueOnce({ failed: ['c'] });
    const voss = { lat: 60.63, lon: 6.41, place: { city: 'Voss', state: null, country: null } };
    const placed = await applyLocations(
      [a, b, c],
      new Map<string, GeoLocation>([
        ['a', BERGEN],
        ['b', voss],
        ['c', voss]
      ])
    );
    expect(placed).toBe(true);
    expect(h.setAssetLocations).toHaveBeenCalledWith([
      { id: 'a', latitude: 60.39, longitude: 5.32 },
      { id: 'b', latitude: 60.63, longitude: 6.41 },
      { id: 'c', latitude: 60.63, longitude: 6.41 }
    ]);
    expect(browsing.find('b')?.exifInfo?.city).toBe('Voss');
    expect(browsing.find('c')?.exifInfo).toBeNull();
    const toast = toasts.items.at(-1);
    expect(toast?.message).toBe('Placed 2 photos');
    expect(toast?.description).toBe('1 photo owned by someone else kept theirs');
    toast?.action?.run();
    await vi.waitFor(() => expect(browsing.find('b')?.exifInfo?.city).toBe('Oslo'));
  });

  it('keeps the shown time of a photo without a zone and Undo keeps it too', async () => {
    const a = unzoned('a');
    browsing.set([a]);
    expect(await applyLocation([a], BERLIN)).toBe(true);
    expect(h.setAssetLocations).toHaveBeenCalledWith([
      { id: 'a', latitude: 52.52, longitude: 13.405, minutes: -120, timeZone: 'Europe/Berlin' }
    ]);
    const kept = { dateTimeOriginal: '2026-07-15T10:00:00.000Z', timeZone: 'Europe/Berlin' };
    expect(browsing.find('a')?.exifInfo).toMatchObject({ ...kept, city: 'Berlin' });
    expect(browsing.find('a')?.localDateTime).toBe(NOON);
    toasts.items.at(-1)?.action?.run();
    await vi.waitFor(() => expect(browsing.find('a')?.exifInfo?.latitude ?? null).toBeNull());
    expect(h.removeAssetLocation).toHaveBeenCalledWith(['a']);
    expect(browsing.find('a')?.exifInfo).toEqual({ ...kept, timeZone: 'UTC+2' });
  });

  it('leaves the time of photos whose capture time is written right after', async () => {
    const [a, b] = [unzoned('a'), unzoned('b')];
    browsing.set([a, b]);
    const run = vi.fn(() => Promise.resolve(null));
    const targets = new Map<string, GeoLocation>([
      ['a', BERLIN],
      ['b', BERLIN]
    ]);
    await applyLocations([a, b], targets, { retimed: new Set(['a']), run });
    expect(h.setAssetLocations).toHaveBeenCalledWith([
      { id: 'a', latitude: 52.52, longitude: 13.405 },
      { id: 'b', latitude: 52.52, longitude: 13.405, minutes: -120, timeZone: 'Europe/Berlin' }
    ]);
    expect(run).toHaveBeenCalledWith(['a', 'b']);
    expect(browsing.find('a')?.exifInfo?.timeZone ?? null).toBeNull();
  });

  it('puts the old values back when Immich refuses', async () => {
    const a = mine('a', { latitude: 1, longitude: 1, city: 'Old' });
    browsing.set([a]);
    h.setAssetLocations.mockRejectedValueOnce(new Error('boom'));
    expect(await applyLocation([a], BERGEN)).toBe(false);
    expect(browsing.find('a')?.exifInfo?.city).toBe('Old');
  });

  it('writes nothing without consent or without owned photos', async () => {
    h.consent.value = false;
    expect(await applyLocation([mine('a')], BERGEN)).toBe(false);
    h.consent.value = true;
    expect(await applyLocation([{ ...asset('b'), ownerId: 'someone' }], BERGEN)).toBe(false);
    expect(h.setAssetLocations).not.toHaveBeenCalled();
  });
});
