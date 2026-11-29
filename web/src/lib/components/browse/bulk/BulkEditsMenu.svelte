<script lang="ts">
  import type { Job } from '#lib/api/jobs.ts';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import BulkApplyPreset from '#lib/components/browse/bulk/BulkApplyPreset.svelte';
  import BulkEditsRows from '#lib/components/browse/bulk/BulkEditsRows.svelte';
  import BulkMenu from '#lib/components/browse/bulk/BulkMenu.svelte';
  import { bulkEdits } from '#lib/browse/bulk/bulkEdits.svelte.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { jobs } from '#lib/stores/jobs.svelte.ts';
  import { Icon } from '@immich/ui';
  import { mdiChevronRight, mdiTuneVariant } from '@mdi/js';

  let open = $state(false);
  let flyout = $state(false);
  let menu = $state<HTMLElement | null>(null);

  const apply = $derived(bulkEdits.applyPreset);

  function setOpen(next: boolean): void {
    if (!next) flyout = false;
    open = next;
  }

  function pick(action: BulkMenuAction): void {
    setOpen(false);
    action.run();
  }

  function applied(job: Job): void {
    setOpen(false);
    jobs.showJob(job.id);
  }
</script>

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
        <Popover
          open={flyout}
          anchor="right"
          align="start"
          appearance="panel"
          contentClass="w-80"
          customAnchor={menu}
          onOpenChange={(next) => (flyout = next)}
        >
          {#snippet trigger(props)}
            <MenuRow
              {...props}
              icon={apply.icon}
              label={apply.label}
              aria-label={apply.label}
              pressed={flyout}
              disabled={apply.disabled}
            >
              <Icon
                icon={mdiChevronRight}
                size="14px"
                class="shrink-0 opacity-70"
                aria-hidden="true"
              />
            </MenuRow>
          {/snippet}
          <BulkApplyPreset onApplied={applied} />
        </Popover>
      {/snippet}
    </BulkEditsRows>
  </div>
</BulkMenu>
