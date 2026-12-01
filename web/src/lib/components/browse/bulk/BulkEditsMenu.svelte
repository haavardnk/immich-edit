<script lang="ts">
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import MenuFlyout from '#lib/components/MenuFlyout.svelte';
  import BulkApplyPreset from '#lib/components/browse/bulk/BulkApplyPreset.svelte';
  import BulkEditsRows from '#lib/components/browse/bulk/BulkEditsRows.svelte';
  import BulkFlyoutSheet from '#lib/components/browse/bulk/BulkFlyoutSheet.svelte';
  import BulkMenu from '#lib/components/browse/bulk/BulkMenu.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { bulkEdits } from '#lib/browse/bulk/bulkEdits.svelte.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkMenubar } from '#lib/browse/bulk/bulkMenubar.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { selection } from '#lib/stores/selection.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { mdiTuneVariant } from '@mdi/js';

  let menu = $state<HTMLElement | null>(null);

  const apply = $derived(bulkEdits.applyPreset);
  const blocked = $derived(bulkScope.blocked('develop'));

  function pick(action: BulkMenuAction): void {
    bulkMenubar.close();
    action.run();
  }
</script>

{#snippet body()}
  <BulkApplyPreset onApplied={() => bulkMenubar.close()} />
{/snippet}

{#snippet edits()}
  <BulkMenu
    label="Edits"
    icon={mdiTuneVariant}
    disabled={bulkScope.selectingAll}
    {blocked}
    canOpen={() => bulkActions.explain('develop')}
  >
    <div bind:this={menu}>
      <BulkEditsRows onPick={pick}>
        {#snippet preset()}
          <MenuFlyout
            open={bulkMenubar.flyout === 'preset'}
            onOpenChange={(next) => bulkMenubar.setFlyout('preset', next)}
            onDismiss={() => bulkMenubar.setMenu('Edits', false)}
            icon={apply.icon}
            label={apply.label}
            disabled={apply.disabled}
            title={apply.title}
            subtitle={countOf(selection.count, 'photo')}
            appearance="panel"
            contentClass="flex w-80 flex-col"
            customAnchor={menu}
          >
            {@render body()}
          </MenuFlyout>
        {/snippet}
      </BulkEditsRows>
    </div>
  </BulkMenu>
{/snippet}

{#if layout.mode === 'touch'}
  {@render edits()}
{:else}
  <DisabledReason locked={blocked} reason={bulkScope.reason('develop')} class="flex shrink-0">
    {@render edits()}
  </DisabledReason>
{/if}

<BulkFlyoutSheet name="preset" title={apply.title} picker>
  {@render body()}
</BulkFlyoutSheet>
