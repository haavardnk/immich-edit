<script lang="ts">
  import SegmentedChoice from '#lib/components/settings/SegmentedChoice.svelte';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { cardViews } from '#lib/import/views.ts';

  let { scan, fill = false }: { scan: CardScan; fill?: boolean } = $props();

  const options = $derived(
    cardViews(scan).map(({ value, label, count }) => ({
      value,
      label: value === 'all' ? label : `${label} ${count}`
    }))
  );
</script>

<SegmentedChoice
  label="Show"
  appearance="view"
  {fill}
  {options}
  value={scan.view}
  onChange={(view) => (scan.view = view)}
/>
