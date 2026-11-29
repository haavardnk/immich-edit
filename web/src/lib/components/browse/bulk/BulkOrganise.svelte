<script lang="ts">
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import BulkEditsMenu from '#lib/components/browse/bulk/BulkEditsMenu.svelte';
  import BulkMetadataMenu from '#lib/components/browse/bulk/BulkMetadataMenu.svelte';
  import BulkOrganiseRows from '#lib/components/browse/bulk/BulkOrganiseRows.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { ROOMY_ONLY, TIGHT_ONLY } from '#lib/browse/bulk/bulkBarFit.ts';
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import {
    bulkOrganise,
    type BulkPicker,
    type BulkPickerRow
  } from '#lib/browse/bulk/bulkOrganise.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { Icon, IconButton } from '@immich/ui';
  import {
    mdiChevronRight,
    mdiDotsHorizontal,
    mdiFileDocumentEditOutline,
    mdiTuneVariant
  } from '@mdi/js';

  const EDITS_TOOLTIP = 'Apply a preset, copy, paste or reset edits';

  let {
    band,
    onBand
  }: {
    band: BulkPicker | null;
    onBand: (band: BulkPicker | null) => void;
  } = $props();

  let menu = $state(false);
  let edits = $state<'bar' | 'menu' | null>(null);
  let metadata = $state<'bar' | 'menu' | null>(null);

  const scope = bulkScope;
  const actions = bulkActions;
  const shared = $derived(!scope.allOwned);

  function toggle(picker: BulkPicker): void {
    onBand(band === picker ? null : picker);
  }

  function openMetadata(where: 'bar' | 'menu', open: boolean): void {
    if (open && !actions.ownedOrExplain()) return;
    metadata = open ? where : null;
  }

  function choose(picker: BulkPicker): void {
    menu = false;
    toggle(picker);
  }

  function run(action: BulkMenuAction): void {
    menu = false;
    action.run();
  }

  function setMenu(open: boolean): void {
    menu = open;
    if (!open && edits === 'menu') edits = null;
    if (!open && metadata === 'menu') metadata = null;
  }
</script>

{#snippet pickerButton(row: BulkPickerRow)}
  {@const pressed = band === row.picker}
  {@const locked = row.ownerOnly && shared}
  <DisabledReason {locked} reason={scope.notOwnedReason} class="flex">
    <IconButton
      size="medium"
      variant={pressed ? 'filled' : 'ghost'}
      color={pressed ? 'primary' : 'secondary'}
      icon={row.icon}
      title={row.label}
      aria-label={row.label}
      aria-pressed={pressed}
      disabled={row.disabled || locked}
      onclick={() => toggle(row.picker)}
    />
  </DisabledReason>
{/snippet}

<div class="{ROOMY_ONLY} shrink-0 items-center gap-1">
  <BulkEditsMenu
    open={edits === 'bar'}
    onOpenChange={(open) => (edits = open ? 'bar' : null)}
    tooltip={EDITS_TOOLTIP}
  >
    {#snippet trigger(props)}
      <IconButton
        {...props}
        size="medium"
        variant={edits === 'bar' ? 'filled' : 'ghost'}
        color={edits === 'bar' ? 'primary' : 'secondary'}
        icon={mdiTuneVariant}
        title=""
        aria-label="Edits"
        disabled={scope.selectingAll}
      />
    {/snippet}
  </BulkEditsMenu>
  {@render pickerButton(bulkOrganise.tags)}
  {@render pickerButton(bulkOrganise.albums)}
  <DisabledReason locked={shared} reason={scope.notOwnedReason} class="flex">
    <BulkMetadataMenu
      open={metadata === 'bar'}
      onOpenChange={(open) => openMetadata('bar', open)}
      tooltip="Metadata"
    >
      {#snippet trigger(props)}
        <IconButton
          {...props}
          size="medium"
          variant={metadata === 'bar' ? 'filled' : 'ghost'}
          color={metadata === 'bar' ? 'primary' : 'secondary'}
          icon={mdiFileDocumentEditOutline}
          title=""
          aria-label="Metadata"
          disabled={actions.metaBusy || shared}
        />
      {/snippet}
    </BulkMetadataMenu>
  </DisabledReason>
</div>
<Popover
  open={menu}
  anchor="top"
  align="end"
  onOpenChange={setMenu}
  contentClass="w-60 py-1"
  tooltip="More actions"
>
  {#snippet trigger(popoverProps)}
    <IconButton
      {...popoverProps}
      size="medium"
      variant={band ? 'filled' : 'ghost'}
      color={band ? 'primary' : 'secondary'}
      class="shrink-0 {TIGHT_ONLY}"
      icon={mdiDotsHorizontal}
      title=""
      aria-label="More actions"
    />
  {/snippet}
  <div class="flex flex-col">
    <BulkOrganiseRows
      open={band}
      remove={false}
      onPicker={choose}
      onPick={run}
      onLocked={() => (menu = false)}
    />
    <BulkEditsMenu
      open={edits === 'menu'}
      anchor="right"
      onOpenChange={(open) => (edits = open ? 'menu' : null)}
      onDone={() => (menu = false)}
    >
      {#snippet trigger(props)}
        <MenuRow
          {...props}
          icon={mdiTuneVariant}
          label="Edits"
          aria-label="Edits"
          pressed={edits === 'menu'}
          disabled={scope.selectingAll}
        >
          <Icon icon={mdiChevronRight} size="14px" class="shrink-0 opacity-70" aria-hidden="true" />
        </MenuRow>
      {/snippet}
    </BulkEditsMenu>
    <BulkMetadataMenu
      open={metadata === 'menu'}
      anchor="right"
      onOpenChange={(open) => openMetadata('menu', open)}
      onDone={() => (menu = false)}
    >
      {#snippet trigger(props)}
        <MenuRow
          {...props}
          icon={mdiFileDocumentEditOutline}
          label="Metadata"
          aria-label="Metadata"
          class={shared ? 'opacity-50' : ''}
          aria-disabled={shared || undefined}
          pressed={metadata === 'menu'}
          disabled={actions.metaBusy}
        >
          <Icon icon={mdiChevronRight} size="14px" class="shrink-0 opacity-70" aria-hidden="true" />
        </MenuRow>
      {/snippet}
    </BulkMetadataMenu>
  </div>
</Popover>
