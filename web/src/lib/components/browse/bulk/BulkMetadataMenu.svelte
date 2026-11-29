<script lang="ts">
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import BulkLocationMenu from '#lib/components/browse/bulk/BulkLocationMenu.svelte';
  import BulkMenu from '#lib/components/browse/bulk/BulkMenu.svelte';
  import BulkMetadataRows from '#lib/components/browse/bulk/BulkMetadataRows.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkMetadata } from '#lib/browse/bulk/bulkMetadata.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { Icon } from '@immich/ui';
  import { mdiChevronRight, mdiFileDocumentEditOutline } from '@mdi/js';

  let open = $state(false);
  let locating = $state(false);

  const shared = $derived(!bulkScope.allOwned);

  function setOpen(next: boolean): void {
    if (next && !bulkActions.ownedOrExplain()) return;
    if (!next) locating = false;
    open = next;
  }

  function pick(action: BulkMenuAction): void {
    setOpen(false);
    action.run();
  }
</script>

<DisabledReason locked={shared} reason={bulkScope.notOwnedReason} class="flex shrink-0">
  <BulkMenu
    {open}
    onOpenChange={setOpen}
    label="Metadata"
    icon={mdiFileDocumentEditOutline}
    disabled={bulkActions.metaBusy || shared}
  >
    <BulkMetadataRows onPick={pick}>
      {#snippet location()}
        {@const row = bulkMetadata.location}
        <BulkLocationMenu
          open={locating}
          onOpenChange={(next) => (locating = next)}
          onDone={() => setOpen(false)}
        >
          {#snippet trigger(props)}
            <MenuRow
              {...props}
              icon={row.icon}
              label={row.label}
              aria-label={row.label}
              pressed={locating}
              disabled={row.disabled}
            >
              <Icon
                icon={mdiChevronRight}
                size="14px"
                class="shrink-0 opacity-70"
                aria-hidden="true"
              />
            </MenuRow>
          {/snippet}
        </BulkLocationMenu>
      {/snippet}
    </BulkMetadataRows>
  </BulkMenu>
</DisabledReason>
