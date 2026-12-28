<script lang="ts">
  import {
    checkLibraries,
    confirmLibrary,
    type ExternalLibrary,
    type LibraryList
  } from '#lib/api/libraries.ts';
  import Notice from '#lib/components/Notice.svelte';
  import LibraryFix from '#lib/components/settings/LibraryFix.svelte';
  import SettingsGroup from '#lib/components/settings/SettingsGroup.svelte';
  import SettingsRow from '#lib/components/settings/SettingsRow.svelte';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { folderFixes, libraryStatus } from '#lib/settings/libraryStatus.ts';
  import { errorMessage } from '#lib/utils/errors.ts';
  import { Badge, Button } from '@immich/ui';
  import { onMount } from 'svelte';

  let list = $state.raw<LibraryList | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  const fixes = $derived(
    folderFixes(
      (list?.libraries ?? []).flatMap((library) =>
        library.paths.map((entry) => ({ library, entry }))
      )
    )
  );

  async function run(first?: () => Promise<void>): Promise<void> {
    if (busy) return;
    busy = true;
    error = null;
    try {
      await first?.();
      list = await checkLibraries();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    void run();
  });
</script>

{#snippet checkAction()}
  <Button
    size="tiny"
    variant="ghost"
    color="primary"
    class="touch:min-h-11"
    loading={busy}
    disabled={busy}
    onclick={() => void run()}
  >
    Check again
  </Button>
{/snippet}

{#snippet libraryRow(library: ExternalLibrary)}
  {#each library.paths as entry (entry.path)}
    {@const status = libraryStatus(entry)}
    {@const fix = fixes.find(({ folders }) => folders.at(-1)?.entry === entry)}
    <div transition:reveal>
      <SettingsRow label={library.name}>
        {#snippet detail()}
          {library.owner} · <span class="font-mono">{entry.path}</span>
        {/snippet}
        {#key entry.status}
          <span class="shrink-0" in:appear>
            <Badge size="tiny" shape="round" color={status.color} leadingIcon={status.icon}>
              {status.label}
            </Badge>
          </span>
        {/key}
      </SettingsRow>
      {#if fix}
        <div class="px-4 pb-4" transition:reveal>
          <LibraryFix
            folders={fix.folders}
            {busy}
            onCheck={() => void run()}
            onConfirm={(id) => void run(() => confirmLibrary(id))}
          />
        </div>
      {/if}
    </div>
  {:else}
    <SettingsRow
      label={library.name}
      hint="This library has no folder. Add one in Immich, then check again."
      muted
    />
  {/each}
{/snippet}

<SettingsGroup
  title="External libraries"
  note={list?.listed ? 'Found in Immich' : undefined}
  anchor="external-libraries"
  action={checkAction}
>
  {#if error}
    <div class="px-4 py-3" transition:reveal><Notice message={error} /></div>
  {:else if list && !list.listed}
    <div class="px-4 py-3" transition:reveal>
      <Notice
        color="warning"
        message="Immich did not give its list of libraries, so this one may be out of date."
      />
    </div>
  {/if}
  {#if list}
    {#each list.libraries as library (library.id)}
      {@render libraryRow(library)}
    {:else}
      <SettingsRow
        label="Immich has no external libraries"
        hint="Create one in Immich, then check again."
        muted
      />
    {/each}
  {:else if !error}
    <SettingsRow label="Checking…" muted />
  {/if}
</SettingsGroup>
