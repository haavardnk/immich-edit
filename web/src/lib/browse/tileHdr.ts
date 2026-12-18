import { sourceId } from '#lib/browse/assetKey.ts';
import { editedThumbs } from '#lib/stores/editedThumbs.svelte.ts';
import { hdrFiles } from '#lib/stores/hdrFiles.svelte.ts';

export function photoIsHdr(id: string): boolean {
  return editedThumbs.hdrOf(id) ?? hdrFiles.has(sourceId(id));
}
