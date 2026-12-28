<script lang="ts">
  import ChooseAgain from '#lib/components/import/ChooseAgain.svelte';
  import NoticeButton from '#lib/components/import/NoticeButton.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { canChooseFolder } from '#lib/import/card.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import type { Hold, ImportRun } from '#lib/import/run.svelte.ts';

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
      <NoticeButton href="/login" target="_blank">Sign in</NoticeButton>
    {:else if run.hold === 'removed'}
      <ChooseAgain onChoose={(picked) => void importModule.relink(run, picked)}>
        {#snippet trigger(props)}
          <NoticeButton {...props}>
            {canChooseFolder() && layout.mode !== 'touch' ? 'Choose folder' : 'Choose files'}
          </NoticeButton>
        {/snippet}
      </ChooseAgain>
    {/if}
  </Notice>
{/if}
