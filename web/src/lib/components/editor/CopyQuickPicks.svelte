<script lang="ts">
  import type { CopyHints } from '#lib/editor/copyRows.ts';
  import { TOOL_LABELS, selectedTools, type CopyTool } from '#lib/editor/copyTools.ts';
  import type { ToolSelection } from '#lib/editor/toolSelection.svelte.ts';
  import Chip from '#lib/components/chips/Chip.svelte';
  import { mdiCheck, mdiHistory } from '@mdi/js';

  let {
    tools,
    hints,
    lastTouched
  }: { tools: ToolSelection; hints: CopyHints; lastTouched: boolean } = $props();

  const checked = $derived(selectedTools(tools.checked));
  const touched = $derived(
    hints.touched && tools.available.includes(hints.touched) ? hints.touched : null
  );
  const modified = $derived(tools.available.filter((tool) => hints.modified.has(tool)));

  function only(picked: readonly CopyTool[]): boolean {
    return picked.length === checked.length && picked.every((tool) => checked.includes(tool));
  }
</script>

{#snippet chip(label: string, icon: string, picked: readonly CopyTool[], detail?: string)}
  {@const pressed = picked.length > 0 && only(picked)}
  <Chip
    {pressed}
    {icon}
    disabled={picked.length === 0}
    onPressedChange={() => tools.pickOnly(picked)}
  >
    {label}
    {#if detail}
      <span class="text-dark/65">· {detail}</span>
    {/if}
  </Chip>
{/snippet}

<div
  role="group"
  aria-label="Quick pick"
  class="scrollbar-hidden flex flex-nowrap items-center gap-1.5 overflow-x-auto border-b border-hairline pb-3 touch:pb-2"
>
  <span class="me-1 shrink-0 text-caption text-dark/65 @max-[480px]:hidden touch:text-label">
    Quick pick
  </span>
  {#if lastTouched}
    {@render chip(
      'Last touched',
      mdiHistory,
      touched ? [touched] : [],
      touched ? TOOL_LABELS[touched] : undefined
    )}
  {/if}
  {@render chip('Modified only', mdiCheck, modified)}
</div>
