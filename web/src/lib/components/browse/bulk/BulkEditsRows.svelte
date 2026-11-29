<script lang="ts">
  import MenuGroup from '#lib/components/MenuGroup.svelte';
  import MenuSeparator from '#lib/components/MenuSeparator.svelte';
  import BulkActionRow from '#lib/components/browse/bulk/BulkActionRow.svelte';
  import { bulkEdits } from '#lib/browse/bulk/bulkEdits.svelte.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import type { Snippet } from 'svelte';

  let { preset, onPick }: { preset: Snippet; onPick: (action: BulkMenuAction) => void } = $props();
</script>

<MenuGroup label="Edits">
  {@render preset()}
  {#if bulkEdits.copy}
    <BulkActionRow action={bulkEdits.copy} {onPick} />
  {/if}
  {#if bulkEdits.paste}
    <BulkActionRow action={bulkEdits.paste} {onPick} />
  {/if}
  {#if bulkEdits.pasteOnly}
    <BulkActionRow action={bulkEdits.pasteOnly} {onPick} />
  {/if}
  {#if bulkEdits.reset}
    <MenuSeparator />
    <BulkActionRow action={bulkEdits.reset} {onPick} />
  {/if}
  <MenuSeparator />
  <BulkActionRow action={bulkEdits.copies} {onPick} />
</MenuGroup>
