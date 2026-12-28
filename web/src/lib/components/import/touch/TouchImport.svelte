<script lang="ts">
  import ImportNotices from '#lib/components/import/ImportNotices.svelte';
  import ImportRunPanel from '#lib/components/import/ImportRunPanel.svelte';
  import ImportStage from '#lib/components/import/ImportStage.svelte';
  import ImportStart from '#lib/components/import/ImportStart.svelte';
  import ImportStartButton from '#lib/components/import/ImportStartButton.svelte';
  import ImportOptionsSheet from '#lib/components/import/touch/ImportOptionsSheet.svelte';
  import TouchImportBar from '#lib/components/import/touch/TouchImportBar.svelte';
  import type { DayGroup } from '#lib/browse/dayGroups.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { importOptions } from '#lib/import/options.svelte.ts';
  import { optionsText } from '#lib/import/optionsText.ts';
  import type { ImportItem } from '#lib/import/shots.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { reveal } from '#lib/motion/reveal.ts';

  let {
    items,
    days
  }: {
    items: readonly ImportItem[];
    days: readonly DayGroup[];
  } = $props();

  const scan = $derived(importModule.scan);
  const run = $derived(importModule.run);
  const choosing = $derived(scan !== null && !(importView.previewing && importView.current));
</script>

{#snippet start()}
  {#if scan}
    <ImportOptionsSheet example={items[0] ?? null} />
    <ImportStartButton
      {scan}
      round
      class="h-11 px-6 font-semibold {layout.phone && !layout.low ? 'flex-1' : 'shrink-0'}"
    />
  {/if}
{/snippet}

<TouchImportBar {days} start={layout.low ? start : undefined} />
<main class="flex min-h-0 min-w-0 flex-1 flex-col">
  {#if scan}
    <ImportStage {items} {scan} />
  {:else if run}
    <ImportRunPanel {run} />
  {:else}
    <ImportStart over={false} />
  {/if}
</main>
{#if scan && choosing}
  <ImportNotices {scan} only="blocking" class="flex flex-col gap-2 px-3 pt-2" />
{/if}
{#if choosing && !layout.low}
  <div transition:reveal class="flex shrink-0 items-center gap-2.5 bg-light px-3 pt-2 pb-2.5">
    {#if !layout.phone}
      <div class="min-w-0 flex-1">
        <p class="truncate text-label font-semibold text-light-950">To your Immich library</p>
        <p class="truncate text-xs text-dark/65">{optionsText(importOptions.form)}</p>
      </div>
    {/if}
    {@render start()}
  </div>
{/if}
