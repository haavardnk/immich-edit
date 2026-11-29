<script lang="ts">
  import MenuGroup from '#lib/components/MenuGroup.svelte';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import MenuSeparator from '#lib/components/MenuSeparator.svelte';
  import BulkActionRow from '#lib/components/browse/bulk/BulkActionRow.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import {
    bulkOrganise,
    type BulkPicker,
    type BulkPickerRow
  } from '#lib/browse/bulk/bulkOrganise.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';

  let {
    open = null,
    remove = true,
    onPicker,
    onPick,
    onLocked
  }: {
    open?: BulkPicker | null;
    remove?: boolean;
    onPicker: (picker: BulkPicker) => void;
    onPick: (action: BulkMenuAction) => void;
    onLocked?: () => void;
  } = $props();

  const shared = $derived(!bulkScope.allOwned);

  function choose(row: BulkPickerRow): void {
    if (row.ownerOnly && !bulkActions.ownedOrExplain()) onLocked?.();
    else onPicker(row.picker);
  }
</script>

{#snippet picker(row: BulkPickerRow)}
  {@const locked = row.ownerOnly && shared}
  <MenuRow
    icon={row.icon}
    label={row.label}
    aria-label={row.label}
    pressed={open === row.picker}
    class={locked ? 'opacity-50' : ''}
    aria-disabled={locked || undefined}
    disabled={row.disabled}
    onclick={() => choose(row)}
  />
{/snippet}

<MenuGroup label="Organise">
  {@render picker(bulkOrganise.albums)}
  {@render picker(bulkOrganise.tags)}
  {#if remove && bulkOrganise.remove}
    <MenuSeparator />
    <BulkActionRow action={bulkOrganise.remove} {onPick} />
  {/if}
</MenuGroup>
