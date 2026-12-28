<script lang="ts">
  import { importBlocked } from '#lib/import/checks.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { Button } from '@immich/ui';

  let {
    scan,
    round = false,
    icon,
    class: className
  }: { scan: CardScan; round?: boolean; icon?: string; class: string } = $props();

  const count = $derived(scan.chosen.length);
</script>

<Button
  size="small"
  shape={round ? 'round' : undefined}
  leadingIcon={icon}
  class={className}
  loading={importModule.starting}
  disabled={importBlocked(scan)}
  onclick={() => void importModule.start()}
>
  {count === 0 ? 'Import' : `Import ${count}`}
</Button>
