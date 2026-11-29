<script lang="ts">
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { ROOMY_TEXT } from '#lib/browse/bulk/bulkBarFit.ts';
  import {
    BULK_EXPORT_BUTTON,
    BULK_EXPORT_PANEL,
    bulkExportDock
  } from '#lib/browse/bulk/bulkExportDock.svelte.ts';
  import { NOT_OWNER_TRASH } from '#lib/browse/bulk/bulkMarks.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { Button, Icon, IconButton } from '@immich/ui';
  import { mdiExportVariant, mdiTrashCanOutline } from '@mdi/js';

  const scope = bulkScope;
  const actions = bulkActions;
  const photos = $derived(scope.targetCount === 1 ? 'this photo' : 'selected photos');
  const exporting = $derived(bulkExportDock.open);
</script>

<Button
  id={BULK_EXPORT_BUTTON}
  size="small"
  variant={exporting ? 'ghost' : 'filled'}
  color="primary"
  class="shrink-0 gap-1.5 px-3 {exporting ? 'bg-primary/10' : ''}"
  title={hint('Export selected photos', 'openExport')}
  aria-label="Export selected photos"
  aria-expanded={exporting}
  aria-controls={exporting ? BULK_EXPORT_PANEL : undefined}
  disabled={scope.count === 0 || scope.selectingAll}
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
