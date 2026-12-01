import { describe, expect, it } from 'vitest';
import { dayKey, daySubtitle, dayTitle, groupDays, wallClock } from './dayGroups';
import { northOf, savedPlace } from '#lib/testing/places.ts';
import type { ExifInfo } from '#lib/types/asset.ts';

function shot(localDateTime: string | null, city: string | null = null, fileCreatedAt = '') {
  return {
    localDateTime,
    fileCreatedAt: fileCreatedAt || localDateTime,
    exifInfo: { city } as ExifInfo
  };
}

describe('dayKey', () => {
  it('reads the wall-clock day from localDateTime', () => {
    expect(dayKey(shot('2026-10-31T23:30:00.000Z'))).toBe('2026-10-31');
  });

  it('falls back to fileCreatedAt in the browser zone', () => {
    const created = new Date(2025, 6, 4, 12).toISOString();
    expect(dayKey({ localDateTime: null, fileCreatedAt: created, exifInfo: null })).toBe(
      '2025-07-04'
    );
  });

  it('uses the EXIF zone of dateTimeOriginal when there is no local time', () => {
    const asset = {
      localDateTime: null,
      fileCreatedAt: null,
      exifInfo: { dateTimeOriginal: '2026-01-01T02:00:00Z', timeZone: 'America/New_York' }
    } as unknown as Parameters<typeof dayKey>[0];
    expect(dayKey(asset)).toBe('2025-12-31');
  });

  it('gives an empty key when no time is known', () => {
    expect(dayKey({ localDateTime: null, fileCreatedAt: null, exifInfo: null })).toBe('');
  });
});

describe('wallClock', () => {
  it('reads the wall clock to the second in the photo zone', () => {
    expect(wallClock(shot('2026-10-31T23:30:15.250Z'))).toBe('2026-10-31T23:30:15');
    const midnight = {
      localDateTime: null,
      fileCreatedAt: null,
      exifInfo: { dateTimeOriginal: '2026-01-01T05:00:00Z', timeZone: 'America/New_York' }
    } as unknown as Parameters<typeof wallClock>[0];
    expect(wallClock(midnight)).toBe('2026-01-01T00:00:00');
  });
});

describe('groupDays', () => {
  it('splits consecutive runs by day with every city in grid order and the count', () => {
    const groups = groupDays([
      shot('2026-10-31T18:00:00Z', 'Oslo'),
      shot('2026-10-31T12:00:00Z', 'Bergen'),
      shot('2026-10-31T09:00:00Z', 'Bergen'),
      shot('2026-10-31T08:00:00Z', 'Oslo'),
      shot('2026-10-30T20:00:00Z', null),
      shot('2026-10-30T10:00:00Z', null)
    ]);
    expect(groups).toEqual([
      { key: '2026-10-31', start: 0, end: 4, places: ['Oslo', 'Bergen'], saved: [], count: 4 },
      { key: '2026-10-30', start: 4, end: 6, places: [], saved: [], count: 2 }
    ]);
  });

  it('counts masters only and keeps copies inside their day', () => {
    const master = shot('2026-10-31T18:00:00Z', 'Bergen');
    const groups = groupDays([
      master,
      { ...master, copyOf: 'm' },
      shot('2026-10-31T09:00:00Z', null)
    ]);
    expect(groups).toEqual([
      { key: '2026-10-31', start: 0, end: 3, places: ['Bergen'], saved: [], count: 2 }
    ]);
  });

  it('keeps a day that comes back later as its own run', () => {
    const groups = groupDays([
      shot('2026-10-31T18:00:00Z'),
      shot('2026-10-30T18:00:00Z'),
      shot('2026-10-31T01:00:00Z')
    ]);
    expect(groups.map((group) => [group.key, group.start, group.end])).toEqual([
      ['2026-10-31', 0, 1],
      ['2026-10-30', 1, 2],
      ['2026-10-31', 2, 3]
    ]);
  });

  it('names each saved place a day has photos inside', () => {
    const hytta = { lat: 60.6289, lon: 6.4153 };
    const near = northOf(hytta, 40);
    const at = (time: string, point: { lat: number; lon: number } | null) => ({
      localDateTime: time,
      fileCreatedAt: time,
      exifInfo: { city: 'Voss', latitude: point?.lat, longitude: point?.lon } as ExifInfo
    });
    const groups = groupDays(
      [
        at('2026-10-30T18:00:00Z', near),
        at('2026-10-30T12:00:00Z', near),
        at('2026-10-30T09:00:00Z', northOf(hytta, 5000)),
        at('2026-10-29T09:00:00Z', null)
      ],
      [savedPlace('hytta', hytta, 100, 'Hytta')]
    );
    expect(groups.map((group) => [group.places, group.saved])).toEqual([
      [['Voss'], ['Hytta']],
      [['Voss'], []]
    ]);
  });

  it('returns no groups for an empty list', () => {
    expect(groupDays([])).toEqual([]);
  });
});

describe('dayTitle', () => {
  const today = new Date(2026, 10, 5);

  it('names the weekday, day and month in the current year', () => {
    expect(dayTitle('2026-10-31', today)).toBe('Saturday 31 October');
  });

  it('appends the year for other years', () => {
    expect(dayTitle('2025-07-04', today)).toBe('Friday 4 July 2025');
  });

  it('labels an unknown day', () => {
    expect(dayTitle('', today)).toBe('Unknown date');
  });
});

describe('daySubtitle', () => {
  it('joins the place and count', () => {
    expect(daySubtitle({ places: ['Bergen'], saved: [], count: 24 })).toBe('Bergen · 24');
  });

  it('lists every place of the day', () => {
    expect(daySubtitle({ places: ['Oslo', 'Bergen', 'Voss'], saved: [], count: 9 })).toBe(
      'Oslo, Bergen, Voss · 9'
    );
  });

  it('puts saved places before the towns and drops a town named like one', () => {
    expect(daySubtitle({ places: ['Voss'], saved: ['Hytta'], count: 18 })).toBe(
      'Hytta · Voss · 18'
    );
    expect(daySubtitle({ places: ['Voss', 'Bergen'], saved: ['voss'], count: 4 })).toBe(
      'voss · Bergen · 4'
    );
    expect(daySubtitle({ places: [], saved: ['Hytta', 'Home'], count: 2 })).toBe('Hytta, Home · 2');
  });

  it('shows only the count without a place', () => {
    expect(daySubtitle({ places: [], saved: [], count: 3 })).toBe('3');
  });
});
