<script lang="ts">
  import { hdrDisplay } from '#lib/device/hdrDisplay.svelte.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';

  const shown = $derived(
    hdrDisplay.shows &&
      editor.edits.hdr.enabled &&
      !editor.showingOriginal &&
      !editor.gamutWarn &&
      !ui.clipWarn &&
      !ui.hdrRange &&
      editor.maskOverlayLayerId === null
  );
</script>

{#if shown}
  <span
    transition:appear
    class="me-1 inline-flex h-4.5 items-center rounded-md bg-dark px-1.5 text-micro font-semibold tracking-wide text-light"
    data-hdr-badge
  >
    HDR
  </span>
{/if}
