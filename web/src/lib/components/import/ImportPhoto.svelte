<script lang="ts">
  import { loupeGestures } from '#lib/browse/loupeGestures.ts';
  import type { LoupeStage } from '#lib/browse/loupeStage.ts';
  import { PaneViewport } from '#lib/browse/paneViewport.svelte.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';
  import type { Size } from '#lib/utils/geom.ts';
  import { FIT_VIEW, type View } from '#lib/utils/imageViewport.ts';

  let { src, alt, stage }: { src: string; alt: string; stage: LoupeStage } = $props();

  const CLOSER = 2;

  let natural = $state.raw<Size>({ w: 0, h: 0 });
  let view = $state.raw<View>(FIT_VIEW);

  const pane = new PaneViewport({
    natural: () => natural,
    sourceLong: () => Math.max(natural.w, natural.h),
    view: () => view
  });

  const gestures = pane.gestures({
    apply: (next) => (view = next),
    press: (event) => event.preventDefault(),
    tap: (event) => toggle(event),
    pointerTypes: ['mouse', 'pen']
  });

  const touchGestures = loupeGestures({
    ...pane.target,
    apply: (next) => (view = next),
    zoomLevel: closer,
    stage: () => stage
  });

  function closer(): number {
    return Math.max(ui.zoomLevel, pane.metrics.fitZoom * CLOSER);
  }

  function measured(size: Size): void {
    const before = pane.metrics.fitZoom;
    natural = size;
    if (view.zoom !== null) {
      view = { ...view, zoom: (view.zoom * pane.metrics.fitZoom) / before };
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    event.preventDefault();
    toggle();
  }

  function toggle(at?: { clientX: number; clientY: number }): void {
    const box = pane.target.element()?.getBoundingClientRect();
    if (!box) return;
    const middle = { clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 };
    if (pane.zoomed) view = FIT_VIEW;
    else gestures.zoomAt(at ?? middle, closer());
  }

  $effect(() => {
    importView.toggleZoom = () => toggle();
    return () => {
      importView.toggleZoom = null;
    };
  });
</script>

<div
  {@attach pane.attach}
  {@attach touchGestures}
  in:appear
  role="button"
  tabindex="0"
  aria-label={pane.label}
  class="no-callout h-full w-full overflow-hidden outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-inset {pane.cursor}"
  {...gestures.handlers}
  {onkeydown}
  onmousedown={(event) => event.preventDefault()}
>
  <img
    {src}
    {alt}
    draggable="false"
    class="h-full w-full object-contain select-none"
    style={pane.transform}
    onload={(event) => {
      const { naturalWidth: w, naturalHeight: h } = event.currentTarget as HTMLImageElement;
      measured({ w, h });
    }}
  />
</div>
