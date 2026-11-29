<script lang="ts">
  import Popover from '#lib/components/Popover.svelte';
  import BulkLocationRows from '#lib/components/browse/bulk/BulkLocationRows.svelte';
  import type { Snippet } from 'svelte';

  let {
    open,
    onOpenChange,
    onDone,
    trigger
  }: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    onDone?: () => void;
    trigger: Snippet<[Record<string, unknown>]>;
  } = $props();

  function finish(): void {
    onOpenChange(false);
    onDone?.();
  }
</script>

<Popover {open} anchor="right" align="start" {onOpenChange} contentClass="w-72 py-1" {trigger}>
  <BulkLocationRows onDone={finish} />
</Popover>
