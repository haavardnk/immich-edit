<script lang="ts">
  import type { Job } from '#lib/api/jobs.ts';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import BulkApplyPreset from '#lib/components/browse/bulk/BulkApplyPreset.svelte';
  import BulkEditsRows from '#lib/components/browse/bulk/BulkEditsRows.svelte';
  import BulkMenu from '#lib/components/browse/bulk/BulkMenu.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { bulkEdits } from '#lib/browse/bulk/bulkEdits.svelte.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { jobs } from '#lib/stores/jobs.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Icon } from '@immich/ui';
  import { mdiChevronRight, mdiTuneVariant } from '@mdi/js';

  let open = $state(false);
  let flyout = $state(false);
  let sheet = $state(false);
  let menu = $state<HTMLElement | null>(null);
  let queued = false;

  const apply = $derived(bulkEdits.applyPreset);
  const touch = $derived(layout.mode === 'touch');

  function setOpen(next: boolean): void {
    if (!next) flyout = false;
    open = next;
    if (next) return;
    sheet = queued;
    queued = false;
  }

  function pick(action: BulkMenuAction): void {
    setOpen(false);
    action.run();
  }

  function applied(job: Job): void {
    setOpen(false);
    sheet = false;
    jobs.showJob(job.id);
  }
</script>

{#snippet presetRow(props: Record<string, unknown>)}
  <MenuRow
    {...props}
    icon={apply.icon}
    label={apply.label}
    aria-label={apply.label}
    pressed={touch ? undefined : flyout}
    disabled={apply.disabled}
  >
    <Icon icon={mdiChevronRight} size="14px" class="shrink-0 opacity-70" aria-hidden="true" />
  </MenuRow>
{/snippet}

<BulkMenu
  {open}
  onOpenChange={setOpen}
  label="Edits"
  icon={mdiTuneVariant}
  contentClass="w-72 py-1"
  disabled={bulkScope.selectingAll}
>
  <div bind:this={menu}>
    <BulkEditsRows onPick={pick}>
      {#snippet preset()}
        {#if touch}
          {@render presetRow({ onclick: () => (queued = true) })}
        {:else}
          <Popover
            open={flyout}
            anchor="right"
            align="start"
            appearance="panel"
            contentClass="w-80"
            customAnchor={menu}
            onOpenChange={(next) => (flyout = next)}
            trigger={presetRow}
          >
            <BulkApplyPreset onApplied={applied} />
          </Popover>
        {/if}
      {/snippet}
    </BulkEditsRows>
  </div>
</BulkMenu>

{#if touch}
  <Popover
    open={sheet}
    onOpenChange={(next) => (sheet = next)}
    appearance="panel"
    title={apply.title}
    subtitle={countOf(bulkScope.targetCount, 'photo')}
    sheetClass="pb-3"
  >
    <BulkApplyPreset onApplied={applied} />
  </Popover>
{/if}
