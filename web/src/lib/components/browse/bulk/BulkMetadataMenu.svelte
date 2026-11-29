<script lang="ts">
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import MenuFlyout from '#lib/components/MenuFlyout.svelte';
  import BulkLocationRows from '#lib/components/browse/bulk/BulkLocationRows.svelte';
  import BulkMenu from '#lib/components/browse/bulk/BulkMenu.svelte';
  import BulkMetadataRows from '#lib/components/browse/bulk/BulkMetadataRows.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkMenubar } from '#lib/browse/bulk/bulkMenubar.svelte.ts';
  import { bulkMetadata } from '#lib/browse/bulk/bulkMetadata.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { mdiFileDocumentEditOutline } from '@mdi/js';

  const shared = $derived(!bulkScope.allOwned);

  function pick(action: BulkMenuAction): void {
    bulkMenubar.close();
    action.run();
  }
</script>

<DisabledReason locked={shared} reason={bulkScope.notOwnedReason} class="flex shrink-0">
  <BulkMenu
    label="Metadata"
    icon={mdiFileDocumentEditOutline}
    disabled={bulkActions.metaBusy || shared}
    canOpen={bulkActions.ownedOrExplain}
  >
    <BulkMetadataRows onPick={pick}>
      {#snippet location()}
        {@const row = bulkMetadata.location}
        <MenuFlyout
          open={bulkMenubar.flyout === 'location'}
          onOpenChange={(next) => bulkMenubar.setFlyout('location', next)}
          onDismiss={() => bulkMenubar.setMenu('Metadata', false)}
          icon={row.icon}
          label={row.label}
          disabled={row.disabled}
          contentClass="w-72 py-1"
        >
          <BulkLocationRows onDone={() => bulkMenubar.close()} />
        </MenuFlyout>
      {/snippet}
    </BulkMetadataRows>
  </BulkMenu>
</DisabledReason>
