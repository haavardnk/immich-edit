import { withExif } from '#lib/browse/assetMeta.ts';
import {
  clockPhoto,
  setTo,
  writeFor,
  type ClockPhoto,
  type ClockTarget
} from '#lib/metadata/captureTimes.ts';
import { immichZone } from '#lib/metadata/photoTime.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import type { ExifInfo } from '#lib/types/asset.ts';

export interface KeptTime {
  minutes: number;
  timeZone: string;
  target: ClockTarget;
}

export function keptTime(photo: ClockPhoto, zone: string | null): KeptTime | null {
  if (zone === null || photo.zone !== null || photo.stored === null) return null;
  const target = setTo(photo.wall, zone);
  const write = writeFor(photo.id, photo.stored, null, target);
  if (!write || !('minutes' in write)) return null;
  return { minutes: write.minutes, timeZone: target.zone, target };
}

export async function keptTimes(
  placements: readonly { asset: AssetSummary; lat: number; lon: number }[]
): Promise<Map<string, KeptTime>> {
  const open = placements.flatMap(({ asset, lat, lon }) => {
    const photo = clockPhoto(asset);
    return photo && photo.zone === null && photo.stored !== null ? [{ photo, lat, lon }] : [];
  });
  if (open.length === 0) return new Map();
  const { zoneAt } = await import('#lib/geotag/trackZone.ts');
  return new Map(
    open.flatMap(({ photo, lat, lon }) => {
      const kept = keptTime(photo, zoneAt(lat, lon));
      return kept ? [[photo.id, kept] as const] : [];
    })
  );
}

export function withKeptTime(exif: ExifInfo | null, kept: KeptTime | undefined): ExifInfo | null {
  if (!kept) return exif;
  return withExif(exif, {
    dateTimeOriginal: new Date(kept.target.instant).toISOString(),
    timeZone: kept.target.zone
  });
}

export function keptWithoutPlace(
  exif: ExifInfo | null,
  kept: KeptTime | undefined
): ExifInfo | null {
  if (!kept) return exif;
  const { instant, zone } = kept.target;
  return withExif(exif, {
    dateTimeOriginal: new Date(instant).toISOString(),
    timeZone: immichZone(zone, instant)
  });
}
