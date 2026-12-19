<script lang="ts">
  import { hdrDisplay } from '#lib/device/hdrDisplay.svelte.ts';
  import HdrTag from '#lib/components/HdrTag.svelte';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';

  const shown = $derived(
    hdrDisplay.shows &&
      editor.hdr.enabled &&
      !editor.showingOriginal &&
      !editor.gamutWarn &&
      !ui.clipWarn &&
      !ui.hdrRange &&
      editor.maskOverlayLayerId === null
  );
</script>

{#if shown}
  <HdrTag class="me-1" />
{/if}
