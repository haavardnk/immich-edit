<script lang="ts">
  import CopiedNotice from '#lib/components/import/CopiedNotice.svelte';
  import ImportHold from '#lib/components/import/ImportHold.svelte';
  import ImportResults from '#lib/components/import/ImportResults.svelte';
  import ImportStep from '#lib/components/import/ImportStep.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import { etaText } from '#lib/components/jobs/jobFormat.ts';
  import { folderName } from '#lib/browse/folders.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { albumName } from '#lib/import/optionsText.ts';
  import type { ImportRun } from '#lib/import/run.svelte.ts';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { fmtSize } from '#lib/utils/exif.ts';
  import { Button } from '@immich/ui';
  import { mdiCloudUploadOutline, mdiSd } from '@mdi/js';

  let { run }: { run: ImportRun } = $props();

  const album = $derived(run.options?.album_ids[0]);
  const root = $derived(run.record.library_root);
  const ahead = $derived(importModule.ahead);
  const speed = $derived(fmtSize(run.bytesPerSecond));
  const copyText = $derived(
    [
      `${fmtSize(run.copiedBytes) ?? '0 MB'} of ${fmtSize(run.record.size)}`,
      run.state === 'copying' && !run.paused && speed ? `${speed}/s` : null,
      run.state === 'copying' && !run.paused && run.secondsLeft !== null
        ? etaText(run.secondsLeft)
        : null
    ]
      .filter(Boolean)
      .join(' · ')
  );
</script>

<div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-3 py-3">
  {#if run.settled}
    <ImportResults {run} />
  {:else}
    {#if run.hold}
      <div transition:reveal><ImportHold {run} /></div>
    {:else if ahead}
      <div transition:reveal>
        <Notice
          color="info"
          title="{run.record.name} starts after {ahead.record.name}."
          message="Keep the files of both within reach."
        />
      </div>
    {:else if run.state === 'copying'}
      <div transition:reveal>
        <Notice
          color="warning"
          title="Keep this tab open while files are copied."
          message="Leave the drive they are on connected. You can keep working in immich-edit."
        />
      </div>
    {:else if run.state === 'stopped'}
      <div transition:reveal>
        <Notice
          color="warning"
          title="Copying stopped."
          message="{run.copiedShots} of {run.total} are copied and kept."
        />
      </div>
    {:else if run.failed.length === 0 && run.state === 'copied'}
      <div transition:reveal>
        <CopiedNotice
          left={run.left}
          message="You can close this tab and disconnect the drive. The server does the rest."
        />
      </div>
    {/if}
    <ImportStep
      icon={mdiSd}
      title={run.paused && !run.hold ? 'Paused' : 'Copying files'}
      done={run.copiedShots}
      total={run.total}
      text={copyText}
    />
    <ImportStep
      icon={mdiCloudUploadOutline}
      title={root ? `Writing to ${folderName(root)}` : 'Adding to Immich'}
      done={run.added}
      total={run.total}
      text={root
        ? 'Runs on the server. Album, tags and preset follow when Immich finds the files.'
        : 'Runs on the server. Album, tags and preset are applied as photos arrive.'}
    />
  {/if}
</div>
<div class="flex gap-2 border-t border-hairline px-3 py-3">
  {#if run.settled}
    <div in:appear class="flex w-full flex-col gap-2">
      {#if album}
        <Button size="small" fullWidth href="/albums/{album}">
          Open {albumName(album) ?? 'album'}
        </Button>
      {:else if run.record.files.some(({ asset_id }) => asset_id)}
        <div transition:reveal>
          <Button size="small" fullWidth href="/imports/{run.record.id}">Show photos</Button>
        </div>
      {/if}
      <Button
        size="small"
        fullWidth
        variant="ghost"
        color="secondary"
        class="bg-light-200"
        onclick={importModule.leave}
      >
        Import more files
      </Button>
    </div>
  {:else if run.active}
    <Button
      size="small"
      fullWidth
      variant="ghost"
      color="secondary"
      class="bg-light-200"
      disabled={run.state === 'queued' || run.hold === 'removed'}
      onclick={() => (run.paused ? run.resume() : run.pause())}
    >
      {run.paused && run.hold !== 'removed' ? 'Resume' : 'Pause'}
    </Button>
    <Button
      size="small"
      fullWidth
      variant="ghost"
      color="secondary"
      class="bg-light-200"
      onclick={run.stop}
    >
      Stop
    </Button>
  {:else}
    {#if run.state === 'stopped'}
      <Button size="small" fullWidth onclick={() => void importModule.again(run)}>Continue</Button>
    {/if}
    <Button
      size="small"
      fullWidth
      variant="ghost"
      color="secondary"
      class="bg-light-200"
      onclick={importModule.leave}
    >
      Import more files
    </Button>
  {/if}
</div>
