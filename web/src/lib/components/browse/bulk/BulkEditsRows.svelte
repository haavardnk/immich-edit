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
  <BulkActionRow action={bulkEdits.copy} {onPick} />
  <BulkActionRow action={bulkEdits.paste} {onPick} />
  <BulkActionRow action={bulkEdits.pasteOnly} {onPick} />
  <MenuSeparator />
  <BulkActionRow action={bulkEdits.reset} {onPick} />
  <MenuSeparator />
  <BulkActionRow action={bulkEdits.copies} {onPick} />
</MenuGroup>
