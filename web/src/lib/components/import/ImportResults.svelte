<script lang="ts">
  import NoticeButton from '#lib/components/import/NoticeButton.svelte';
  import CopiedNotice from '#lib/components/import/CopiedNotice.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { importResults, type ImportFailure } from '#lib/import/results.ts';
  import type { ImportRun } from '#lib/import/run.svelte.ts';
  import { leftOutText } from '#lib/import/shots.ts';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { jobs } from '#lib/stores/jobs.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { copiesFirst, FREE_COPIES } from '#lib/import/card.ts';
  import { Button } from '@immich/ui';
  import { untrack } from 'svelte';

  let { run }: { run: ImportRun } = $props();

  const LISTED = 20;

  const jobId = $derived(run.record.job_id);
  const handled = $derived((run.job?.completed ?? 0) + (run.job?.failed ?? 0));
  const items = $derived((jobId && jobs.items[jobId]) || []);
  const results = $derived(importResults(run, items));
  const leftOut = $derived(leftOutText(run.items, run.options?.pairs));
  const copied = $derived(
    [
      copiesFirst() ? FREE_COPIES : 'You can disconnect the drive.',
      leftOut && `${leftOut} left out, as you chose.`
    ]
      .filter(Boolean)
      .join(' ')
  );
  const unread = $derived(run.failed.length);

  $effect(() => {
    void handled;
    if (jobId) void jobs.loadItems(jobId);
    void untrack(run.refresh).catch(() => undefined);
  });
</script>

{#snippet count(label: string, value: number, danger = false)}
  <div class="flex items-center justify-between border-b border-hairline py-2 text-label">
    <dt class="text-light-950">{label}</dt>
    <dd class="font-semibold tabular-nums {danger ? 'text-danger' : 'text-light-950'}">{value}</dd>
  </div>
{/snippet}

{#snippet list(entries: readonly ImportFailure[])}
  <ul class="flex flex-col gap-2">
    {#each entries.slice(0, LISTED) as entry (entry.id)}
      <li transition:reveal>
        <p class="truncate text-label text-light-950">{entry.name}</p>
        <p class="text-caption wrap-anywhere text-dark/65">{entry.reason}</p>
      </li>
    {/each}
  </ul>
  {#if entries.length > LISTED}
    <p class="text-caption text-dark/65">And {entries.length - LISTED} more.</p>
  {/if}
{/snippet}

<div in:appear class="flex flex-col gap-3">
  {#if unread > 0}
    <Notice
      color="warning"
      title="Keep your files for now."
      message="{countOf(unread, 'file')} could not be copied. The other {run.files.length -
        unread} are."
    />
  {:else}
    <CopiedNotice left={run.left} message={copied} />
  {/if}
  {#if results.waiting > 0}
    <div transition:reveal>
      <Notice
        color="warning"
        title="{countOf(results.waiting, 'item')} not in Immich yet."
        message="The server keeps {results.waiting === 1 ? 'it' : 'them'} until you try again."
      >
        <NoticeButton onclick={() => void importModule.again(run)}>Try again</NoticeButton>
      </Notice>
    </div>
  {/if}
  <dl>
    {@render count('Imported', results.imported)}
    {@render count('Already in Immich', results.already)}
    {#if results.failures.length > 0}
      {@render count('Failed', results.failures.length, true)}
    {/if}
  </dl>
  {#if results.failures.length > 0}
    <div class="flex items-start justify-between gap-3">
      <div class="min-w-0 flex-1">{@render list(results.failures)}</div>
      <Button
        size="tiny"
        variant="ghost"
        color="secondary"
        class="bg-light-200"
        onclick={() => void importModule.again(run)}
      >
        Try again
      </Button>
    </div>
  {/if}
  {#if results.warnings.length > 0}
    <section aria-label="Notes" class="flex flex-col gap-2">
      <h2 class="section-label text-dark/65">Imported, with notes</h2>
      {@render list(results.warnings)}
    </section>
  {/if}
</div>
