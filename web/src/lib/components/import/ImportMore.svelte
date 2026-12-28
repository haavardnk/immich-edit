<script lang="ts">
  import ImportFilters from '#lib/components/import/ImportFilters.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import type { DayGroup } from '#lib/browse/dayGroups.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { Button } from '@immich/ui';
  import type { Snippet } from 'svelte';

  let {
    scan,
    days,
    trigger
  }: {
    scan: CardScan;
    days: readonly DayGroup[];
    trigger: Snippet<[Record<string, unknown>]>;
  } = $props();

  let open = $state(false);
</script>

{#snippet pick(label: string, disabled: boolean, run: () => void)}
  <Button
    size="small"
    variant="ghost"
    color="secondary"
    fullWidth
    class="h-11 justify-start px-2 text-label"
    {disabled}
    onclick={() => {
      run();
      open = false;
    }}
  >
    {label}
  </Button>
{/snippet}

<Popover
  {open}
  onOpenChange={(next) => (open = next)}
  appearance="panel"
  title="Show and select"
  sheetClass="mx-auto flex w-full max-w-lg flex-col gap-4 px-2 py-3"
  {trigger}
>
  <ImportFilters {days} {scan} onDay={() => (open = false)} />
  <section aria-labelledby="import-selection">
    <h2 id="import-selection" class="section-label mb-1 px-2 text-dark/65">Selection</h2>
    {@render pick('Select all', false, scan.selectAll)}
    {@render pick('Select none', scan.chosen.length === 0, scan.selection.clear)}
  </section>
</Popover>
