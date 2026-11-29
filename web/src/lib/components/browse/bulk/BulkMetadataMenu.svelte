<script lang="ts">
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import BulkLocationMenu from '#lib/components/browse/bulk/BulkLocationMenu.svelte';
  import BulkLocationRows from '#lib/components/browse/bulk/BulkLocationRows.svelte';
  import BulkMenu from '#lib/components/browse/bulk/BulkMenu.svelte';
  import BulkMetadataRows from '#lib/components/browse/bulk/BulkMetadataRows.svelte';
  import ActionSheet from '#lib/components/sheet/ActionSheet.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkMetadata } from '#lib/browse/bulk/bulkMetadata.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { Icon } from '@immich/ui';
  import { mdiChevronRight, mdiFileDocumentEditOutline } from '@mdi/js';

  let open = $state(false);
  let locating = $state(false);
  let queued = false;

  const shared = $derived(!bulkScope.allOwned);
  const touch = $derived(layout.mode === 'touch');
  const row = $derived(bulkMetadata.location);

  function setOpen(next: boolean): void {
    if (next && !bulkActions.ownedOrExplain()) return;
    open = next;
    if (next) return;
    locating = touch && queued;
    queued = false;
  }

  function pick(action: BulkMenuAction): void {
    setOpen(false);
    action.run();
  }
</script>

{#snippet locationRow(props: Record<string, unknown>)}
  <MenuRow
    {...props}
    icon={row.icon}
    label={row.label}
    aria-label={row.label}
    pressed={touch ? undefined : locating}
    disabled={row.disabled}
  >
    <Icon icon={mdiChevronRight} size="14px" class="shrink-0 opacity-70" aria-hidden="true" />
  </MenuRow>
{/snippet}

{#snippet menu()}
  <BulkMenu
    {open}
    onOpenChange={setOpen}
    label="Metadata"
    icon={mdiFileDocumentEditOutline}
    disabled={bulkActions.metaBusy}
    blocked={shared}
  >
    <BulkMetadataRows onPick={pick}>
      {#snippet location()}
        {#if touch}
          {@render locationRow({ onclick: () => (queued = true) })}
        {:else}
          <BulkLocationMenu
            open={locating}
            onOpenChange={(next) => (locating = next)}
            onDone={() => setOpen(false)}
            trigger={locationRow}
          />
        {/if}
      {/snippet}
    </BulkMetadataRows>
  </BulkMenu>
{/snippet}

{#if touch}
  {@render menu()}
{:else}
  <DisabledReason locked={shared} reason={bulkScope.notOwnedReason} class="flex shrink-0">
    {@render menu()}
  </DisabledReason>
{/if}

{#if touch}
  <ActionSheet
    open={locating}
    onOpenChange={(next) => (locating = next)}
    title={row.title}
    caption
    subtitle={countOf(bulkScope.targetCount, 'photo')}
  >
    <BulkLocationRows onDone={() => (locating = false)} />
  </ActionSheet>
{/if}
