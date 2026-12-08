<script lang="ts">
  import Popover from '#lib/components/Popover.svelte';
  import SearchableSelect from '#lib/components/SearchableSelect.svelte';
  import type { LensChoice, LensProfileMatch } from '#lib/api/lensProfile.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiCheck, mdiChevronDown } from '@mdi/js';

  let {
    choices,
    selected,
    autoMatch,
    reportedLens,
    off,
    onOpen,
    onSelect
  }: {
    choices: LensChoice[] | null;
    selected: string | null;
    autoMatch: LensProfileMatch | null;
    reportedLens: string | null;
    off: boolean;
    onOpen: () => void;
    onSelect: (name: string | null) => void;
  } = $props();

  let open = $state(false);

  const sortedChoices = $derived(
    [...(choices ?? [])].sort(
      (left, right) =>
        left.maker.localeCompare(right.maker, undefined, { sensitivity: 'base' }) ||
        Number(left.adapted) - Number(right.adapted) ||
        left.name.localeCompare(right.name, undefined, { sensitivity: 'base' })
    )
  );
  const autoLens = $derived(autoMatch?.matched ? autoMatch.lens : null);
  const autoDetail = $derived.by(() => {
    if (autoLens) return autoLens;
    if (reportedLens) return `No profile for ${reportedLens}`;
    return 'No lens reported by the camera';
  });
  const label = $derived(selected ?? `Auto · ${autoLens ?? 'No matching profile'}`);

  function pick(name: string | null): void {
    onSelect(name);
    open = false;
  }

  function selectLens(next: string[]): void {
    pick(next.at(-1) ?? null);
  }

  function setOpen(next: boolean): void {
    if (next) onOpen();
    open = next;
  }
</script>

<Popover
  {open}
  onOpenChange={setOpen}
  appearance="panel"
  contentClass="w-(--bits-floating-anchor-width) max-h-80 overflow-hidden flex flex-col rounded-lg bg-light-100 p-1"
  sheetClass="flex flex-col"
  sheetPicker
  title="Lens profile"
  tooltip={label}
>
  {#snippet trigger(popoverProps)}
    <Button
      type="button"
      size="tiny"
      variant="ghost"
      color="secondary"
      fullWidth
      class="h-7 justify-start rounded-lg bg-light-200 px-2 text-caption transition-[background-color,opacity] duration-base hover:bg-light-300 touch:h-11 touch:px-3 touch:text-sm {off
        ? 'opacity-50'
        : ''}"
      data-off={off || undefined}
      {...popoverProps}
    >
      <span class="flex-1 truncate text-left">{label}</span>
      <Icon
        icon={mdiChevronDown}
        size="14px"
        class="shrink-0 opacity-45 transition-transform {open ? 'rotate-180' : ''}"
        aria-hidden="true"
      />
    </Button>
  {/snippet}

  <div class="shrink-0 border-b border-hairline pb-1 touch:p-2">
    <Button
      type="button"
      size="tiny"
      variant="ghost"
      color="secondary"
      fullWidth
      class="min-h-9 justify-start rounded-md px-2 py-1 transition-colors touch:min-h-13 touch:rounded-lg touch:px-3 touch:text-sm {selected ===
      null
        ? 'bg-primary/12 text-light-950'
        : 'text-light-950/80 hover:bg-light-950/6'}"
      onclick={() => pick(null)}
    >
      <span class="flex w-4 shrink-0 justify-center text-primary">
        {#if selected === null}<Icon icon={mdiCheck} size="14px" aria-hidden="true" />{/if}
      </span>
      <span class="min-w-0 flex-1 text-left">
        <span class="block truncate">Auto match</span>
        <span class="block truncate text-micro text-light-950/65 touch:text-xs">{autoDetail}</span>
      </span>
    </Button>
  </div>

  <div class="flex min-h-0 flex-1 flex-col pt-1">
    {#if choices === null}
      <p class="flex h-9 items-center px-3 text-xs text-dark/65">Loading…</p>
    {:else}
      <SearchableSelect
        compact
        inline
        multiple={false}
        color="neutral"
        options={sortedChoices}
        selected={selected ? [selected] : []}
        getId={(choice) => choice.name}
        getLabel={(choice) => choice.name}
        getGroup={(choice) => choice.maker}
        getDescription={(choice) => (choice.adapted ? 'Adapted' : null)}
        getSearchText={(choice) => `${choice.maker} ${choice.name}`}
        label="Lens profiles"
        placeholder="Search lens profiles"
        hideSelected={false}
        onSelectedChange={selectLens}
      />
    {/if}
  </div>
</Popover>
