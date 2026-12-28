<script lang="ts">
  import Notice from '#lib/components/Notice.svelte';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { chooseFolder } from '#lib/import/pick.ts';
  import type { Hold, ImportRun } from '#lib/import/run.svelte.ts';
  import { Button } from '@immich/ui';

  let { run }: { run: ImportRun } = $props();

  const progress = $derived(`${run.copiedShots} of ${run.total}`);
  const texts = $derived<Record<Hold, { title: string; message: string }>>({
    offline: {
      title: 'Waiting for the server.',
      message: 'Copying continues where it stopped when the connection is back.'
    },
    full: {
      title: 'Waiting for Immich to catch up.',
      message: 'Copying continues when there is room on the server.'
    },
    signedOut: { title: 'Sign in to continue.', message: `${progress} are copied and kept.` },
    removed: {
      title: 'The files can no longer be read.',
      message: `${progress} were copied. Connect the drive again to continue.`
    }
  });
</script>

{#if run.hold}
  <Notice color="warning" {...texts[run.hold]}>
    {#if run.hold === 'signedOut'}
      <Button
        size="tiny"
        variant="ghost"
        color="secondary"
        class="-ml-2 px-2"
        href="/login"
        target="_blank"
      >
        Sign in
      </Button>
    {:else if run.hold === 'removed'}
      <Button
        size="tiny"
        variant="ghost"
        color="secondary"
        class="-ml-2 px-2"
        onclick={() => void importModule.relink(run, chooseFolder())}
      >
        Choose folder
      </Button>
    {/if}
  </Notice>
{/if}
