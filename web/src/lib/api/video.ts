import { url } from './client';

export function videoPlaybackUrl(id: string): string {
  return url`/api/assets/${id}/video`;
}
