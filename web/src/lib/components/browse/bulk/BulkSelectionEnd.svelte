<script lang="ts">
  import { ROOMY_TEXT } from '#lib/browse/bulk/bulkBarFit.ts';
  import {
    BULK_EXPORT_BUTTON,
    BULK_EXPORT_PANEL,
    bulkExportDock
  } from '#lib/browse/bulk/bulkExportDock.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiExportVariant } from '@mdi/js';

  const scope = bulkScope;
  const exporting = $derived(bulkExportDock.open);
</script>

<Button
  id={BULK_EXPORT_BUTTON}
  size="small"
  variant="ghost"
  color={exporting ? 'primary' : 'secondary'}
  class="shrink-0 gap-1.5 px-2 {exporting ? 'bg-primary/10' : ''}"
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
