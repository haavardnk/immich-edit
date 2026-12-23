<script lang="ts">
  import { page } from '$app/state';
  import type { FolderNode } from '#lib/stores/library.svelte.ts';
  import { activeFolderPath, allFolders, folderHref } from '#lib/browse/folders.ts';
  import FolderBranch from '#lib/components/library/FolderBranch.svelte';
  import FolderMatches from '#lib/components/library/FolderMatches.svelte';
  import ListFilter from '#lib/components/library/ListFilter.svelte';
  import { folderLinkClass } from '#lib/components/library/folderLink.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiChevronDown, mdiChevronRight, mdiFolderOutline } from '@mdi/js';

  let { nodes }: { nodes: readonly FolderNode[] } = $props();

  let expanded = $state(new Set<string>());
  const folders = $derived(allFolders(nodes));
  const activePath = $derived(activeFolderPath(page.url));

  function toggle(path: string): void {
    if (expanded.has(path)) {
      expanded.delete(path);
    } else {
      expanded.add(path);
    }
    expanded = new Set(expanded);
  }
</script>

{#snippet name(node: FolderNode)}
  <Icon icon={mdiFolderOutline} size="14px" class="opacity-40 flex-none" aria-hidden="true" />
  <span class="truncate text-label leading-tight pr-2">{node.name}</span>
{/snippet}

{#snippet row(node: FolderNode)}
  {#if node.children.length > 0}
    <Button
      size="tiny"
      variant="ghost"
      color="secondary"
      class="w-full justify-start gap-1.5 rounded-e-full px-2 py-1 text-left"
      aria-expanded={expanded.has(node.path)}
      onclick={() => toggle(node.path)}
    >
      <Icon
        icon={expanded.has(node.path) ? mdiChevronDown : mdiChevronRight}
        size="14px"
        class="opacity-40 flex-none"
        aria-hidden="true"
      />
      {@render name(node)}
    </Button>
  {:else}
    <a
      href={folderHref(node.path)}
      aria-current={node.path === activePath ? 'page' : undefined}
      class="gap-1.5 ps-7 {folderLinkClass(node.path === activePath)}"
    >
      {@render name(node)}
    </a>
  {/if}
{/snippet}

{#if nodes.length === 0}
  <div class="px-5 py-3 text-xs text-dark/65" role="status">No folders</div>
{:else}
  <ListFilter
    items={folders}
    nameOf={(node) => node.name}
    noun={{ one: 'folder', many: 'folders' }}
    class="ps-4 pe-1 touch:px-4"
  >
    {#snippet children(visible, query)}
      {#if query}
        <FolderMatches folders={visible} {query} />
      {:else}
        <FolderBranch {nodes} {expanded} {row} />
      {/if}
    {/snippet}
  </ListFilter>
{/if}
