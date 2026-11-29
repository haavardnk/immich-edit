<script lang="ts">
  import MenuGroup from '#lib/components/MenuGroup.svelte';
  import MenuSeparator from '#lib/components/MenuSeparator.svelte';
  import BulkActionRow from '#lib/components/browse/bulk/BulkActionRow.svelte';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkMetadata } from '#lib/browse/bulk/bulkMetadata.svelte.ts';
  import type { Snippet } from 'svelte';

  let { location, onPick }: { location: Snippet; onPick: (action: BulkMenuAction) => void } =
    $props();
</script>

<MenuGroup label="Metadata">
  <BulkActionRow action={bulkMetadata.captureTime} {onPick} />
  <BulkActionRow action={bulkMetadata.description} {onPick} />
  {@render location()}
  {#if bulkMetadata.copy || bulkMetadata.paste}
    <MenuSeparator />
  {/if}
  {#if bulkMetadata.copy}
    <BulkActionRow action={bulkMetadata.copy} {onPick} />
  {/if}
  {#if bulkMetadata.paste}
    <BulkActionRow action={bulkMetadata.paste} {onPick} />
  {/if}
</MenuGroup>
