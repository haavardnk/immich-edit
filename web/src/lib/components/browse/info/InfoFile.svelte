<script lang="ts">
  import { frameHdr } from '#lib/browse/frameHdr.svelte.ts';
  import { hdrRowText } from '#lib/browse/info/hdrRow.ts';
  import InfoSection from '#lib/components/browse/info/InfoSection.svelte';
  import { appear } from '#lib/motion/reveal.ts';
  import { copyText } from '#lib/utils/copyText.ts';
  import type { AssetSummary } from '#lib/types/album.ts';
  import { Button } from '@immich/ui';
  import { mdiContentCopy } from '@mdi/js';

  let { asset }: { asset: AssetSummary } = $props();

  const path = $derived(asset.originalPath ?? asset.originalFileName);
  const hdr = $derived(hdrRowText(frameHdr.facts(asset.id)));
</script>

<InfoSection title="File">
  <p class="font-mono text-caption break-all text-light-950/80 touch:text-label">{path}</p>
  {#if asset.originalPath}
    <Button
      size="tiny"
      variant="ghost"
      color="primary"
      leadingIcon={mdiContentCopy}
      class="-ms-2 h-7 w-fit px-2 text-xs touch:h-11 touch:text-sm"
      onclick={() => asset.originalPath && void copyText(asset.originalPath, 'file path')}
    >
      Copy path
    </Button>
  {/if}
  {#if hdr}
    <dl transition:appear class="flex min-w-0 items-center justify-between gap-4 touch:min-h-9">
      <dt class="shrink-0 text-xs text-light-950/65 touch:text-body">HDR</dt>
      <dd
        class="text-right text-xs font-medium text-light-950/90 tabular-nums touch:text-body"
        data-testid="info-hdr"
      >
        {hdr}
      </dd>
    </dl>
  {/if}
</InfoSection>
