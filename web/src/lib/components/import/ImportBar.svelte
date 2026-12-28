<script lang="ts">
  import GridSizeButtons from '#lib/components/browse/GridSizeButtons.svelte';
  import SegmentedChoice from '#lib/components/settings/SegmentedChoice.svelte';
  import type { DayGroup } from '#lib/browse/dayGroups.ts';
  import ImportMore from '#lib/components/import/ImportMore.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { chosenText, importTitle } from '#lib/import/heading.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { mediaText } from '#lib/import/shots.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button, IconButton } from '@immich/ui';
  import { mdiChevronDown, mdiClose, mdiImageOutline, mdiViewGridOutline } from '@mdi/js';

  let { days }: { days: readonly DayGroup[] } = $props();

  const VIEWS = [
    { value: 'grid', label: 'Grid', icon: mdiViewGridOutline },
    { value: 'preview', label: 'Preview', icon: mdiImageOutline }
  ] as const;

  const scan = $derived(importModule.scan);
  const run = $derived(importModule.run);
  const text = $derived.by(() => {
    if (scan) return chosenText(scan);
    if (!run) return '';
    return run.items.length === run.total ? mediaText(run.items) : countOf(run.total, 'item');
  });
</script>

<header
  class="grid h-13 shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-3 border-b border-hairline px-2"
>
  <div class="flex min-w-0 items-center gap-2">
    <IconButton
      size="small"
      variant="ghost"
      color="secondary"
      shape="round"
      class="shrink-0 touch:size-11"
      icon={mdiClose}
      title={hint('Close', 'importClose')}
      aria-label="Close"
      onclick={importView.close}
    />
    <h1 class="shrink-0 text-body font-semibold text-light-950">{importTitle(run)}</h1>
    {#if scan && layout.wide}
      <ImportMore {scan} {days}>
        {#snippet trigger(props)}
          <Button
            size="small"
            variant="ghost"
            color="secondary"
            class="h-11 min-w-0 gap-1 bg-light-200"
            trailingIcon={mdiChevronDown}
            aria-label="{scan.name}, show and select"
            {...props}
          >
            <span class="truncate">{scan.name}</span>
          </Button>
        {/snippet}
      </ImportMore>
    {/if}
    <p class="min-w-0 truncate text-xs text-dark/65 tabular-nums">{text}</p>
  </div>
  <div>
    {#if scan}
      <SegmentedChoice
        label="View"
        appearance="view"
        options={VIEWS}
        value={importView.previewing ? 'preview' : 'grid'}
        onChange={(view) => (view === 'grid' ? importView.toGrid() : importView.open())}
      />
    {/if}
  </div>
  <div class="flex min-w-0 items-center justify-end gap-1">
    {#if scan && !importView.previewing && !layout.wide}
      <Button
        size="tiny"
        variant="ghost"
        color="secondary"
        title={hint('Select every new photo', 'importSelectAll')}
        onclick={scan.selectAll}
      >
        Select all
      </Button>
      <Button
        size="tiny"
        variant="ghost"
        color="secondary"
        title={hint('Leave out every photo', 'importSelectNone')}
        disabled={scan.chosen.length === 0}
        onclick={scan.selection.clear}
      >
        Select none
      </Button>
    {/if}
    {#if run?.active}
      <Button
        size="tiny"
        variant="ghost"
        color="secondary"
        class="touch:h-11 touch:px-3"
        onclick={importModule.leave}
      >
        Import more files
      </Button>
    {/if}
    {#if (scan && !importView.previewing) || run}
      <GridSizeButtons />
    {/if}
  </div>
</header>
