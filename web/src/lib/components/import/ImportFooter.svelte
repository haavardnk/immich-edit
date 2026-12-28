<script lang="ts">
  import type { Destination } from '#lib/api/imports.ts';
  import LeftFiles from '#lib/components/import/LeftFiles.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import { importChecks } from '#lib/import/checks.ts';
  import { importDestination } from '#lib/import/destination.svelte.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { importOptions } from '#lib/import/options.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { leftOutText, mediaText } from '#lib/import/shots.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { fmtSize } from '#lib/utils/exif.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button } from '@immich/ui';
  import { mdiDownload } from '@mdi/js';

  let { scan }: { scan: CardScan } = $props();

  const { choice } = $derived(importDestination);
  const checks = $derived(
    importChecks(
      scan,
      choice ? { choice, excludedBy: importDestination.layout?.excluded_by ?? null } : null
    )
  );
  const target = $derived(
    !importOptions.toLibrary
      ? 'To your Immich library'
      : choice
        ? `To ${[choice.name, ...folderNames(importOptions.form.destination)].join(' › ')}`
        : 'Choose a destination to import'
  );
  const count = $derived(scan.chosen.length);
  const leftOut = $derived(leftOutText(scan.chosen, importOptions.form.pairs));
  const trashed = $derived(scan.trashed.filter((item) => !scan.selection.has(item.id)));
  const blocked = $derived(
    scan.busy ||
      scan.removed ||
      count === 0 ||
      importOptions.error !== null ||
      (importOptions.toLibrary && !choice) ||
      importDestination.error !== null ||
      checks.some(({ color }) => color === 'danger')
  );

  function folderNames(destination: Destination | null): string[] {
    return destination?.folder.split('/').filter(Boolean) ?? [];
  }
</script>

<div class="flex flex-col gap-2 border-t border-hairline px-3 py-3">
  {#if scan.removed}
    <div transition:reveal role="alert">
      <Notice
        color="warning"
        title="The files can no longer be read."
        message="Connect the drive again to continue."
      />
    </div>
  {/if}
  {#if trashed.length > 0}
    <div transition:reveal>
      <Notice
        color="info"
        title="{countOf(trashed.length, 'photo')} {trashed.length === 1
          ? 'is'
          : 'are'} in the Immich trash."
      >
        <Button
          size="tiny"
          variant="ghost"
          color="secondary"
          class="-ml-2 px-2"
          onclick={scan.restoreTrashed}
        >
          Select to restore
        </Button>
      </Notice>
    </div>
  {/if}
  {#if scan.left.length > 0}
    <LeftFiles files={scan.left} />
  {/if}
  {#each checks as check (check.id)}
    <div transition:reveal>
      <Notice color={check.color} title={check.title} message={check.message} />
    </div>
  {/each}
  <div>
    <p class="text-label font-semibold text-light-950" aria-live="polite">
      {count === 0 ? 'Nothing selected' : `${mediaText(scan.chosen)} · ${fmtSize(scan.chosenSize)}`}
    </p>
    <p class="text-caption text-dark/65">
      {target}{leftOut ? ` · ${leftOut} left out` : ''}
    </p>
  </div>
  <Button
    size="small"
    fullWidth
    leadingIcon={mdiDownload}
    loading={importModule.starting}
    disabled={blocked}
    onclick={() => void importModule.start()}
  >
    {count === 0 ? 'Import' : `Import ${count}`}
  </Button>
</div>
