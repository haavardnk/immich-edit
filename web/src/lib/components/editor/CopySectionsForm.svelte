<script lang="ts">
  import CopyQuickPicks from '#lib/components/editor/CopyQuickPicks.svelte';
  import CopyToolRow from '#lib/components/editor/CopyToolRow.svelte';
  import {
    copyHints,
    rowDot,
    rowNote,
    splitColumns,
    visibleRows,
    type CopyHints
  } from '#lib/editor/copyRows.ts';
  import {
    DEVELOP_ROWS,
    PHOTO_ROWS,
    toolsState,
    type CopyToolRow as Row
  } from '#lib/editor/copyTools.ts';
  import type { ToolSelection } from '#lib/editor/toolSelection.svelte.ts';

  let { tools, lastTouched = true }: { tools: ToolSelection; lastTouched?: boolean } = $props();

  const hints: CopyHints = $derived(copyHints(tools.source, tools.touched));
  const develop = $derived(visibleRows(DEVELOP_ROWS, tools.available));
  const photo = $derived(visibleRows(PHOTO_ROWS, tools.available));
  const columns = $derived(splitColumns(develop, photo));
  const developTools = $derived(develop.flatMap((row) => row.tools));
  const developOn = $derived(developTools.filter((tool) => tools.checked[tool]).length);
</script>

{#snippet toolRow(row: Row, depth: number)}
  {@const note = rowNote(row, hints, depth > 1)}
  <CopyToolRow
    label={row.label}
    state={toolsState(tools.checked, row.tools)}
    {depth}
    {note}
    muted={note === 'not modified'}
    dot={rowDot(row, hints, depth > 1)}
    onChange={(on) => tools.setTools(row.tools, on)}
  />
  {#each row.children as child (child.key)}
    {@render toolRow(child, depth + 1)}
  {/each}
{/snippet}

<div class="@container flex flex-col gap-3 touch:gap-2">
  <CopyQuickPicks {tools} {hints} {lastTouched} />
  <div class="grid grid-cols-1 gap-x-8 @min-[640px]:grid-cols-2">
    <div class="flex flex-col">
      {#if develop.length > 0}
        <CopyToolRow
          label="Develop"
          strong
          state={toolsState(tools.checked, developTools)}
          note="{developOn} of {developTools.length}"
          onChange={(on) => tools.setTools(developTools, on)}
        />
      {/if}
      {#each columns[0] as row (row.key)}
        {@render toolRow(row, 1)}
      {/each}
    </div>
    <div class="flex flex-col">
      {#each columns[1] as row (row.key)}
        {@render toolRow(row, 1)}
      {/each}
      {#if photo.length > 0}
        <div
          class="section-label mt-2 flex items-center border-t border-hairline pt-3 pb-1 text-dark/65 touch:mt-4 touch:border-t-0 touch:pt-2"
        >
          <span>Off by default</span>
          <span class="ms-auto font-normal tracking-normal normal-case">Photo-specific</span>
        </div>
        {#each photo as row (row.key)}
          {@render toolRow(row, 0)}
        {/each}
      {/if}
    </div>
  </div>
</div>
