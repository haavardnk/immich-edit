<script lang="ts">
  import { importDestination } from '#lib/import/destination.svelte.ts';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiFolderOutline } from '@mdi/js';

  let { root, folder }: { root: string; folder: string } = $props();

  const LISTED = 40;

  const folders = $derived(importDestination.layout?.folders ?? []);
  const base = $derived(folder ? folder.split('/').length : 0);

  function depth(path: string): number {
    return path ? path.split('/').length - base : 0;
  }
</script>

{#if importDestination.error}
  <div transition:reveal class="flex items-center gap-2">
    <p class="min-w-0 flex-1 text-xs text-danger" role="alert">{importDestination.error}</p>
    {#if importDestination.unanswered}
      <Button
        size="tiny"
        variant="ghost"
        color="secondary"
        class="shrink-0 bg-light-200"
        onclick={importDestination.retry}
      >
        Try again
      </Button>
    {/if}
  </div>
{:else if folders.length > 0}
  <div transition:reveal class="mt-1 rounded-lg bg-ghost px-2 py-1.5">
    <ul aria-label="Folders photos go to" class="flex flex-col">
      {#each folders.slice(0, LISTED) as entry (entry.path)}
        <li
          in:appear
          class="flex h-5 items-center gap-1.5 text-caption text-light-950"
          style:padding-inline-start="{depth(entry.path) * 0.75}rem"
        >
          <Icon
            icon={mdiFolderOutline}
            size="14px"
            class="shrink-0 opacity-60"
            aria-hidden="true"
          />
          <span class="min-w-0 truncate">{entry.path.split('/').at(-1) || root}</span>
          {#if entry.new}
            <span
              class="shrink-0 rounded-sm bg-success/15 px-1 text-micro font-medium text-success"
            >
              New
            </span>
          {/if}
          {#if entry.count > 0}
            <span class="ms-auto text-dark/65 tabular-nums">{entry.count}</span>
          {/if}
        </li>
      {/each}
    </ul>
    {#if folders.length > LISTED}
      <p class="text-caption text-dark/65">And {folders.length - LISTED} more.</p>
    {/if}
  </div>
{/if}
