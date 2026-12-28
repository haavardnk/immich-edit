<script lang="ts">
  import ResizeHandle from '#lib/components/shell/ResizeHandle.svelte';
  import type { PanelWidth } from '#lib/stores/panelWidth.svelte.ts';

  let {
    panel,
    label,
    side,
    onResizing
  }: {
    panel: PanelWidth;
    label: string;
    side: 'left' | 'right';
    onResizing?: (active: boolean) => void;
  } = $props();
</script>

<ResizeHandle
  {label}
  orientation="horizontal"
  grow={side === 'left' ? 'start' : 'end'}
  value={panel.width}
  min={panel.bounds.min}
  max={panel.bounds.max}
  step={16}
  shiftStep={32}
  class="absolute inset-y-0 z-40 w-3 cursor-col-resize bg-transparent outline-none after:absolute after:inset-y-0 after:w-px after:transition-colors hover:after:bg-primary focus-visible:after:bg-primary {side ===
  'left'
    ? 'left-0 after:left-0'
    : 'right-0 after:right-0'}"
  activeClass="after:bg-primary"
  onLive={(width) => {
    onResizing?.(true);
    panel.resize(width);
  }}
  onCommit={() => {
    onResizing?.(false);
    panel.persist();
  }}
/>
