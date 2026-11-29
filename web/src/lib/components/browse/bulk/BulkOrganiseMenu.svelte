<script lang="ts">
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkMenubar } from '#lib/browse/bulk/bulkMenubar.svelte.ts';
  import type { BulkPicker, BulkPickerRow } from '#lib/browse/bulk/bulkOrganise.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import MenuFlyout from '#lib/components/MenuFlyout.svelte';
  import BulkAlbumPicker from '#lib/components/browse/bulk/BulkAlbumPicker.svelte';
  import BulkMenu from '#lib/components/browse/bulk/BulkMenu.svelte';
  import BulkOrganiseRows from '#lib/components/browse/bulk/BulkOrganiseRows.svelte';
  import BulkTagPicker from '#lib/components/browse/bulk/BulkTagPicker.svelte';
  import { countOf } from '#lib/utils/plural.ts';
  import { mdiArchiveOutline } from '@mdi/js';

  let menu = $state<HTMLElement | null>(null);

  function flyoutChange(picker: BulkPicker): (open: boolean) => void {
    return (next) => bulkMenubar.setFlyout(picker, next);
  }

  function locked(): void {
    bulkActions.ownedOrExplain();
    bulkMenubar.close();
  }

  function pick(action: BulkMenuAction): void {
    bulkMenubar.close();
    action.run();
  }
</script>

<BulkMenu label="Organise" icon={mdiArchiveOutline} disabled={bulkScope.selectingAll}>
  <div bind:this={menu}>
    <BulkOrganiseRows onPick={pick}>
      {#snippet flyout(row: BulkPickerRow)}
        <MenuFlyout
          open={bulkMenubar.flyout === row.picker}
          onOpenChange={flyoutChange(row.picker)}
          onDismiss={() => bulkMenubar.setMenu('Organise', false)}
          icon={row.icon}
          label={row.label}
          disabled={row.disabled}
          locked={row.ownerOnly && !bulkScope.allOwned}
          onLocked={locked}
          title={row.title}
          subtitle={countOf(bulkScope.sources.length, 'photo')}
          appearance="panel"
          contentClass="flex w-80 flex-col"
          customAnchor={menu}
        >
          {#if row.picker === 'albums'}
            <BulkAlbumPicker onDone={() => bulkMenubar.close()} />
          {:else}
            <BulkTagPicker onDone={() => bulkMenubar.close()} />
          {/if}
        </MenuFlyout>
      {/snippet}
    </BulkOrganiseRows>
  </div>
</BulkMenu>
