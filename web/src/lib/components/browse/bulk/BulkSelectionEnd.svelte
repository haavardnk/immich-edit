<script lang="ts">
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { ROOMY_TEXT } from '#lib/browse/bulk/bulkBarFit.ts';
  import {
    BULK_EXPORT_BUTTON,
    BULK_EXPORT_PANEL,
    bulkExportDock
  } from '#lib/browse/bulk/bulkExportDock.svelte.ts';
  import { NOT_OWNER_TRASH } from '#lib/browse/bulk/bulkMarks.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import TouchBulkExportSheet from '#lib/components/browse/bulk/TouchBulkExportSheet.svelte';
  import { presence } from '#lib/components/sheet/presence.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button, Icon, IconButton } from '@immich/ui';
  import { mdiExportVariant, mdiTrashCanOutline } from '@mdi/js';

  const scope = bulkScope;
  const actions = bulkActions;
  const photos = $derived(scope.targetCount === 1 ? 'this photo' : 'selected photos');
  const touch = $derived(layout.mode === 'touch');
  const exportBlocked = $derived(scope.count === 0 || scope.selectingAll);

  let sheetOpen = $state(false);
  const sheet = presence(() => sheetOpen);
</script>

{#if touch}
  <IconButton
    size="medium"
    variant="ghost"
    color="secondary"
    shape="round"
    class="size-11 shrink-0"
    icon={mdiExportVariant}
    title={hint('Export selected photos', 'openExport')}
    aria-label="Export selected photos"
    aria-haspopup="dialog"
    aria-expanded={sheetOpen}
    disabled={exportBlocked}
    onclick={() => (sheetOpen = true)}
  />
  <IconButton
    size="medium"
    variant="ghost"
    color="danger"
    shape="round"
    class="size-11 shrink-0 {scope.trashable ? '' : 'opacity-50'}"
    icon={mdiTrashCanOutline}
    title={hint(`Move ${photos} to the Immich trash`, 'trash')}
    aria-label="Move to Immich trash"
    aria-disabled={!scope.trashable || undefined}
    disabled={actions.metaBusy}
    onclick={actions.trash}
  />
  {#if sheet.mounted}
    <TouchBulkExportSheet
      open={sheetOpen}
      title="Export {countOf(scope.targetCount, 'photo')}"
      onOpenChange={(next) => (sheetOpen = next)}
      onExited={sheet.exited}
    />
  {/if}
{:else}
  <Button
    id={BULK_EXPORT_BUTTON}
    size="small"
    variant={bulkExportDock.open ? 'ghost' : 'filled'}
    color="primary"
    class="shrink-0 gap-1.5 px-3 {bulkExportDock.open ? 'bg-primary/10' : ''}"
    title={hint('Export selected photos', 'openExport')}
    aria-label="Export selected photos"
    aria-expanded={bulkExportDock.open}
    aria-controls={bulkExportDock.open ? BULK_EXPORT_PANEL : undefined}
    disabled={exportBlocked}
    onclick={bulkExportDock.toggle}
  >
    <Icon icon={mdiExportVariant} size="16px" class="shrink-0" aria-hidden="true" />
    <span class={ROOMY_TEXT}>Export</span>
  </Button>
  <DisabledReason locked={!scope.trashable} reason={NOT_OWNER_TRASH} class="flex shrink-0">
    <IconButton
      size="small"
      variant="ghost"
      color="danger"
      icon={mdiTrashCanOutline}
      title={hint(`Move ${photos} to the Immich trash`, 'trash')}
      aria-label="Move to Immich trash"
      disabled={actions.metaBusy || !scope.trashable}
      onclick={actions.trash}
    />
  </DisabledReason>
{/if}
