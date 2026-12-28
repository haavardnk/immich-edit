<script lang="ts">
  import ImportBar from '#lib/components/import/ImportBar.svelte';
  import ImportFooter from '#lib/components/import/ImportFooter.svelte';
  import ImportGrid from '#lib/components/import/ImportGrid.svelte';
  import ImportOptions from '#lib/components/import/ImportOptions.svelte';
  import ImportPreview from '#lib/components/import/ImportPreview.svelte';
  import ImportRunPanel from '#lib/components/import/ImportRunPanel.svelte';
  import ImportSource from '#lib/components/import/ImportSource.svelte';
  import ImportStart from '#lib/components/import/ImportStart.svelte';
  import PanelResize from '#lib/components/shell/PanelResize.svelte';
  import { groupDays } from '#lib/browse/dayGroups.ts';
  import { cardFromDrop } from '#lib/import/card.ts';
  import { importDestination } from '#lib/import/destination.svelte.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { importOptions } from '#lib/import/options.svelte.ts';
  import { optionsPanel, sourcePanel } from '#lib/import/panels.svelte.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { FileDrop } from '#lib/utils/fileDrop.svelte.ts';
  import { Button } from '@immich/ui';
  import { onMount, untrack } from 'svelte';

  const drop = new FileDrop((data) => {
    importView.reset();
    void importModule.open(cardFromDrop(data));
  });

  const scan = $derived(importModule.scan);
  const run = $derived(importModule.run);
  const items = $derived(scan?.shown ?? run?.items ?? []);
  const days = $derived(groupDays(items));

  $effect(() => {
    const { pairs } = importOptions.form;
    const current = scan;
    untrack(() => current?.usePairs(pairs));
  });

  $effect(() => importDestination.plan(importOptions.form.destination, scan?.chosen ?? []));

  onMount(() => {
    importModule.show();
    void importDestination.check();
    return () => {
      importModule.hide();
      importView.reset();
    };
  });
</script>

{#snippet empty()}
  <div
    in:appear
    class="flex h-full flex-col items-center justify-center gap-3 px-6 text-center text-sm text-dark/65"
  >
    {#if scan?.busy}
      <p>Reading files…</p>
    {:else if scan?.total === 0}
      <p>There are no photos or videos here.</p>
    {:else if scan && scan.view === 'new' && scan.held.length > 0}
      <p>Everything here is already in Immich.</p>
      <Button
        size="small"
        variant="ghost"
        color="secondary"
        class="bg-light-200"
        onclick={() => (scan.view = 'all')}
      >
        Show all {scan.passing.length}
      </Button>
    {:else}
      <p>No photos match.</p>
    {/if}
  </div>
{/snippet}

<div
  {@attach drop.attach}
  class="app-frame relative flex h-(--app-height) flex-col bg-light"
  data-testid="import-page"
>
  <ImportBar />
  {#if !scan && !run}
    <main class="min-h-0 flex-1"><ImportStart over={drop.over} /></main>
  {:else}
    <div
      class="grid min-h-0 flex-1"
      style:grid-template-columns="minmax({sourcePanel.bounds.min}px, {sourcePanel.width}px)
      minmax(20rem, 1fr) minmax({optionsPanel.bounds.min}px, {optionsPanel.width}px)"
    >
      {#if scan}
        <ImportSource name={scan.name} total={scan.total} size={scan.size} {days} {scan} />
      {:else if run}
        <ImportSource name={run.record.name} total={run.total} size={run.record.size} {days} />
      {/if}
      <main class="flex min-h-0 min-w-0 flex-col">
        {#if scan?.busy}
          <div
            transition:reveal
            role="status"
            class="border-b border-hairline px-3 py-2 text-caption text-dark/65 tabular-nums"
          >
            {#if scan.removed}
              Reading paused at {scan.items.length} of {scan.total}.
            {:else}
              Reading {scan.items.length} of {scan.total}. New photos are checked as they appear.
            {/if}
          </div>
        {/if}
        <div class="min-h-0 flex-1">
          {#if items.length === 0}
            {@render empty()}
          {:else if scan && importView.previewing && importView.current}
            <ImportPreview {scan} item={importView.current} />
          {:else}
            {#key scan ?? run}
              <ImportGrid {items} {scan} {run} />
            {/key}
          {/if}
        </div>
      </main>
      <aside
        aria-label="Import options"
        class="relative flex min-h-0 flex-col border-l border-hairline bg-light-50"
      >
        <PanelResize panel={optionsPanel} label="Resize import options" side="left" />
        {#if scan}
          <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-3 py-3">
            <ImportOptions example={items[0] ?? null} />
          </div>
          <ImportFooter {scan} />
        {:else if run}
          <ImportRunPanel {run} />
        {/if}
      </aside>
    </div>
    {#if drop.over}
      <div
        transition:appear
        class="pointer-events-none absolute inset-2 z-20 flex items-center justify-center rounded-xl border-2 border-dashed border-primary bg-light/80 text-body font-semibold text-light-950"
      >
        Drop to import
      </div>
    {/if}
  {/if}
</div>
