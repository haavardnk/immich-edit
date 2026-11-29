<script lang="ts">
  import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
  import { bulkOrganise, type BulkPicker } from '#lib/browse/bulk/bulkOrganise.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import Popover from '#lib/components/Popover.svelte';
  import BulkAlbumPicker from '#lib/components/browse/bulk/BulkAlbumPicker.svelte';
  import BulkMenu from '#lib/components/browse/bulk/BulkMenu.svelte';
  import BulkOrganiseRows from '#lib/components/browse/bulk/BulkOrganiseRows.svelte';
  import BulkTagPicker from '#lib/components/browse/bulk/BulkTagPicker.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { IconButton } from '@immich/ui';
  import { mdiArchiveOutline, mdiArrowLeft } from '@mdi/js';
  import { tick } from 'svelte';

  const PICKERS: readonly BulkPicker[] = ['albums', 'tags'];

  let open = $state(false);
  let view = $state<BulkPicker | null>(null);
  let sheet = $state<BulkPicker | null>(null);
  let body = $state<HTMLElement | null>(null);
  let queued: BulkPicker | null = null;

  const touch = $derived(layout.mode === 'touch');
  const photos = $derived(countOf(bulkScope.targetCount, 'photo'));

  function setOpen(next: boolean): void {
    open = next;
    if (next) return;
    view = null;
    sheet = queued;
    queued = null;
  }

  async function show(next: BulkPicker | null): Promise<void> {
    const from = view;
    view = next;
    await tick();
    const target = next
      ? 'input'
      : from
        ? `[data-menu-row][aria-label="${bulkOrganise[from].label}"]`
        : '[data-menu-row]';
    body?.querySelector<HTMLElement>(target)?.focus();
  }

  function choose(picker: BulkPicker): void {
    if (touch) queued = picker;
    else void show(picker);
  }

  function pick(action: BulkMenuAction): void {
    setOpen(false);
    action.run();
  }

  function sheetChange(picker: BulkPicker): (open: boolean) => void {
    return (next) => {
      if (next) sheet = picker;
      else if (sheet === picker) sheet = null;
    };
  }
</script>

<BulkMenu
  {open}
  onOpenChange={setOpen}
  label="Organise"
  icon={mdiArchiveOutline}
  contentClass={view ? 'w-80' : 'w-60 py-1'}
  disabled={bulkScope.selectingAll}
>
  <div bind:this={body} class="flex flex-col">
    {#if view}
      <div class="flex items-center gap-1 border-b border-hairline py-1 ps-1 pe-3">
        <IconButton
          size="small"
          variant="ghost"
          color="secondary"
          icon={mdiArrowLeft}
          title="Back"
          aria-label="Back"
          onclick={() => void show(null)}
        />
        <span class="text-sm font-semibold">{bulkOrganise[view].title}</span>
        <span class="ms-auto text-caption text-dark/65">
          {countOf(bulkScope.sources.length, 'photo')}
        </span>
      </div>
      <div class="max-h-[28rem] overflow-y-auto">
        {#if view === 'albums'}
          <BulkAlbumPicker onDone={() => setOpen(false)} />
        {:else}
          <BulkTagPicker onDone={() => setOpen(false)} />
        {/if}
      </div>
    {:else}
      <BulkOrganiseRows onPicker={choose} onPick={pick} onLocked={() => setOpen(false)} />
    {/if}
  </div>
</BulkMenu>

{#if touch}
  {#each PICKERS as picker (picker)}
    <Popover
      open={sheet === picker}
      onOpenChange={sheetChange(picker)}
      appearance="panel"
      title={bulkOrganise[picker].title}
      subtitle={photos}
      sheetPicker
      sheetClose="icon"
      sheetClass="flex min-h-full flex-col px-4"
    >
      {#if picker === 'albums'}
        <BulkAlbumPicker onDone={() => (sheet = null)} />
      {:else}
        <BulkTagPicker onDone={() => (sheet = null)} />
      {/if}
    </Popover>
  {/each}
{/if}
