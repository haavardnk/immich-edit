<script lang="ts">
  import CheckboxRow from '#lib/components/CheckboxRow.svelte';
  import StarRating from '#lib/components/StarRating.svelte';
  import type { DayGroup } from '#lib/browse/dayGroups.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { Button } from '@immich/ui';

  let {
    days,
    scan,
    onDay
  }: { days: readonly DayGroup[]; scan: CardScan | null; onDay?: () => void } = $props();

  const touch = $derived(layout.mode === 'touch');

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
    onDay?.();
    if (!first) return;
    if (importView.previewing) importView.activeId = first.id;
    else importView.grid?.scrollTo(first.id);
  }
</script>

{#if scan?.rated}
  <section aria-labelledby="import-rated" transition:reveal>
    <h2 id="import-rated" class="section-label mb-1 px-2 text-dark/65">Rated in camera</h2>
    <div class="flex items-center gap-2 px-1">
      <StarRating
        label="Rated in camera"
        rating={scan.minRating}
        size={touch ? 24 : undefined}
        starClass={touch ? 'p-2' : undefined}
        onchange={(rating) => (scan.minRating = rating ?? 0)}
      />
      <span class="text-caption text-dark/65 touch:text-label">
        {scan.minRating === 0 ? 'Any' : scan.minRating === 5 ? 'only' : 'and up'}
      </span>
    </div>
  </section>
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
        class="h-7 justify-start gap-2 px-2 text-xs touch:h-11 touch:text-label"
        onclick={() => showDay(day.start)}
      >
        <span class="min-w-0 flex-1 truncate text-left">{shortDay(day.key)}</span>
        <span class="text-caption font-normal text-dark/65 tabular-nums">{day.count}</span>
      </Button>
    {/each}
  </section>
{/if}

{#if scan && scan.folders.length > 1}
  <section aria-labelledby="import-folders" transition:reveal>
    <h2 id="import-folders" class="section-label mb-1 px-2 text-dark/65">Folders</h2>
    {#each scan.folders as [folder, count] (folder)}
      <CheckboxRow
        label={folder || scan.name}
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
