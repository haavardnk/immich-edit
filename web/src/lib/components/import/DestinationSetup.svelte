<script lang="ts">
  import LibraryFix from '#lib/components/settings/LibraryFix.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import { importDestination } from '#lib/import/destination.svelte.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { libraryStatus } from '#lib/settings/libraryStatus.ts';
  import { settingsHref } from '#lib/settings/pages.ts';
  import { session } from '#lib/stores/session.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Badge, Button } from '@immich/ui';

  const { fixes, busy } = $derived(importDestination);
  const mine = $derived(
    new Set(fixes.flatMap(({ folders }) => folders.map(({ library }) => library.id))).size
  );
  const message = $derived(
    mine > 0
      ? `Immich has ${countOf(mine, 'library', 'libraries')} of yours.${session.isAdmin ? '' : ' Ask your admin to set this up.'}`
      : session.isAdmin
        ? 'Create one in Immich that belongs to you, then check again.'
        : 'Ask your admin to create one for you in Immich and check it in the settings here.'
  );
</script>

{#snippet checkAgain()}
  <Button
    size="tiny"
    variant="ghost"
    color="secondary"
    class="bg-light-300"
    loading={busy}
    disabled={busy}
    onclick={() => void importDestination.check()}
  >
    Check again
  </Button>
{/snippet}

{#snippet openSettings()}
  <Button
    size="tiny"
    variant="ghost"
    color="secondary"
    href={settingsHref('administration', 'external-libraries')}
  >
    Open settings
  </Button>
{/snippet}

<div class="flex flex-col gap-2">
  <Notice color="info" title="No external library is ready yet." {message}>
    {#if !session.isAdmin || mine === 0}
      <div class="mt-1">{@render checkAgain()}</div>
    {/if}
  </Notice>
  {#each fixes as { id, folders } (id)}
    {#snippet header()}
      {#each folders as { library, entry }, index (`${library.id}:${entry.path}`)}
        {@const status = libraryStatus(entry)}
        <div transition:reveal>
          <div class="flex items-center justify-between gap-2">
            <p class="truncate font-semibold text-light-950">{library.name}</p>
            {#if index === 0}
              <Badge
                size="tiny"
                shape="round"
                color={status.color}
                leadingIcon={status.icon}
                class="shrink-0 whitespace-nowrap"
              >
                {status.label}
              </Badge>
            {/if}
          </div>
          <p class="font-mono text-micro wrap-anywhere">{entry.path}</p>
        </div>
      {/each}
    {/snippet}
    <div transition:reveal>
      {#if session.isAdmin}
        <LibraryFix
          {folders}
          {busy}
          {header}
          actions={openSettings}
          onCheck={() => void importDestination.check()}
          onConfirm={(library) => void importDestination.confirm(library)}
        />
      {:else}
        <div class="rounded-xl bg-light-200 p-3 text-xs text-dark/80">{@render header()}</div>
      {/if}
    </div>
  {/each}
</div>
