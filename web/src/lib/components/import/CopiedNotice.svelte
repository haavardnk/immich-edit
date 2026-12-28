<script lang="ts">
  import LeftFiles from '#lib/components/import/LeftFiles.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import type { CardFile } from '#lib/import/card.ts';
  import { countOf } from '#lib/utils/plural.ts';

  let { left, message }: { left: readonly CardFile[]; message: string } = $props();

  const title = 'Your files are copied.';
</script>

{#if left.length > 0}
  <LeftFiles
    files={left}
    color="success"
    {title}
    message="{message} {countOf(left.length, 'file')} Immich does not accept {left.length === 1
      ? 'was'
      : 'were'} not copied."
  />
{:else}
  <Notice color="success" {title} {message} />
{/if}
