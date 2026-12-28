<script lang="ts">
  import ImportOptions from '#lib/components/import/ImportOptions.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import type { ImportItem } from '#lib/import/shots.ts';
  import { Button } from '@immich/ui';
  import { mdiTuneVariant } from '@mdi/js';

  let { example }: { example: ImportItem | null } = $props();

  let open = $state(false);
</script>

<Popover
  {open}
  onOpenChange={(next) => (open = next)}
  appearance="panel"
  title="Import options"
  sheetClass="mx-auto flex w-full max-w-lg flex-col gap-4 px-4 py-3"
>
  {#snippet trigger(props)}
    <Button
      variant="ghost"
      color="secondary"
      shape="round"
      class="h-11 shrink-0 gap-2 bg-light-200 px-4 font-semibold"
      leadingIcon={mdiTuneVariant}
      {...props}
    >
      Options
    </Button>
  {/snippet}
  <ImportOptions {example} />
</Popover>
