import { loadOverlayMembership } from '#lib/browse/overlayMembership.svelte.ts';
import type { TileFacts } from '#lib/browse/tileContent.ts';
import { photoIsHdr } from '#lib/browse/tileHdr.ts';
import { membershipNeed } from '#lib/browse/tileOverlay.ts';
import { assetAlbums } from '#lib/stores/assetAlbums.svelte.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { editedThumbs } from '#lib/stores/editedThumbs.svelte.ts';
import { places } from '#lib/stores/places.svelte.ts';
import { preferences } from '#lib/stores/preferences.svelte.ts';
import { tagCache } from '#lib/stores/tagCache.svelte.ts';

export function tileFacts(ids: () => string[]): (id: string) => TileFacts {
  const need = $derived(membershipNeed(browseView.tileInfo, preferences.overlay));
  const hdrMark = $derived(
    browseView.tileInfo !== 'none' && preferences.overlay.icons.includes('hdr')
  );

  loadOverlayMembership(() => ({
    info: browseView.tileInfo,
    overlay: preferences.overlay,
    ids: ids()
  }));

  return (id) => ({
    edited: editedThumbs.has(id),
    hdr: hdrMark && photoIsHdr(id),
    albums: need.albums ? assetAlbums.albumsOf(id) : null,
    tags: need.tags ? (tagCache.get(id) ?? null) : null,
    places: places.saved
  });
}
