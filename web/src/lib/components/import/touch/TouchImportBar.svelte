<script lang="ts">
  import BackButton from '#lib/components/shell/BackButton.svelte';
  import ImportMore from '#lib/components/import/ImportMore.svelte';
  import ImportViews from '#lib/components/import/ImportViews.svelte';
  import type { DayGroup } from '#lib/browse/dayGroups.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { chosenText, importTitle } from '#lib/import/heading.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { shotLabel } from '#lib/import/shots.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { Button, IconButton } from '@immich/ui';
  import { mdiCheck, mdiCircleOutline, mdiClose, mdiDotsHorizontal, mdiPlus } from '@mdi/js';
  import type { Snippet } from 'svelte';

  let { days, start }: { days: readonly DayGroup[]; start?: Snippet } = $props();

  const scan = $derived(importModule.scan);
  const run = $derived(importModule.run);
  const item = $derived(importView.previewing ? importView.current : null);
  const checked = $derived(item !== null && (scan?.selection.has(item.id) ?? false));
  const row = $derived(layout.phone && !layout.landscape);
  const title = $derived(item ? shotLabel(item) : (scan?.name ?? importTitle(run)));
  const text = $derived(
    item ? importView.place : scan ? chosenText(scan) : run ? run.record.name : ''
  );
</script>

{#snippet more(props: Record<string, unknown>)}
  <IconButton
    size="medium"
    variant="ghost"
    color="secondary"
    shape="round"
    class="size-11 shrink-0"
    icon={mdiDotsHorizontal}
    title="Show and select"
    aria-label="Show and select"
    {...props}
  />
{/snippet}

<header
  data-app-bar
  class="flex shrink-0 flex-col {item && layout.low
    ? 'absolute inset-x-0 top-0 z-10 bg-linear-to-b from-light/85 to-transparent pt-(--safe-top) pr-(--safe-right) pl-(--safe-left)'
    : 'bg-light'}"
>
  <div class="flex h-13 items-center gap-1.5 px-1.5">
    {#if item}
      <div in:appear><BackButton onBack={importView.toGrid} /></div>
    {:else}
      <div in:appear>
        <IconButton
          size="medium"
          variant="ghost"
          color="secondary"
          shape="round"
          class="size-11 shrink-0"
          icon={mdiClose}
          aria-label="Close"
          onclick={importView.close}
        />
      </div>
    {/if}
    <div class="min-w-0 flex-1 leading-tight">
      <h1 class="truncate text-title font-semibold text-light-950">{title}</h1>
      {#if text}
        <p class="truncate text-xs text-dark/65 tabular-nums" aria-live="polite">{text}</p>
      {/if}
    </div>
    {#if item}
      <Button
        variant="ghost"
        color={checked ? 'primary' : 'secondary'}
        shape="round"
        class="h-11 shrink-0 gap-1.5 px-4 font-semibold {checked ? 'bg-primary/15' : 'bg-ghost'}"
        leadingIcon={checked ? mdiCheck : mdiCircleOutline}
        aria-pressed={checked}
        onclick={importView.toggle}
      >
        {checked ? 'Selected' : 'Select'}
      </Button>
    {:else if scan}
      {#if !row}
        <div in:appear class="flex shrink-0 items-center gap-1.5">
          <ImportViews {scan} />
          {@render start?.()}
        </div>
      {/if}
      <ImportMore {scan} {days} trigger={more} />
    {:else if run?.active}
      <IconButton
        size="medium"
        variant="ghost"
        color="secondary"
        shape="round"
        class="size-11 shrink-0"
        icon={mdiPlus}
        title="Import more files"
        aria-label="Import more files"
        onclick={importModule.leave}
      />
    {/if}
  </div>
  {#if scan && !item && row}
    <div transition:reveal class="px-3 pb-2"><ImportViews {scan} fill /></div>
  {/if}
</header>
