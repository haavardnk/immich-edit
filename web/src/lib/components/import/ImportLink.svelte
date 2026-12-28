<script lang="ts">
  import { openImport } from '#lib/commands/import.ts';
  import { Button } from '@immich/ui';

  let {
    class: className,
    color = 'secondary'
  }: { class?: string; color?: 'primary' | 'secondary' } = $props();
</script>

<Button
  size="small"
  variant="ghost"
  {color}
  class={className}
  leadingIcon={openImport.icon}
  title="Import photos and videos"
  href="/import"
>
  Import
</Button>
