<script lang="ts">
  import MenuRow from '#lib/components/MenuRow.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import BulkLocationMenu from '#lib/components/browse/bulk/BulkLocationMenu.svelte';
  import BulkMetadataRows from '#lib/components/browse/bulk/BulkMetadataRows.svelte';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkMetadata } from '#lib/browse/bulk/bulkMetadata.svelte.ts';
  import { Icon } from '@immich/ui';
  import { mdiChevronRight } from '@mdi/js';
  import type { Snippet } from 'svelte';

  let {
    open,
    onOpenChange,
    onDone,
    anchor = 'top',
    tooltip,
    trigger
  }: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    onDone?: () => void;
    anchor?: 'top' | 'right';
    tooltip?: string;
    trigger: Snippet<[Record<string, unknown>]>;
  } = $props();

  let locating = $state(false);

  function finish(): void {
    locating = false;
    onOpenChange(false);
    onDone?.();
  }

  function pick(action: BulkMenuAction): void {
    finish();
    action.run();
  }

  function setOpen(next: boolean): void {
    if (!next) locating = false;
    onOpenChange(next);
  }
</script>

<Popover
  {open}
  {anchor}
  align="end"
  onOpenChange={setOpen}
  contentClass="w-60 py-1"
  {tooltip}
  {trigger}
>
  <BulkMetadataRows onPick={pick}>
    {#snippet location()}
      {@const row = bulkMetadata.location}
      <BulkLocationMenu
        open={locating}
        anchor="right"
        onOpenChange={(next) => (locating = next)}
        onDone={finish}
      >
        {#snippet trigger(props)}
          <MenuRow
            {...props}
            icon={row.icon}
            label={row.label}
            aria-label={row.label}
            pressed={locating}
            disabled={row.disabled}
          >
            <Icon
              icon={mdiChevronRight}
              size="14px"
              class="shrink-0 opacity-70"
              aria-hidden="true"
            />
          </MenuRow>
        {/snippet}
      </BulkLocationMenu>
    {/snippet}
  </BulkMetadataRows>
</Popover>
