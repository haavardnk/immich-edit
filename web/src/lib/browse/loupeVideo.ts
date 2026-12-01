import { loupeAsset } from '#lib/browse/loupeActions.ts';
import { isVideo } from '#lib/video/media.ts';

export function loupeShowsVideo(): boolean {
  return isVideo(loupeAsset());
}
