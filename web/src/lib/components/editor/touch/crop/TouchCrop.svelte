<script lang="ts">
  import { appear } from '#lib/motion/reveal.ts';
  import { useGeometrySession } from '#lib/panels/geometry/geometrySession.svelte.ts';
  import { ratioEntry } from '#lib/panels/geometry/ratioEntry.svelte.ts';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';
  import { firstFocusable } from '#lib/utils/focusable.ts';
  import CropDial from './CropDial.svelte';
  import CropTools from './CropTools.svelte';
  import RatioEntry from './RatioEntry.svelte';
  import RatioSheet from './RatioSheet.svelte';
  import UprightTray from './UprightTray.svelte';

  let { stacked = false }: { stacked?: boolean } = $props();

  useGeometrySession();

  let ratioOpen = $state(false);
  let returning = false;

  $effect.pre(() => {
    if (ratioEntry.open) returning = true;
  });

  function openCustom(): void {
    ratioOpen = false;
    ratioEntry.start();
  }

  function returnFocus(element: HTMLElement): void {
    if (!returning) return;
    returning = false;
    if (element.contains(document.activeElement)) return;
    firstFocusable(element)?.focus({ preventScroll: true });
  }
</script>

{#if editor.geometrySession}
  {@const sess = editor.geometrySession}
  <div class="flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain scrollbar-hidden">
    {#if ratioEntry.open}
      <RatioEntry />
    {:else}
      <div class="flex flex-1 flex-col" in:appear>
        {#if ui.geometryTool === 'upright'}
          <UprightTray {sess} />
        {:else}
          <CropDial {sess} fill={!stacked} />
        {/if}
        <div class={['shrink-0', !stacked && 'mt-auto']} {@attach returnFocus}>
          <CropTools onratio={() => (ratioOpen = true)} />
        </div>
      </div>
    {/if}
  </div>
{/if}
<RatioSheet open={ratioOpen} onOpenChange={(next) => (ratioOpen = next)} oncustom={openCustom} />
