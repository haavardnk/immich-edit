<script lang="ts">
  import PanelResize from '#lib/components/shell/PanelResize.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { mapPanel } from '#lib/map/mapPanel.svelte.ts';
  import type { Snippet } from 'svelte';

  let { label, shown, children }: { label: string; shown: boolean; children: Snippet } = $props();

  let resizing = $state(false);
</script>

<div
  class="relative flex shrink-0 overflow-hidden {resizing
    ? ''
    : 'motion-safe:transition-[width] motion-safe:duration-base motion-safe:ease-out'}"
  style:width="{shown ? mapPanel.width : 0}px"
>
  <aside
    aria-label={label}
    aria-hidden={!shown || undefined}
    inert={!shown}
    class="relative flex h-full shrink-0 flex-col border-s border-hairline bg-light"
    style:width="{mapPanel.width}px"
  >
    {#if layout.mode === 'desktop'}
      <PanelResize
        panel={mapPanel}
        label="Resize photos panel"
        side="left"
        onResizing={(active) => (resizing = active)}
      />
    {/if}
    {@render children()}
  </aside>
</div>
