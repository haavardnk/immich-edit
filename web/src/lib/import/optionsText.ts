import type { ImportOptions } from '#lib/api/imports.ts';
import { folderName } from '#lib/browse/folders.ts';
import { library } from '#lib/stores/library.svelte.ts';
import { presets } from '#lib/stores/presets.svelte.ts';
import { countOf } from '#lib/utils/plural.ts';

export function albumName(id: string | undefined): string | null {
  return library.albums.find((album) => album.id === id)?.albumName ?? null;
}

export function optionsText({ album_ids, tag_ids, preset, destination }: ImportOptions): string {
  const albums = album_ids.length;
  const look = presets.presets.find(({ id }) => id === preset?.id)?.name;
  return [
    albums === 0
      ? 'No album'
      : (albums === 1 && albumName(album_ids[0])) || countOf(albums, 'album'),
    tag_ids.length > 0 ? countOf(tag_ids.length, 'tag') : null,
    look,
    destination ? `To ${destination.folder || folderName(destination.root)}` : null
  ]
    .filter(Boolean)
    .join(' · ');
}
