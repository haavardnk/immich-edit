import { clockPhoto } from '#lib/metadata/captureTimes.ts';
import { keptTime, keptTimes, keptWithoutPlace, withKeptTime } from '#lib/metadata/locationTime.ts';
import { asset, exif } from '#lib/testing/assets.ts';
import { describe, expect, it } from 'vitest';

const NOON = '2026-07-15T12:00:00.000Z';

function unzoned(id: string, at = NOON) {
  return asset(id, { localDateTime: at, exifInfo: exif({ dateTimeOriginal: at }) });
}

function clockOf(id: string, at = NOON) {
  return clockPhoto(unzoned(id, at))!;
}

describe('location time', () => {
  it('keeps the shown time of a photo without a zone in the zone of its new place', () => {
    const kept = keptTime(clockOf('a'), 'Europe/Berlin');
    expect(kept).toMatchObject({ minutes: -120, timeZone: 'Europe/Berlin' });
    expect(new Date(kept?.target.instant ?? 0).toISOString()).toBe('2026-07-15T10:00:00.000Z');
    expect(keptTime(clockOf('w', '2026-01-15T12:00:00.000Z'), 'Europe/Berlin')?.minutes).toBe(-60);
    expect(keptTime(clockOf('n'), 'America/New_York')?.minutes).toBe(240);
  });

  it('leaves photos with a zone, without a time or without a known zone alone', () => {
    const zoned = asset('z', {
      localDateTime: NOON,
      exifInfo: exif({ dateTimeOriginal: '2026-07-15T10:00:00.000Z', timeZone: 'UTC+2' })
    });
    expect(keptTime(clockPhoto(zoned)!, 'Europe/Berlin')).toBeNull();
    const undated = clockPhoto(asset('t', { localDateTime: NOON, exifInfo: exif({}) }))!;
    expect(keptTime(undated, 'Europe/Berlin')).toBeNull();
    expect(keptTime(clockOf('u'), null)).toBeNull();
  });

  it('looks up each place only for photos without a zone', async () => {
    const zoned = asset('z', {
      localDateTime: NOON,
      exifInfo: exif({ dateTimeOriginal: NOON, timeZone: 'Europe/Oslo' })
    });
    const kept = await keptTimes([
      { asset: unzoned('berlin'), lat: 52.52, lon: 13.405 },
      { asset: unzoned('tokyo'), lat: 35.68, lon: 139.69 },
      { asset: zoned, lat: 52.52, lon: 13.405 }
    ]);
    expect([...kept.keys()]).toEqual(['berlin', 'tokyo']);
    expect(kept.get('tokyo')).toMatchObject({ minutes: -540, timeZone: 'Asia/Tokyo' });
    expect(await keptTimes([{ asset: zoned, lat: 0, lon: 0 }])).toEqual(new Map());
  });

  it('shows the kept time with the zone Immich holds with and without a place', () => {
    const kept = keptTime(clockOf('a'), 'Europe/Berlin') ?? undefined;
    expect(withKeptTime(exif({ city: 'Oslo', dateTimeOriginal: NOON }), kept)).toMatchObject({
      city: 'Oslo',
      dateTimeOriginal: '2026-07-15T10:00:00.000Z',
      timeZone: 'Europe/Berlin'
    });
    expect(keptWithoutPlace(exif({}), kept)).toMatchObject({
      dateTimeOriginal: '2026-07-15T10:00:00.000Z',
      timeZone: 'UTC+2'
    });
    const untouched = exif({ city: 'Oslo' });
    expect(withKeptTime(untouched, undefined)).toBe(untouched);
    expect(keptWithoutPlace(untouched, undefined)).toBe(untouched);
  });
});
