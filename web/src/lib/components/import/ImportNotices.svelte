<script lang="ts">
  import NoticeButton from '#lib/components/import/NoticeButton.svelte';
  import LeftFiles from '#lib/components/import/LeftFiles.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import { importChecks } from '#lib/import/checks.ts';
  import { importOptions } from '#lib/import/options.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { countOf } from '#lib/utils/plural.ts';

  let {
    scan,
    only,
    class: className
  }: { scan: CardScan; only?: 'blocking' | 'other'; class: string } = $props();

  const blocking = $derived(only !== 'other');
  const other = $derived(only !== 'blocking');
  const checks = $derived(
    importChecks(scan).filter(({ color }) => (color === 'danger' ? blocking : other))
  );
  const trashed = $derived(scan.trashed.filter((item) => !scan.selection.has(item.id)));
  const filename = $derived(only === 'blocking' ? importOptions.error : null);
  const any = $derived(
    checks.length > 0 ||
      filename !== null ||
      (blocking && scan.removed) ||
      (other && trashed.length + scan.left.length > 0)
  );
</script>

{#if any}
  <div transition:reveal class={className}>
    {#if filename}
      <div transition:reveal role="alert">
        <Notice color="danger" title="The filename cannot be used." message={filename} />
      </div>
    {/if}
    {#if blocking && scan.removed}
      <div transition:reveal role="alert">
        <Notice
          color="warning"
          title="The files can no longer be read."
          message="Connect the drive again to continue."
        />
      </div>
    {/if}
    {#if other && trashed.length > 0}
      <div transition:reveal>
        <Notice
          color="info"
          title="{countOf(trashed.length, 'photo')} {trashed.length === 1
            ? 'is'
            : 'are'} in the Immich trash."
        >
          <NoticeButton onclick={scan.restoreTrashed}>Select to restore</NoticeButton>
        </Notice>
      </div>
    {/if}
    {#if other && scan.left.length > 0}
      <LeftFiles files={scan.left} />
    {/if}
    {#each checks as check (check.id)}
      <div transition:reveal>
        <Notice color={check.color} title={check.title} message={check.message} />
      </div>
    {/each}
  </div>
{/if}
