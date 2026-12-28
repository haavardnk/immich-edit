<script lang="ts">
  import CheckboxRow from '#lib/components/CheckboxRow.svelte';
  import StarRating from '#lib/components/StarRating.svelte';
  import PanelResize from '#lib/components/shell/PanelResize.svelte';
  import type { DayGroup } from '#lib/browse/dayGroups.ts';
  import { chooseFolder } from '#lib/import/pick.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import type { CardScan, CardView } from '#lib/import/scan.svelte.ts';
  import { TILE_ICONS } from '#lib/import/tileIcons.ts';
  import { sourcePanel } from '#lib/import/panels.svelte.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { fmtSize } from '#lib/utils/exif.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiImageOutline, mdiSd } from '@mdi/js';

  let {
    name,
    total,
    size,
    days,
    scan = null
  }: {
    name: string;
    total: number;
    size: number;
    days: readonly DayGroup[];
    scan?: CardScan | null;
  } = $props();

  const views = $derived<{ value: CardView; label: string; icon: string; count: number }[]>(
    scan
      ? [
          { value: 'new', label: 'New', icon: TILE_ICONS.new, count: scan.fresh.length },
          { value: 'known', label: 'In Immich', icon: TILE_ICONS.known, count: scan.held.length },
          { value: 'all', label: 'All', icon: mdiImageOutline, count: scan.passing.length }
        ]
      : []
  );

  function shortDay(key: string): string {
    const date = new Date(`${key}T00:00:00Z`);
    const options: Intl.DateTimeFormatOptions = {
      timeZone: 'UTC',
      weekday: 'short',
      day: 'numeric',
      month: 'long'
    };
    if (date.getUTCFullYear() !== new Date().getFullYear()) options.year = 'numeric';
    return Number.isNaN(date.getTime())
      ? 'Unknown date'
      : date.toLocaleDateString('en-GB', options).replace(',', '');
  }

  function showDay(start: number): void {
    const first = importView.items[start];
    if (!first) return;
    if (importView.previewing) importView.activeId = first.id;
    else importView.grid?.scrollTo(first.id);
  }
</script>

{#snippet line(label: string, count: number)}
  <span class="min-w-0 flex-1 truncate text-left">{label}</span>
  <span class="text-caption font-normal text-dark/65 tabular-nums">{count}</span>
{/snippet}

<aside aria-label="Source" class="relative min-h-0 border-r border-hairline bg-light-50">
  <PanelResize panel={sourcePanel} label="Resize source" side="right" />
  <div class="flex h-full flex-col gap-4 overflow-y-auto px-2 py-2">
    <div class="flex items-center gap-2 rounded-lg bg-ghost py-2 pr-1 pl-2.5">
      <Icon icon={mdiSd} size="20px" class="shrink-0 text-primary" aria-hidden="true" />
      <div class="min-w-0 flex-1">
        <p class="truncate text-xs font-semibold text-light-950">{name}</p>
        <p class="text-micro text-dark/65">
          {countOf(total, 'item')}{size > 0 ? ` · ${fmtSize(size)}` : ''}
        </p>
      </div>
      {#if scan}
        <Button
          size="tiny"
          variant="ghost"
          class="px-1.5"
          disabled={importModule.opening}
          onclick={() => void importModule.open(chooseFolder())}
        >
          Change
        </Button>
      {/if}
    </div>

    {#if scan}
      <section aria-labelledby="import-show">
        <h2 id="import-show" class="section-label mb-1 px-2 text-dark/65">Show</h2>
        {#each views as view (view.value)}
          {@const pressed = scan.view === view.value}
          <Button
            size="tiny"
            variant="ghost"
            color={pressed ? 'primary' : 'secondary'}
            fullWidth
            class="h-7 justify-start gap-2 px-2 text-xs {pressed ? 'bg-primary/15' : ''}"
            aria-pressed={pressed}
            onclick={() => (scan.view = view.value)}
          >
            <Icon icon={view.icon} size="14px" class="shrink-0" aria-hidden="true" />
            {@render line(view.label, view.count)}
          </Button>
        {/each}
      </section>
      {#if scan.rated}
        <section aria-labelledby="import-rated" transition:reveal>
          <h2 id="import-rated" class="section-label mb-1 px-2 text-dark/65">Rated in camera</h2>
          <div class="flex items-center gap-2 px-1">
            <StarRating
              label="Rated in camera"
              rating={scan.minRating}
              onchange={(rating) => (scan.minRating = rating ?? 0)}
            />
            <span class="text-caption text-dark/65">
              {scan.minRating === 0 ? 'Any' : scan.minRating === 5 ? 'only' : 'and up'}
            </span>
          </div>
        </section>
      {/if}
    {/if}

    {#if days.length > 0}
      <section aria-labelledby="import-days" transition:reveal>
        <h2 id="import-days" class="section-label mb-1 px-2 text-dark/65">Days</h2>
        {#each days as day (`${day.key}:${day.start}`)}
          <Button
            size="tiny"
            variant="ghost"
            color="secondary"
            fullWidth
            class="h-7 justify-start gap-2 px-2 text-xs"
            onclick={() => showDay(day.start)}
          >
            {@render line(shortDay(day.key), day.count)}
          </Button>
        {/each}
      </section>
    {/if}

    {#if scan && scan.folders.length > 1}
      <section aria-labelledby="import-folders" transition:reveal>
        <h2 id="import-folders" class="section-label mb-1 px-2 text-dark/65">Folders</h2>
        {#each scan.folders as [folder, count] (folder)}
          <CheckboxRow
            label={folder || name}
            checked={!scan.offFolders.has(folder)}
            class="min-w-0 px-2 [&>label]:min-w-0 [&>label]:flex-1 [&>label]:truncate"
            onChange={() => scan.toggleFolder(folder)}
          >
            {#snippet trailing()}
              <span class="text-caption text-dark/65 tabular-nums">{count}</span>
            {/snippet}
          </CheckboxRow>
        {/each}
      </section>
    {/if}
  </div>
</aside>
