<script lang="ts">
  import GridSizeButtons from '#lib/components/browse/GridSizeButtons.svelte';
  import SegmentedChoice from '#lib/components/settings/SegmentedChoice.svelte';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { mediaText } from '#lib/import/shots.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { fmtSize } from '#lib/utils/exif.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button, IconButton } from '@immich/ui';
  import { mdiClose, mdiImageOutline, mdiViewGridOutline } from '@mdi/js';

  const VIEWS = [
    { value: 'grid', label: 'Grid', icon: mdiViewGridOutline },
    { value: 'preview', label: 'Preview', icon: mdiImageOutline }
  ] as const;

  const scan = $derived(importModule.scan);
  const run = $derived(importModule.run);
  const title = $derived(
    !run
      ? 'Import'
      : run.settled
        ? run.job?.status === 'cancelled'
          ? 'Import stopped'
          : 'Import finished'
        : run.active
          ? 'Importing'
          : 'Import'
  );
  const text = $derived.by(() => {
    if (scan) {
      const size = fmtSize(scan.chosenSize);
      const chosen = `${scan.chosen.length} of ${scan.total} selected`;
      return size ? `${chosen} · ${size}` : chosen;
    }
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
      icon={mdiClose}
      title={hint('Close', 'importClose')}
      aria-label="Close"
      onclick={importView.close}
    />
    <h1 class="shrink-0 text-body font-semibold text-light-950">{title}</h1>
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
    {#if scan && !importView.previewing}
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
      <Button size="tiny" variant="ghost" color="secondary" onclick={importModule.leave}>
        Import more files
      </Button>
    {/if}
    {#if (scan && !importView.previewing) || run}
      <GridSizeButtons />
    {/if}
  </div>
</header>
