<script lang="ts">
  import SetupLine from '#lib/components/settings/SetupLine.svelte';
  import { docsUrl } from '#lib/docs.ts';
  import { missingGroup, mountFolders, type LibraryFolder } from '#lib/settings/libraryStatus.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button, Link } from '@immich/ui';
  import type { Snippet } from 'svelte';

  let {
    folders,
    busy,
    onCheck,
    onConfirm,
    header,
    actions
  }: {
    folders: [LibraryFolder, ...LibraryFolder[]];
    busy: boolean;
    onCheck: () => void;
    onConfirm: (library: string) => void;
    header?: Snippet;
    actions?: Snippet;
  } = $props();

  const { library, entry } = $derived(folders[0]);
  const several = $derived(folders.length > 1);
  const mounts = $derived(mountFolders(folders.map(({ entry }) => entry.path)));
</script>

{#snippet volumeLines()}
  {#each mounts as mount (mount)}
    <SetupLine copy={`- /your/folder:${mount}`} name="volume line">
      - <span class="text-primary">/your/folder</span>:{mount}
    </SetupLine>
  {/each}
{/snippet}

<div class="flex flex-col gap-2 rounded-xl bg-light-200 p-3 text-xs leading-relaxed text-dark/80">
  {@render header?.()}
  {#if entry.status === 'not_mounted'}
    <h3 class="text-label font-semibold text-light-950">
      Give immich-edit {several ? 'these folders' : 'this folder'}
    </h3>
    <ol class="list-decimal space-y-2 ps-5">
      <li>
        {#if several}
          Find the lines that hold these folders under <code>volumes</code> in Immich's compose file.
          One line can hold several.
        {:else}
          Find the line that holds <code>{entry.path}</code> under <code>volumes</code> in Immich's compose
          file. It can name a folder above it.
        {/if}
      </li>
      <li class="space-y-1.5">
        <p>
          Add the same {several ? 'lines' : 'line'} to immich-edit, without <code>:ro</code>. For
          example:
        </p>
        {@render volumeLines()}
      </li>
      <li>Restart immich-edit, then check again.</li>
    </ol>
  {:else if entry.status === 'read_only'}
    <h3 class="text-label font-semibold text-light-950">Mounted read-only</h3>
    <p>
      Remove <code>:ro</code> from {several ? 'the lines that hold these folders' : 'this line'} in immich-edit's
      compose file, then restart it. Immich needs write access too, or it loses tags and ratings.
    </p>
    {#each mounts as mount (mount)}
      <SetupLine copy={`- /your/folder:${mount}`} name="line without :ro">
        - /your/folder:{mount}<span class="text-primary line-through">:ro</span>
      </SetupLine>
    {/each}
  {:else if entry.status === 'no_permission'}
    {@const group = missingGroup(entry.folder, entry.process)}
    <h3 class="text-label font-semibold text-light-950">No permission to write</h3>
    <p>
      {#if entry.folder}
        The folder belongs to {entry.folder} and immich-edit runs as {entry.process}.
      {:else}
        immich-edit runs as {entry.process} and may not open this folder.
      {/if}
    </p>
    <ol class="list-decimal space-y-2 ps-5">
      {#if group}
        <li class="space-y-1.5">
          <p>Add this to immich-edit in its compose file, then restart it:</p>
          <SetupLine copy={`group_add: ["${group}"]`} name="group line">
            group_add: ["<span class="text-primary">{group}</span>"]
          </SetupLine>
        </li>
      {/if}
      <li class="space-y-1.5">
        <p>Let the folder's group write to it, with this command on the server:</p>
        <SetupLine copy="sudo chmod -R g+rwX /your/folder" name="command">
          sudo chmod -R g+rwX <span class="text-primary">/your/folder</span>
        </SetupLine>
      </li>
    </ol>
    <p>
      <Link href={docsUrl('hosting/external-libraries/#permissions')} class="text-primary">
        Other ways to give access
      </Link>
    </p>
  {:else if entry.status === 'other_folder'}
    <h3 class="text-label font-semibold text-light-950">This is not the folder Immich uses</h3>
    <p>
      None of {countOf(entry.known, 'known photo')} were found in it. Give this line the same folder as
      in Immich's compose file, then restart immich-edit:
    </p>
    {@render volumeLines()}
  {:else if entry.status === 'owner_needed'}
    <p>
      The folder is here, but Immich only shows its photos to {library.owner || 'its owner'}. The
      check finishes when they open Import in immich-edit.
    </p>
  {:else if entry.status === 'empty'}
    <h3 class="text-label font-semibold text-light-950">Is this the right folder?</h3>
    <p>
      Immich has no photos from this folder yet, so immich-edit can't tell. Confirm it once if
      <code>{entry.path}</code> is the same folder in both compose files.
    </p>
  {:else if entry.status === 'app_data'}
    <h3 class="text-label font-semibold text-light-950">immich-edit keeps its own data here</h3>
    <p>Mount the library at a path of its own in both compose files.</p>
  {:else if entry.status === 'failed'}
    <h3 class="text-label font-semibold text-light-950">The check did not finish</h3>
    <p>{entry.message}</p>
  {/if}
  <div class="flex gap-2">
    {#if entry.status === 'empty'}
      <Button
        size="tiny"
        class="touch:min-h-11"
        disabled={busy}
        onclick={() => onConfirm(library.id)}
      >
        This is the right folder
      </Button>
    {/if}
    <Button
      size="tiny"
      variant="ghost"
      color="secondary"
      class="bg-light-300 touch:min-h-11"
      loading={busy}
      disabled={busy}
      onclick={onCheck}
    >
      Check again
    </Button>
    {@render actions?.()}
  </div>
</div>
