<script lang="ts">
  import { bulkMenubar } from '#lib/browse/bulk/bulkMenubar.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import Popover from '#lib/components/Popover.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import type { Snippet } from 'svelte';

  let {
    name,
    title,
    subtitle,
    picker = false,
    children
  }: {
    name: string;
    title: string;
    subtitle?: string;
    picker?: boolean;
    children: Snippet;
  } = $props();
</script>

{#if layout.mode === 'touch'}
  <Popover
    open={bulkMenubar.sheet === name}
    onOpenChange={(next) => bulkMenubar.setSheet(name, next)}
    appearance={picker ? 'panel' : 'menu'}
    {title}
    subtitle={subtitle ?? countOf(bulkScope.targetCount, 'photo')}
    sheetPicker={picker}
    sheetClose="icon"
    sheetClass={picker ? 'flex min-h-full flex-col px-4' : ''}
  >
    {@render children()}
  </Popover>
{/if}
