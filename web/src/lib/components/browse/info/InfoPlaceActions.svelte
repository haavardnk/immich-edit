<script lang="ts">
  import { allows, reasonFor } from '#lib/browse/capabilities.ts';
  import { copyLocationOf, pasteLocationOnto } from '#lib/browse/locationCopy.ts';
  import { locationOf, removeLocation } from '#lib/browse/locationOps.ts';
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import { appear } from '#lib/motion/reveal.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { locationClipboard } from '#lib/stores/locationClipboard.svelte.ts';
  import { locationPicker } from '#lib/stores/locationPicker.svelte.ts';
  import type { AssetSummary } from '#lib/types/album.ts';
  import { Button, IconButton } from '@immich/ui';
  import { mdiContentCopy, mdiContentPaste, mdiDeleteOutline, mdiMapMarkerOutline } from '@mdi/js';

  let { asset }: { asset: AssetSummary } = $props();

  const locked = $derived(!allows(asset, 'metadata'));
  const here = $derived(locationOf(asset.exifInfo));

  let edit = $state<HTMLElement | null>(null);

  async function remove(): Promise<void> {
    if (await removeLocation([asset])) edit?.focus();
  }
</script>

<div class="mt-2 flex items-center gap-1">
  <DisabledReason {locked} reason={reasonFor('metadata')} class="flex">
    <Button
      bind:ref={edit}
      size="small"
      variant="outline"
      color="secondary"
      leadingIcon={mdiMapMarkerOutline}
      class="touch:h-11"
      disabled={locked}
      onclick={() => locationPicker.open([asset])}
    >
      {here ? 'Edit location' : 'Set location'}
    </Button>
  </DisabledReason>
  {#if here}
    <span class="flex" transition:appear>
      <IconButton
        size="small"
        variant="ghost"
        color="secondary"
        icon={mdiContentCopy}
        class="touch:size-11"
        title={hint('Copy location', 'copyLocation')}
        aria-label="Copy location"
        onclick={() => copyLocationOf(asset)}
      />
    </span>
  {/if}
  {#if locationClipboard.copied}
    <DisabledReason {locked} reason={reasonFor('metadata')} class="flex">
      <IconButton
        size="small"
        variant="ghost"
        color="secondary"
        icon={mdiContentPaste}
        class="touch:size-11"
        title={hint('Paste location', 'pasteLocation')}
        aria-label="Paste location"
        disabled={locked}
        onclick={() => void pasteLocationOnto([asset])}
      />
    </DisabledReason>
  {/if}
  {#if here}
    <span class="flex" transition:appear>
      <DisabledReason {locked} reason={reasonFor('metadata')} class="flex">
        <IconButton
          size="small"
          variant="ghost"
          color="secondary"
          icon={mdiDeleteOutline}
          class="touch:size-11"
          title="Remove location"
          aria-label="Remove location"
          disabled={locked}
          onclick={() => void remove()}
        />
      </DisabledReason>
    </span>
  {/if}
</div>
