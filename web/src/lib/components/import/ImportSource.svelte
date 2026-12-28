<script lang="ts">
  import ImportFilters from '#lib/components/import/ImportFilters.svelte';
  import PanelResize from '#lib/components/shell/PanelResize.svelte';
  import type { DayGroup } from '#lib/browse/dayGroups.ts';
  import { chooseFolder } from '#lib/import/pick.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { sourcePanel } from '#lib/import/panels.svelte.ts';
  import { cardViews } from '#lib/import/views.ts';
  import { fmtSize } from '#lib/utils/exif.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiSd } from '@mdi/js';

  let {
    name,
    total,
    size,
    days,
    scan = null
  }: {
    name: string;
    total: number;
    size: number;
    days: readonly DayGroup[];
    scan?: CardScan | null;
  } = $props();
</script>

<aside aria-label="Source" class="relative min-h-0 border-r border-hairline bg-light-50">
  <PanelResize panel={sourcePanel} label="Resize source" side="right" />
  <div class="flex h-full flex-col gap-4 overflow-y-auto px-2 py-2">
    <div class="flex items-center gap-2 rounded-lg bg-ghost py-2 pr-1 pl-2.5">
      <Icon icon={mdiSd} size="20px" class="shrink-0 text-primary" aria-hidden="true" />
      <div class="min-w-0 flex-1">
        <p class="truncate text-xs font-semibold text-light-950">{name}</p>
        <p class="text-micro text-dark/65">
          {countOf(total, 'item')}{size > 0 ? ` · ${fmtSize(size)}` : ''}
        </p>
      </div>
      {#if scan}
        <Button
          size="tiny"
          variant="ghost"
          class="px-1.5"
          disabled={importModule.opening}
          onclick={() => void importModule.open(chooseFolder())}
        >
          Change
        </Button>
      {/if}
    </div>

    {#if scan}
      <section aria-labelledby="import-show">
        <h2 id="import-show" class="section-label mb-1 px-2 text-dark/65">Show</h2>
        {#each cardViews(scan) as view (view.value)}
          {@const pressed = scan.view === view.value}
          <Button
            size="tiny"
            variant="ghost"
            color={pressed ? 'primary' : 'secondary'}
            fullWidth
            class="h-7 justify-start gap-2 px-2 text-xs {pressed ? 'bg-primary/15' : ''}"
            aria-pressed={pressed}
            onclick={() => (scan.view = view.value)}
          >
            <Icon icon={view.icon} size="14px" class="shrink-0" aria-hidden="true" />
            <span class="min-w-0 flex-1 truncate text-left">{view.label}</span>
            <span class="text-caption font-normal text-dark/65 tabular-nums">{view.count}</span>
          </Button>
        {/each}
      </section>
    {/if}
    <ImportFilters {days} {scan} />
  </div>
</aside>
