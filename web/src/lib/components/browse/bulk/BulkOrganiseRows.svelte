<script lang="ts">
  import MenuGroup from '#lib/components/MenuGroup.svelte';
  import MenuSeparator from '#lib/components/MenuSeparator.svelte';
  import BulkActionRow from '#lib/components/browse/bulk/BulkActionRow.svelte';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkOrganise, type BulkPickerRow } from '#lib/browse/bulk/bulkOrganise.svelte.ts';
  import type { Snippet } from 'svelte';

  let {
    onPick,
    flyout
  }: {
    onPick: (action: BulkMenuAction) => void;
    flyout: Snippet<[BulkPickerRow]>;
  } = $props();
</script>

<MenuGroup label="Organise">
  {@render flyout(bulkOrganise.albums)}
  {@render flyout(bulkOrganise.tags)}
  {#if bulkOrganise.remove}
    <MenuSeparator />
    <BulkActionRow action={bulkOrganise.remove} {onPick} />
  {/if}
</MenuGroup>
