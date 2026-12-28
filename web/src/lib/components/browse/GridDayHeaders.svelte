<script lang="ts">
  import DayHeader from '#lib/components/browse/DayHeader.svelte';
  import { dayTitle, daySubtitle, type DayGroup } from '#lib/browse/dayGroups.ts';
  import { visibleHeaders, type DayHeaderBox } from '#lib/browse/dayLayout.ts';
  import { pickDays, type DayPager } from '#lib/browse/selectDay.ts';
  import type { SelectionStore } from '#lib/stores/selection.svelte.ts';

  let {
    selection,
    pager,
    headers,
    days,
    items,
    startIndex,
    endIndex,
    pad,
    locked,
    selectable = true,
    checks = false
  }: {
    selection: SelectionStore;
    pager: DayPager;
    headers: readonly DayHeaderBox[];
    days: readonly DayGroup[];
    items: readonly { id: string }[];
    startIndex: number;
    endIndex: number;
    pad: number;
    locked: boolean;
    selectable?: boolean;
    checks?: boolean;
  } = $props();

  let picking = $state<string | null>(null);
  let anchor: string | null = null;

  $effect(() => {
    if (!selection.active) anchor = null;
  });

  const shown = $derived.by(() => {
    const today = new Date();
    return visibleHeaders(headers, startIndex, endIndex).flatMap((header) => {
      const day = days[header.section];
      if (!day) return [];
      const ids = items.slice(day.start, day.end).map((asset) => asset.id);
      const first = ids[0];
      if (!first) return [];
      return [
        {
          header,
          day,
          first,
          busy: picking !== null && ids.includes(picking),
          title: dayTitle(day.key, today),
          subtitle: daySubtitle(day),
          starred: day.saved.length > 0,
          selected: ids.every((id) => selection.has(id))
        }
      ];
    });
  });

  function indexOf(id: string): number {
    return items.findIndex((asset) => asset.id === id);
  }

  async function selectDay(id: string, extend: boolean): Promise<void> {
    if (locked || picking) return;
    const from = extend && anchor !== null && indexOf(anchor) >= 0 ? anchor : id;
    picking = id;
    try {
      await pickDays(
        {
          pager,
          groups: () => days,
          indexOf,
          ids: (start, end) => items.slice(start, end).map((asset) => asset.id),
          isSelected: selection.has,
          apply: selection.setMany
        },
        from,
        id
      );
      anchor = id;
    } finally {
      picking = null;
    }
  }
</script>

{#each shown as entry (`${entry.day.key}:${entry.header.start}`)}
  <div
    class="absolute"
    style:top="{pad + entry.header.top}px"
    style:left="{pad}px"
    style:right="{pad}px"
    style:height="{entry.header.height}px"
  >
    <DayHeader
      title={entry.title}
      subtitle={entry.subtitle}
      starred={entry.starred}
      selected={entry.selected}
      selectionActive={checks || selection.selecting || locked}
      busy={entry.busy}
      onSelect={selectable ? (extend) => void selectDay(entry.first, extend) : undefined}
    />
  </div>
{/each}
