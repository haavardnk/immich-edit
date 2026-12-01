<script lang="ts">
  import { lockedAria } from '#lib/actions/lockedAria.ts';
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { ROOMY_TEXT } from '#lib/browse/bulk/bulkBarFit.ts';
  import {
    BULK_EXPORT_BUTTON,
    BULK_EXPORT_PANEL,
    bulkExportDock
  } from '#lib/browse/bulk/bulkExportDock.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import TouchBulkExportSheet from '#lib/components/browse/bulk/TouchBulkExportSheet.svelte';
  import { presence } from '#lib/components/sheet/presence.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button, Icon, IconButton } from '@immich/ui';
  import { mdiExportVariant } from '@mdi/js';

  const scope = bulkScope;
  const exporting = $derived(bulkExportDock.open);
  const blocked = $derived(scope.count === 0 || scope.selectingAll);
  const refused = $derived(scope.blocked('export'));

  let sheetOpen = $state(false);
  const sheet = presence(() => sheetOpen);
</script>

{#if layout.mode === 'touch'}
  <IconButton
    size="medium"
    variant="ghost"
    color="secondary"
    shape="round"
    class="size-11 shrink-0 transition-opacity duration-fast {refused ? 'opacity-50' : ''}"
    icon={mdiExportVariant}
    title={hint('Export selected photos', 'openExport')}
    aria-label="Export selected photos"
    aria-haspopup="dialog"
    aria-expanded={sheetOpen}
    {@attach lockedAria(refused)}
    disabled={blocked}
    onclick={() => (sheetOpen = bulkActions.explain('export'))}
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
  <DisabledReason locked={refused} reason={scope.reason('export')} class="flex shrink-0">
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
      disabled={blocked || refused}
      onclick={bulkExportDock.toggle}
    >
      <Icon icon={mdiExportVariant} size="16px" class="shrink-0" aria-hidden="true" />
      <span class={ROOMY_TEXT}>Export</span>
    </Button>
  </DisabledReason>
{/if}
