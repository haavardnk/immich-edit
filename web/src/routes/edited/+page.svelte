<script lang="ts">
  import { page } from '$app/state';
  import { onMount } from 'svelte';
  import { editedThumbs } from '#lib/stores/editedThumbs.svelte.ts';
  import { browseControls } from '#lib/stores/browseControls.svelte.ts';
  import { readFilterParams } from '#lib/browse/filterParams.ts';
  import { loadEditedAssets } from '#lib/browse/sources.ts';
  import { timeOf } from '#lib/browse/sortAssets.ts';
  import { LoadedList } from '#lib/browse/loadedList.svelte.ts';
  import BrowsePage from '#lib/components/browse/BrowsePage.svelte';

  let loading = $state(true);

  const list = new LoadedList(() => (a) => timeOf(a.updatedAt));

  onMount(async () => {
    browseControls.enter('edited', readFilterParams(page.url));
    const [, entries] = await Promise.all([editedThumbs.loadOnce(), loadEditedAssets()]);
    list.set(entries);
    loading = false;
  });

  $effect.pre(list.arrange);
</script>

<BrowsePage
  title="Edited"
  assets={list.shown}
  {loading}
  loadingLabel="Loading edited photos…"
  countLoaded
  sortBasis="edit"
  emptyTitle="No edited photos yet"
  emptyMessage="Open a photo and make edits to see it here."
/>
