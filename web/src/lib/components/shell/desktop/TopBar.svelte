<script lang="ts">
  import { ui } from '#lib/stores/ui.svelte.ts';
  import GlobalSearch from '#lib/components/GlobalSearch.svelte';
  import JobsButton from '#lib/components/jobs/JobsButton.svelte';
  import Wordmark from '#lib/components/Wordmark.svelte';
  import CloseSettingsButton from '#lib/components/shell/CloseSettingsButton.svelte';
  import AccountMenu from '#lib/components/shell/account/AccountMenu.svelte';
  import {
    Button,
    ControlBar,
    ControlBarContent,
    ControlBarHeader,
    ControlBarOverflow,
    IconButton
  } from '@immich/ui';
  import { mdiMenu, mdiSd } from '@mdi/js';
  import { page } from '$app/state';
  import { SearchInput } from '#lib/browse/searchInput.svelte.ts';

  let { onToggleSidebar }: { onToggleSidebar?: () => void } = $props();

  const onSettings = $derived(page.url.pathname.startsWith('/settings'));

  const search = new SearchInput('/photos');
</script>

<ControlBar
  static
  variant="ghost"
  shape="rectangle"
  class="h-16! flex-nowrap select-none bg-light-50 px-2"
  aria-label="Global navigation"
>
  <ControlBarHeader class="flex-row items-center gap-2 lg:w-60">
    {#if onToggleSidebar}
      <IconButton
        id="library-menu"
        size="medium"
        variant="ghost"
        color="secondary"
        shape="round"
        class="lg:hidden"
        icon={mdiMenu}
        title={onSettings ? 'Settings sections' : 'Library'}
        aria-label={onSettings ? 'Settings sections' : 'Library'}
        onclick={onToggleSidebar}
      />
    {/if}
    <a href="/" class="hidden hover:opacity-80 lg:flex">
      <Wordmark bright />
    </a>
  </ControlBarHeader>

  <ControlBarContent class="min-w-0 justify-start ps-1 pe-3">
    <GlobalSearch
      value={ui.searchQuery}
      onInput={search.inputEvent}
      onSubmit={search.submitEvent}
      onClear={search.clear}
      onFocus={search.focus}
    />
  </ControlBarContent>

  <ControlBarOverflow class="gap-0.5">
    {#if !onSettings}
      <Button
        size="small"
        variant="ghost"
        color="secondary"
        leadingIcon={mdiSd}
        title="Import photos and videos"
        href="/import"
      >
        Import
      </Button>
    {/if}

    <JobsButton />

    <CloseSettingsButton />

    <AccountMenu />
  </ControlBarOverflow>
</ControlBar>
