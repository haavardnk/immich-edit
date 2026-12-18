<script lang="ts">
  import { onMount } from 'svelte';
  import AlbumCard from '#lib/components/library/AlbumCard.svelte';
  import ChoiceChips from '#lib/components/ChoiceChips.svelte';
  import CreateAlbum from '#lib/components/library/CreateAlbum.svelte';
  import LibraryLoad from '#lib/components/library/LibraryLoad.svelte';
  import ListFilterField from '#lib/components/library/ListFilterField.svelte';
  import ListFilterResults from '#lib/components/library/ListFilterResults.svelte';
  import ListSortMenu from '#lib/components/library/ListSortMenu.svelte';
  import PageFrame from '#lib/components/shell/PageFrame.svelte';
  import { ALBUM_SCOPES, albumsInScope, type AlbumScope } from '#lib/browse/albumScope.ts';
  import { albumEntries, pinnedFirst } from '#lib/browse/albumPins.ts';
  import { ALBUM_SORTS, sortAlbums, type AlbumSort } from '#lib/browse/albumSort.ts';
  import { ListFilterState } from '#lib/browse/listFilter.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { appear, reorder } from '#lib/motion/reveal.ts';
  import { library } from '#lib/stores/library.svelte.ts';
  import { session } from '#lib/stores/session.svelte.ts';
  import { Icon } from '@immich/ui';
  import { mdiPin } from '@mdi/js';

  const ALBUM_NOUN = { one: 'album', many: 'albums' };

  let sort = $state<AlbumSort>('updated');
  let scope = $state<AlbumScope>('all');

  const loaded = $derived(library.isLoaded('albums'));
  const albums = $derived(
    pinnedFirst(sortAlbums(albumsInScope(library.albums, scope, session.user?.id ?? null), sort))
  );

  const filter = new ListFilterState(
    () => albums,
    (album) => album.albumName,
    () => ALBUM_NOUN
  );

  onMount(() => {
    library.request('albums');
  });
</script>

{#snippet actions()}
  <ListSortMenu
    noun="albums"
    options={ALBUM_SORTS}
    value={sort}
    onChange={(next) => (sort = next)}
  />
  <CreateAlbum />
{/snippet}

{#snippet scopeAndFilter()}
  <div class="min-w-0 overflow-hidden">
    <ChoiceChips
      options={ALBUM_SCOPES}
      value={scope}
      label="Show albums"
      onSelect={(next) => (scope = next)}
    />
  </div>
  <ListFilterField
    {filter}
    size="toolbar"
    class="ms-auto {layout.compact ? 'min-w-36 flex-1' : 'w-56 min-w-24 shrink'}"
  />
{/snippet}

<PageFrame
  title="Albums"
  count={loaded ? { value: albums.length, noun: ALBUM_NOUN } : undefined}
  {actions}
  toolbar={loaded && library.albums.length > 0 ? scopeAndFilter : undefined}
>
  <LibraryLoad view="albums" label="albums">
    {#if albums.length === 0}
      <p class="px-6 py-16 text-center text-sm text-dark/65" role="status">No albums</p>
    {:else}
      <ListFilterResults {filter} class="px-4 sm:px-5">
        {#snippet children(visible, query)}
          {#if visible.length > 0}
            <ul
              aria-label="Albums"
              class="grid grid-cols-2 gap-x-3 gap-y-4.5 px-4 pt-1.5 pb-4 sm:grid-cols-[repeat(auto-fill,minmax(10rem,1fr))] sm:gap-x-4 sm:p-5"
            >
              {#each albumEntries(visible, query === '') as entry (entry.key)}
                <li
                  role={entry.kind === 'heading' ? 'heading' : undefined}
                  aria-level={entry.kind === 'heading' ? 2 : undefined}
                  class={entry.kind === 'heading'
                    ? 'section-label col-span-full -mb-2 flex items-center gap-1.5 text-dark/65 not-first:mt-1.5'
                    : 'min-w-0'}
                  animate:reorder
                  transition:appear
                >
                  {#if entry.kind === 'heading'}
                    {#if entry.key === 'pinned'}
                      <Icon icon={mdiPin} size="14px" aria-hidden="true" />
                    {/if}
                    {entry.label}
                  {:else}
                    <AlbumCard album={entry.album} {query} />
                  {/if}
                </li>
              {/each}
            </ul>
          {/if}
        {/snippet}
      </ListFilterResults>
    {/if}
  </LibraryLoad>
</PageFrame>
