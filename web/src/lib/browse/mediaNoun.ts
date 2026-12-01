import type { AssetType } from '#lib/types/asset.ts';
import type { MediaFilter } from '#lib/types/search.ts';
import { countOf } from '#lib/utils/plural.ts';
import { isVideo } from '#lib/video/media.ts';

export type MediaNoun = 'photo' | 'video' | 'item';

const FILTER_NOUNS: Record<MediaFilter, MediaNoun> = {
  all: 'item',
  photos: 'photo',
  videos: 'video'
};

export function filterNoun(media: MediaFilter): MediaNoun {
  return FILTER_NOUNS[media];
}

export function nounOf(assets: readonly { type?: AssetType }[]): MediaNoun {
  const videos = assets.filter((asset) => isVideo(asset)).length;
  if (videos === 0) return 'photo';
  return videos === assets.length ? 'video' : 'item';
}

export function mediaCount(assets: readonly { type?: AssetType }[], count = assets.length): string {
  return countOf(count, nounOf(assets));
}
