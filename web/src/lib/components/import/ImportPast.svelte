<script lang="ts">
  import ChooseAgain from '#lib/components/import/ChooseAgain.svelte';
  import ConfirmDialog from '#lib/components/ConfirmDialog.svelte';
  import type { ImportSummary } from '#lib/api/imports.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { recentImports, recentText, unfinishedImports } from '#lib/import/past.ts';
  import { reorder, reveal } from '#lib/motion/reveal.ts';
  import { jobs } from '#lib/stores/jobs.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button, Icon, IconButton } from '@immich/ui';
  import { mdiClose, mdiSd } from '@mdi/js';
  import { onMount, type Snippet } from 'svelte';

  const RECENT = 10;
  const TOUCH = 'touch:h-11 touch:px-3 touch:text-label';

  let discarding = $state.raw<{ target: ImportSummary; done: boolean } | null>(null);
  let all = $state(false);

  const copying = $derived(new Set(importModule.copying.map((run) => run.record.id)));
  const unfinished = $derived(unfinishedImports(importModule.past, jobs.jobs, copying));
  const recent = $derived(recentImports(importModule.past));

  onMount(() => void importModule.refresh());
</script>

{#snippet row(name: string, text: string, actions: Snippet)}
  <Icon icon={mdiSd} size="20px" class="shrink-0 text-dark/65" aria-hidden="true" />
  <div class="min-w-0 flex-1">
    <p class="truncate text-label font-semibold text-light-950">{name || 'Import'}</p>
    <p class="truncate text-caption text-dark/65">{text}</p>
  </div>
  {@render actions()}
{/snippet}

{#snippet go(label: string, props: Record<string, unknown>)}
  <Button
    size="tiny"
    variant="ghost"
    color="secondary"
    class="bg-light-200 {TOUCH}"
    disabled={importModule.opening}
    {...props}
  >
    {label}
  </Button>
{/snippet}

{#if unfinished.length > 0}
  <section aria-labelledby="unfinished-imports" transition:reveal>
    <h3 id="unfinished-imports" class="section-label text-dark/65">Unfinished</h3>
    <ul>
      {#each unfinished as entry (entry.summary.id)}
        <li
          animate:reorder
          transition:reveal
          class="flex items-center gap-3 border-b border-hairline py-2.5"
        >
          {#snippet actions()}
            {#if entry.kind !== 'sending'}
              <Button
                size="tiny"
                variant="ghost"
                color="secondary"
                class={TOUCH}
                onclick={() => (discarding = { target: entry.summary, done: false })}
              >
                Discard
              </Button>
              {#if entry.kind === 'send'}
                {@render go('Try again', {
                  onclick: () => void importModule.resend(entry.summary)
                })}
              {:else}
                <ChooseAgain
                  onChoose={(picked) => void importModule.continue(entry.summary, picked)}
                >
                  {#snippet trigger(props)}{@render go('Continue', props)}{/snippet}
                </ChooseAgain>
              {/if}
            {/if}
          {/snippet}
          {@render row(entry.summary.name, entry.text, actions)}
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if recent.length > 0}
  <section aria-labelledby="recent-imports" transition:reveal>
    <h3 id="recent-imports" class="section-label text-dark/65">Recent</h3>
    <ul>
      {#each all ? recent : recent.slice(0, RECENT) as summary (summary.id)}
        <li
          animate:reorder
          transition:reveal
          class="flex items-center gap-3 border-b border-hairline py-2.5"
        >
          {#snippet actions()}
            <Button
              size="tiny"
              variant="ghost"
              color="secondary"
              class={TOUCH}
              href="/imports/{summary.id}"
            >
              Show photos
            </Button>
            <IconButton
              size="tiny"
              variant="ghost"
              color="secondary"
              shape="round"
              class="touch:size-11"
              icon={mdiClose}
              title="Remove from Recent"
              aria-label="Remove from Recent"
              onclick={() => (discarding = { target: summary, done: true })}
            />
          {/snippet}
          {@render row(summary.name, recentText(summary), actions)}
        </li>
      {/each}
    </ul>
    {#if recent.length > RECENT}
      <Button
        size="tiny"
        variant="ghost"
        color="secondary"
        class="mt-2 {TOUCH}"
        onclick={() => (all = !all)}
      >
        {all ? 'Show fewer' : `Show all ${recent.length}`}
      </Button>
    {/if}
  </section>
{/if}

{#if discarding}
  {@const { target, done } = discarding}
  <ConfirmDialog
    title={done ? 'Remove from Recent?' : 'Discard this import?'}
    confirmLabel={done ? 'Remove' : 'Discard'}
    color={done ? 'primary' : 'danger'}
    initialFocus="cancel"
    onCancel={() => (discarding = null)}
    onConfirm={() => {
      void importModule.discard(target);
      discarding = null;
    }}
  >
    {#if target.staged > 0}
      <p>
        {countOf(target.staged, 'copied file')} not in Immich yet will be deleted from the server.
      </p>
    {:else}
      <p>The import is removed from this list.</p>
    {/if}
    {#if target.sent > 0}
      <p>Photos already in Immich stay there and still count as imported.</p>
    {/if}
  </ConfirmDialog>
{/if}
