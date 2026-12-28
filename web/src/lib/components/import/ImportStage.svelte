<script lang="ts">
  import ImportGrid from '#lib/components/import/ImportGrid.svelte';
  import ImportNotices from '#lib/components/import/ImportNotices.svelte';
  import ImportPreview from '#lib/components/import/ImportPreview.svelte';
  import TouchImportPreview from '#lib/components/import/touch/TouchImportPreview.svelte';
  import BackLayer from '#lib/components/shell/BackLayer.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import type { ImportRun } from '#lib/import/run.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import type { ImportItem } from '#lib/import/shots.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { Button } from '@immich/ui';

  let {
    items,
    scan,
    run = null
  }: { items: readonly ImportItem[]; scan: CardScan | null; run?: ImportRun | null } = $props();
</script>

{#snippet head()}
  {#if scan && layout.compact}
    <ImportNotices
      {scan}
      only="other"
      class="grid grid-cols-[repeat(auto-fit,minmax(18rem,1fr))] gap-2 px-3 pb-1"
    />
  {/if}
{/snippet}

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
        class="bg-light-200 touch:h-11"
        onclick={() => (scan.view = 'all')}
      >
        Show all {scan.passing.length}
      </Button>
    {:else}
      <p>No photos match.</p>
    {/if}
  </div>
{/snippet}

{#if scan?.busy && !(layout.compact && importView.previewing)}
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
<div class="flex min-h-0 flex-1 flex-col">
  {#if items.length === 0}
    {@render head()}
    <div class="min-h-0 flex-1">{@render empty()}</div>
  {:else if scan && importView.previewing && importView.current}
    {#if layout.mode === 'touch'}<BackLayer onBack={importView.toGrid} />{/if}
    {#if layout.compact}
      <TouchImportPreview {scan} item={importView.current} />
    {:else}
      <ImportPreview {scan} item={importView.current} />
    {/if}
  {:else}
    {#key scan ?? run}
      <ImportGrid {items} {scan} {run} {head} />
    {/key}
  {/if}
</div>
