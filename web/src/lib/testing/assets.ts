import type { AssetSummary } from '#lib/types/album.ts';
import type { ExifInfo } from '#lib/types/asset.ts';

export function asset(id: string, overrides: Partial<AssetSummary> = {}): AssetSummary {
  return {
    id,
    originalFileName: `${id}.jpg`,
    type: 'IMAGE',
    fileCreatedAt: null,
    updatedAt: null,
    checksum: null,
    isFavorite: false,
    exifInfo: null,
    tags: [],
    ...overrides
  };
}

export function exif(fields: Partial<ExifInfo>): ExifInfo {
  return {
    make: null,
    model: null,
    lensModel: null,
    city: null,
    state: null,
    country: null,
    fNumber: null,
    focalLength: null,
    iso: null,
    exposureTime: null,
    exifImageWidth: null,
    exifImageHeight: null,
    orientation: null,
    dateTimeOriginal: null,
    timeZone: null,
    rating: null,
    fileSizeInByte: null,
    description: null,
    latitude: null,
    longitude: null,
    ...fields
  };
}
