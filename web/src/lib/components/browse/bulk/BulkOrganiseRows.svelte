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
  import { Icon } from '@immich/ui';
  import { mdiChevronRight } from '@mdi/js';
  import type { Snippet } from 'svelte';

  let {
    onPicker,
    onPick,
    onLocked,
    flyout
  }: {
    onPicker?: (picker: BulkPicker) => void;
    onPick: (action: BulkMenuAction) => void;
    onLocked?: () => void;
    flyout?: Snippet<[BulkPickerRow]>;
  } = $props();

  const shared = $derived(!bulkScope.allOwned);

  function choose(row: BulkPickerRow): void {
    if (row.ownerOnly && !bulkActions.ownedOrExplain()) onLocked?.();
    else onPicker?.(row.picker);
  }
</script>

{#snippet picker(row: BulkPickerRow)}
  {@const locked = row.ownerOnly && shared}
  {#if flyout}
    {@render flyout(row)}
  {:else}
    <MenuRow
      icon={row.icon}
      label={row.label}
      aria-label={row.label}
      class={locked ? 'opacity-50' : ''}
      aria-disabled={locked || undefined}
      disabled={row.disabled}
      onclick={() => choose(row)}
    >
      <Icon icon={mdiChevronRight} size="14px" class="shrink-0 opacity-70" aria-hidden="true" />
    </MenuRow>
  {/if}
{/snippet}

<MenuGroup label="Organise">
  {@render picker(bulkOrganise.albums)}
  {@render picker(bulkOrganise.tags)}
  {#if bulkOrganise.remove}
    <MenuSeparator />
    <BulkActionRow action={bulkOrganise.remove} {onPick} />
  {/if}
</MenuGroup>
