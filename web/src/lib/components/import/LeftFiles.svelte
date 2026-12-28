<script lang="ts">
  import Dialog from '#lib/components/Dialog.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import type { CardFile } from '#lib/import/card.ts';
  import { extensionCounts } from '#lib/import/shots.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button } from '@immich/ui';

  let {
    files,
    color = 'info',
    title = `${countOf(files.length, 'file')} will not be imported.`,
    message = `${extensionCounts(files)}. Immich does not accept ${files.length === 1 ? 'it' : 'them'}.`
  }: {
    files: readonly CardFile[];
    color?: 'info' | 'success';
    title?: string;
    message?: string;
  } = $props();

  let open = $state(false);
</script>

<Notice {color} {title} {message}>
  <Button
    size="tiny"
    variant="ghost"
    color="secondary"
    class="-ml-2 px-2"
    onclick={() => (open = true)}
  >
    Show files
  </Button>
</Notice>

{#if open}
  <Dialog
    title="Files not imported"
    subtitle="Immich does not accept these."
    onClose={() => (open = false)}
  >
    <ul class="flex flex-col gap-1 text-xs text-dark/80">
      {#each files as { path } (path)}
        <li class="wrap-anywhere">{path}</li>
      {/each}
    </ul>
  </Dialog>
{/if}
