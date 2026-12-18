<script lang="ts">
  import {
    albumActionInfo,
    albumMenu,
    albumPin,
    type AlbumMenuPlace
  } from '#lib/browse/albumActions.ts';
  import { albumRole } from '#lib/browse/albumRole.ts';
  import ActionMenu from '#lib/components/ActionMenu.svelte';
  import { albumActions } from '#lib/stores/albumActions.svelte.ts';
  import { immichCapabilities } from '#lib/stores/immichCapabilities.svelte.ts';
  import { session } from '#lib/stores/session.svelte.ts';
  import type { AlbumSummary } from '#lib/types/album.ts';

  let {
    album,
    place,
    variant,
    onrun
  }: {
    album: AlbumSummary;
    place: AlbumMenuPlace;
    variant: 'context' | 'popover';
    onrun?: () => void;
  } = $props();

  const role = $derived(albumRole(album, session.user?.id ?? null));
  const groups = $derived(
    albumMenu(role, place, albumPin(role, immichCapabilities.albumPin, album.isPinned))
  );
</script>

<ActionMenu
  {groups}
  actions={albumActionInfo(album.shared)}
  {variant}
  onrun={(action) => {
    onrun?.();
    void albumActions.run(action, album);
  }}
/>
