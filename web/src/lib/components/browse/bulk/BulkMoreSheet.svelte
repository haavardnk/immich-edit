<script lang="ts">
  import MenuRow from '#lib/components/MenuRow.svelte';
  import BulkActionRow from '#lib/components/browse/bulk/BulkActionRow.svelte';
  import BulkEditsRows from '#lib/components/browse/bulk/BulkEditsRows.svelte';
  import BulkOrganiseRows from '#lib/components/browse/bulk/BulkOrganiseRows.svelte';
  import ActionSheet from '#lib/components/sheet/ActionSheet.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { bulkEdits } from '#lib/browse/bulk/bulkEdits.svelte.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkOrganise, type BulkPicker } from '#lib/browse/bulk/bulkOrganise.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { compare } from '#lib/stores/compare.svelte.ts';
  import { mdiFileDocumentEditOutline, mdiTrashCanOutline } from '@mdi/js';

  let {
    open,
    onOpenChange,
    onPick
  }: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    onPick: (sheet: BulkPicker | 'metadata' | 'preset') => void;
  } = $props();

  const scope = bulkScope;
  const actions = bulkActions;
  const empty = $derived(scope.count === 0);
  const busy = $derived(empty || actions.metaBusy);
  const shared = $derived(!scope.allOwned);

  function run(action: BulkMenuAction): void {
    action.run();
  }

  function metadata(): void {
    if (actions.ownedOrExplain()) onPick('metadata');
  }
</script>

<ActionSheet {open} {onOpenChange} title="More actions">
  <BulkOrganiseRows onPicker={onPick} onPick={run} />
  <MenuRow
    icon={mdiFileDocumentEditOutline}
    label="Metadata"
    class={shared ? 'opacity-50' : ''}
    aria-disabled={shared || undefined}
    disabled={busy}
    onclick={metadata}
  />
  <BulkEditsRows onPick={run}>
    {#snippet preset()}
      <MenuRow
        icon={bulkEdits.applyPreset.icon}
        label={bulkEdits.applyPreset.label}
        disabled={bulkEdits.applyPreset.disabled}
        onclick={() => onPick('preset')}
      />
    {/snippet}
  </BulkEditsRows>
  <BulkActionRow action={bulkOrganise.compare} onPick={run} />
  {#if compare.surveyAvailable}
    <BulkActionRow action={bulkOrganise.survey} onPick={run} />
  {/if}
  <MenuRow
    icon={mdiTrashCanOutline}
    label="Move to trash"
    class="text-red-400 {scope.trashReason ? 'opacity-50' : ''}"
    aria-disabled={scope.trashReason !== null || undefined}
    disabled={busy}
    onclick={actions.trash}
  >
    {#if scope.trashReason && !empty}
      <span class="shrink-0 text-label text-dark/65">Owner only</span>
    {/if}
  </MenuRow>
</ActionSheet>
