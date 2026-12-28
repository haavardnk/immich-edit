<script lang="ts">
  import { allFolders, findFolder, folderTree, parentFolder } from '#lib/browse/folders.ts';
  import FolderBranch from '#lib/components/library/FolderBranch.svelte';
  import ListFilter from '#lib/components/library/ListFilter.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import TextInput from '#lib/components/TextInput.svelte';
  import { importDestination, type DestinationChoice } from '#lib/import/destination.svelte.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { library, type FolderNode } from '#lib/stores/library.svelte.ts';
  import { Button, Icon, IconButton } from '@immich/ui';
  import { mdiChevronDown, mdiFolderOutline, mdiPlus } from '@mdi/js';
  import { SvelteSet } from 'svelte/reactivity';

  let { choice, folder }: { choice: DestinationChoice; folder: string } = $props();

  let open = $state(false);
  let picked = $state('');
  let naming = $state(false);
  let name = $state('');
  let added = $state.raw<string[]>([]);
  const expanded = new SvelteSet<string>();

  const root = $derived(choice.root.replace(/\/+$/, ''));
  const known = $derived(
    allFolders(findFolder(library.folderTree, root)?.children ?? []).map(({ path }) =>
      path.slice(root.length)
    )
  );
  const nodes = $derived<FolderNode[]>([
    {
      name: choice.name,
      path: '',
      children: folderTree([...new Set([...known, ...added])].sort((a, b) => a.localeCompare(b)))
    }
  ]);
  const problem = $derived(
    /[\\/]/.test(name)
      ? 'Add one folder at a time.'
      : name.trim().startsWith('.')
        ? 'Immich skips folders that start with a dot.'
        : null
  );

  function show(next: boolean): void {
    open = next;
    if (!next) return;
    library.request('folders');
    picked = folder ? `/${folder}` : '';
    added = picked ? [picked] : [];
    naming = false;
    expanded.clear();
    expandTo(picked);
  }

  function expandTo(path: string): void {
    expanded.add('');
    for (let at = parentFolder(path); at; at = parentFolder(at)) expanded.add(at);
  }

  function toggle(path: string): void {
    if (!expanded.delete(path)) expanded.add(path);
  }

  function addFolder(): boolean {
    if (!naming || !name.trim()) return !naming;
    if (problem) return false;
    picked = `${picked}/${name.trim()}`;
    added = [...added, picked];
    expandTo(picked);
    naming = false;
    return true;
  }

  function use(): void {
    if (naming && name.trim() && !addFolder()) return;
    importDestination.set({ folder: picked.slice(1) });
    open = false;
  }
</script>

{#snippet row(node: FolderNode)}
  {@const chosen = node.path === picked}
  <div
    class="flex h-7 items-center rounded-sm transition-colors {chosen
      ? 'bg-primary/15 text-primary'
      : 'hover:bg-subtle'}"
  >
    {#if node.children.length > 0}
      <IconButton
        size="tiny"
        variant="ghost"
        color="secondary"
        class="size-6 shrink-0 [&_svg]:transition-transform [&_svg]:duration-base {expanded.has(
          node.path
        )
          ? ''
          : '[&_svg]:-rotate-90'}"
        icon={mdiChevronDown}
        aria-label="{expanded.has(node.path) ? 'Close' : 'Open'} {node.name}"
        aria-expanded={expanded.has(node.path)}
        onclick={() => toggle(node.path)}
      />
    {:else}
      <span class="w-6 shrink-0"></span>
    {/if}
    <button
      type="button"
      class="flex h-full min-w-0 flex-1 items-center gap-1.5 rounded-sm pe-2 text-left text-xs outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-inset"
      aria-pressed={chosen}
      onclick={() => (picked = node.path)}
      ondblclick={use}
    >
      <Icon icon={mdiFolderOutline} size="14px" class="shrink-0 opacity-60" aria-hidden="true" />
      <span class="truncate">{node.name}</span>
    </button>
  </div>
  {#if chosen && naming}
    <form
      transition:reveal
      class="ps-10 pe-1"
      onsubmit={(event) => {
        event.preventDefault();
        addFolder();
      }}
    >
      <TextInput
        compact
        color="neutral"
        autofocus
        maxlength={100}
        aria-label="Name of the new folder"
        placeholder="New folder"
        bind:value={name}
      />
      {#if problem}
        <p transition:reveal class="mt-1 text-xs text-danger" role="alert">{problem}</p>
      {/if}
    </form>
  {/if}
{/snippet}

<div class="panel-row min-h-7">
  <span class="editor-compact-label flex h-7 items-center select-none">Folder</span>
  <div class="col-span-2 col-start-2 min-w-0">
    <Popover
      {open}
      onOpenChange={show}
      anchor="left"
      appearance="panel"
      contentClass="flex w-80 flex-col overflow-hidden"
      title="Folder"
    >
      {#snippet trigger(props)}
        <Button
          size="tiny"
          variant="ghost"
          color="secondary"
          class="h-7 w-full min-w-0 justify-start rounded-lg bg-light-200 ps-2.5 pe-2 text-xs font-normal text-light-950 hover:bg-light-300"
          title=""
          aria-label="Folder: {folder || choice.name}"
          {...props}
        >
          <span class="min-w-0 flex-1 truncate text-left">{folder || choice.name}</span>
          <Icon icon={mdiChevronDown} size="16px" class="shrink-0" aria-hidden="true" />
        </Button>
      {/snippet}
      <div class="flex items-baseline gap-2 border-b border-hairline px-3 py-2 touch:hidden">
        <span class="text-xs font-semibold text-light-950">Folder</span>
        <span class="truncate text-caption text-dark/65">{choice.name}</span>
      </div>
      <div class="max-h-72 min-h-32 overflow-y-auto px-1 py-1">
        <ListFilter
          items={allFolders(nodes[0]?.children ?? [])}
          nameOf={(node) => node.name}
          noun={{ one: 'folder', many: 'folders' }}
          class="px-1"
        >
          {#snippet children(visible, query)}
            <FolderBranch
              nodes={query ? visible.map((node) => ({ ...node, children: [] })) : nodes}
              {expanded}
              {row}
            />
          {/snippet}
        </ListFilter>
        {#if library.errorFor('folders')}
          <p class="px-2 py-1 text-xs text-danger" role="alert">{library.errorFor('folders')}</p>
        {/if}
      </div>
      <div class="flex items-center gap-1 border-t border-hairline px-2 py-2">
        <Button
          size="tiny"
          variant="ghost"
          color="secondary"
          leadingIcon={mdiPlus}
          onclick={() => {
            name = '';
            naming = !naming;
          }}
        >
          New folder
        </Button>
        <Button
          size="tiny"
          variant="ghost"
          color="secondary"
          class="ms-auto"
          onclick={() => (open = false)}
        >
          Cancel
        </Button>
        <Button size="tiny" disabled={naming && problem !== null} onclick={use}>Use folder</Button>
      </div>
    </Popover>
  </div>
</div>
