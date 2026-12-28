<script lang="ts">
  import { page } from '$app/state';
  import { readFilterParams } from '#lib/browse/filterParams.ts';
  import { LoadedList } from '#lib/browse/loadedList.svelte.ts';
  import { fieldKey } from '#lib/browse/sortAssets.ts';
  import { loadImportedAssets } from '#lib/browse/sources.ts';
  import BrowsePage from '#lib/components/browse/BrowsePage.svelte';
  import { browseControls } from '#lib/stores/browseControls.svelte.ts';
  import { errorMessage } from '#lib/utils/errors.ts';
  import { onMount } from 'svelte';

  const IMPORT = { href: '/import', label: 'Import' };

  let loading = $state(true);
  let error = $state<string | null>(null);

  const list = new LoadedList(() => fieldKey(browseControls.sortField));

  async function load(): Promise<void> {
    loading = true;
    error = null;
    try {
      list.set(await loadImportedAssets(page.params.id ?? ''));
    } catch (e) {
      error = errorMessage(e);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    browseControls.enter('collection', readFilterParams(page.url));
    void load();
  });

  $effect.pre(list.arrange);
</script>

<BrowsePage
  title="Imported"
  parents={[IMPORT]}
  assets={list.shown}
  {loading}
  {error}
  onRetry={() => void load()}
  loadingLabel="Loading imported photos…"
  countLoaded
  emptyTitle="No photos here"
  emptyMessage="The photos of this import are no longer in Immich."
/>
