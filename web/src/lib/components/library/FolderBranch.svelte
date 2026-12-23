<script lang="ts">
  import type { FolderNode } from '#lib/stores/library.svelte.ts';
  import FolderBranch from '#lib/components/library/FolderBranch.svelte';
  import type { Snippet } from 'svelte';

  let {
    nodes,
    depth = 0,
    expanded,
    row
  }: {
    nodes: readonly FolderNode[];
    depth?: number;
    expanded: ReadonlySet<string>;
    row: Snippet<[FolderNode]>;
  } = $props();
</script>

<div class="flex flex-col gap-0.5" class:p-1={depth === 0} class:pl-4={depth > 0}>
  {#each nodes as node (node.path)}
    {@render row(node)}
    {#if node.children.length > 0 && expanded.has(node.path)}
      <FolderBranch nodes={node.children} depth={depth + 1} {expanded} {row} />
    {/if}
  {/each}
</div>
