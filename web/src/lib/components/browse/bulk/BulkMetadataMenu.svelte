<script lang="ts">
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import MenuFlyout from '#lib/components/MenuFlyout.svelte';
  import BulkFlyoutSheet from '#lib/components/browse/bulk/BulkFlyoutSheet.svelte';
  import BulkLocationRows from '#lib/components/browse/bulk/BulkLocationRows.svelte';
  import BulkMenu from '#lib/components/browse/bulk/BulkMenu.svelte';
  import BulkMetadataRows from '#lib/components/browse/bulk/BulkMetadataRows.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { bulkLocation } from '#lib/browse/bulk/bulkLocation.svelte.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkMenubar } from '#lib/browse/bulk/bulkMenubar.svelte.ts';
  import { bulkMetadata } from '#lib/browse/bulk/bulkMetadata.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { mdiFileDocumentEditOutline } from '@mdi/js';

  const blocked = $derived(bulkScope.blocked('metadata'));
  const row = $derived(bulkMetadata.location);
  const status = $derived(bulkLocation.status ?? countOf(bulkScope.targetCount, 'photo'));

  function pick(action: BulkMenuAction): void {
    bulkMenubar.close();
    action.run();
  }
</script>

{#snippet body()}
  <BulkLocationRows onDone={() => bulkMenubar.close()} />
{/snippet}

{#snippet menu()}
  <BulkMenu
    label="Metadata"
    icon={mdiFileDocumentEditOutline}
    disabled={bulkActions.metaBusy}
    {blocked}
    canOpen={() => bulkActions.explain('metadata')}
  >
    <BulkMetadataRows onPick={pick}>
      {#snippet location()}
        <MenuFlyout
          open={bulkMenubar.flyout === 'location'}
          onOpenChange={(next) => bulkMenubar.setFlyout('location', next)}
          onDismiss={() => bulkMenubar.setMenu('Metadata', false)}
          icon={row.icon}
          label={row.label}
          disabled={row.disabled}
          title={row.title}
          subtitle={status}
          contentClass="w-72 pb-1"
        >
          {@render body()}
        </MenuFlyout>
      {/snippet}
    </BulkMetadataRows>
  </BulkMenu>
{/snippet}

{#if layout.mode === 'touch'}
  {@render menu()}
{:else}
  <DisabledReason locked={blocked} reason={bulkScope.reason('metadata')} class="flex shrink-0">
    {@render menu()}
  </DisabledReason>
{/if}

<BulkFlyoutSheet name="location" title={row.title} subtitle={status}>
  {@render body()}
</BulkFlyoutSheet>
