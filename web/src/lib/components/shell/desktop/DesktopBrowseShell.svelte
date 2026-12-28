<script lang="ts">
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { cardFromDrop } from '#lib/import/card.ts';
  import { importCard } from '#lib/import/view.svelte.ts';
  import { FileDrop } from '#lib/utils/fileDrop.svelte.ts';
  import { onMapRoute } from '#lib/utils/route.ts';
  import { shift } from '#lib/motion/shift.ts';
  import { page } from '$app/state';
  import type { Snippet } from 'svelte';
  import TopBar from '#lib/components/shell/desktop/TopBar.svelte';
  import LeftSidebar from '#lib/components/shell/LeftSidebar.svelte';
  import SidebarLink from '#lib/components/shell/SidebarLink.svelte';
  import SettingsSidebar from '#lib/components/shell/SettingsSidebar.svelte';
  import { navSidebar } from '#lib/components/shell/desktop/navSidebar.svelte.ts';
  import JobsDock from '#lib/components/jobs/JobsDock.svelte';
  import BulkExportDock from '#lib/components/browse/bulk/BulkExportDock.svelte';
  import BulkSelectionBar from '#lib/components/browse/bulk/BulkSelectionBar.svelte';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { AppShell, AppShellBar, AppShellSidebar } from '@immich/ui';
  import { mdiSd } from '@mdi/js';

  let { children }: { children: Snippet } = $props();

  const settingsRoute = $derived(page.url.pathname.startsWith('/settings'));
  const drop = new FileDrop((data) => importCard(cardFromDrop(data)));
  const takesFiles = $derived(!settingsRoute && !onMapRoute());

  $effect(() => {
    if (page.url.pathname && navSidebar.narrow) navSidebar.open = false;
  });
</script>

<AppShell class="app-frame h-(--app-height)">
  <AppShellBar
    class="relative isolate grid min-h-18 border-b bg-light-50 py-1 before:pointer-events-none before:absolute before:inset-0 before:-z-10 before:bg-primary/8 motion-safe:transition-colors motion-safe:duration-base motion-safe:ease-standard motion-safe:before:transition-opacity motion-safe:before:duration-base motion-safe:before:ease-standard {bulkScope.selecting
      ? 'border-primary/20 before:opacity-100'
      : 'border-hairline before:opacity-0'}"
  >
    {#if bulkScope.selecting}
      <div class="col-start-1 row-start-1 flex min-w-0 items-center" transition:shift={{ y: -6 }}>
        <BulkSelectionBar />
      </div>
    {:else}
      <div class="col-start-1 row-start-1 min-w-0" transition:shift>
        <TopBar onToggleSidebar={navSidebar.toggle} />
      </div>
    {/if}
  </AppShellBar>
  <AppShellSidebar bind:open={navSidebar.open} border={false} class="bg-light-50">
    {#if navSidebar.open}
      <div class="h-full" transition:reveal={{ axis: 'x' }}>
        {#if settingsRoute}
          <SettingsSidebar />
        {:else}
          <LeftSidebar>
            {#snippet footer()}
              <SidebarLink href="/import" icon={mdiSd} label="Import" active={false} />
            {/snippet}
          </LeftSidebar>
        {/if}
      </div>
    {/if}
  </AppShellSidebar>
  <div class="flex h-full min-w-0">
    <main
      {@attach takesFiles ? drop.attach : null}
      data-page
      class="relative flex h-full min-w-0 flex-1 flex-col bg-light"
    >
      {@render children()}
      {#if drop.over}
        <div
          transition:appear
          class="pointer-events-none absolute inset-2 z-20 flex items-center justify-center rounded-xl border-2 border-dashed border-primary bg-light/80 text-body font-semibold text-light-950"
        >
          Drop to import
        </div>
      {/if}
    </main>
    <BulkExportDock />
    <JobsDock />
  </div>
</AppShell>
