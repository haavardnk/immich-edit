<script lang="ts">
  import SheetHandle from '#lib/components/sheet/SheetHandle.svelte';
  import { sheetMotion } from '#lib/components/sheet/sheetMotion.ts';
  import { nextDetent } from '#lib/components/sheet/sheetSnap.ts';
  import { clickGuard } from '#lib/gestures/clickGuard.ts';
  import { gestures } from '#lib/gestures/gestures.ts';
  import { panRecognizer } from '#lib/gestures/pan.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { touchUi, TRAY_DETENTS } from '#lib/stores/touchUi.svelte.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';
  import { valueEntry } from '#lib/stores/valueEntry.svelte.ts';
  import { untrack } from 'svelte';
  import TouchPanel from './TouchPanel.svelte';

  const FLOOR = 73;
  const COMPACT = 350;
  const EXPANDED_SHARE = 0.62;
  const MIN_PHOTO = 200;
  const ENTRY = 260;
  const LABELS = ['Compact', 'Expanded'] as const;

  let {
    available,
    docked,
    lift,
    hold = false
  }: { available: number; docked: number; lift: number; hold?: boolean } = $props();

  const guard = clickGuard();
  const ceiling = $derived(Math.max(FLOOR, available - MIN_PHOTO));
  let base = $state<number | null>(null);
  const heights = $derived.by(() => {
    const room = base ?? docked;
    const top = base === null ? ceiling : Math.max(FLOOR, base - MIN_PHOTO);
    const shift = base === null ? 0 : base - available;
    const expanded = Math.max(FLOOR, Math.min(room * EXPANDED_SHARE, room - MIN_PHOTO));
    return [Math.min(COMPACT, expanded), expanded].map((height) =>
      Math.max(FLOOR, Math.min(height + lift, top) - shift)
    );
  });
  const current = $derived(TRAY_DETENTS.indexOf(touchUi.detent));
  const entry = $derived(valueEntry.target !== null);
  const rest = $derived.by(() => {
    if (available <= 0) return FLOOR;
    if (entry) return Math.min(ENTRY, ceiling);
    return heights[current] ?? FLOOR;
  });

  $effect.pre(() => {
    const holding = hold;
    untrack(() => {
      base = holding ? (base ?? available) : null;
    });
  });

  function snap(index: number): void {
    const detent = TRAY_DETENTS[index];
    if (detent) touchUi.setDetent(detent);
  }

  const motion = sheetMotion({
    heights: () => heights,
    rest: () => rest,
    available: () => available,
    dismissable: () => !entry && base === null,
    grab: guard.arm,
    snap,
    dismiss: ui.collapsePanels
  });

  const drag = gestures({
    recognizers: [
      panRecognizer({
        lockAxis: true,
        start: motion.begin,
        move: motion.follow,
        end: motion.release,
        cancel: motion.abort
      })
    ]
  });

  function step(): void {
    if (entry) {
      valueEntry.close(true);
      return;
    }
    snap(nextDetent(current, TRAY_DETENTS.length));
  }

  let settled = untrack(() => touchUi.detent);

  $effect(() => {
    const height = rest;
    const detent = touchUi.detent;
    if (motion.dragging()) return;
    const moved = !entry && detent !== settled;
    settled = detent;
    if (moved) void motion.settle(height);
    else motion.rest(height);
  });
</script>

<section
  aria-label="Adjustments"
  data-swap="tray"
  data-detent={touchUi.detent}
  transition:reveal
  class="flex shrink-0 flex-col overflow-hidden rounded-t-2xl border-t border-hairline bg-editor-panel motion-safe:data-snapping:transition-[height] motion-safe:data-snapping:duration-base motion-safe:data-snapping:ease-standard"
  {@attach motion.panel}
>
  <div class="flex-none select-none" data-tray-handle {@attach guard.attachment}>
    <SheetHandle
      label="Resize adjustments"
      steppable
      detentText={entry ? 'Keypad' : (LABELS[current] ?? '')}
      {drag}
      onstep={step}
    />
  </div>
  <div class="flex min-h-0 flex-1 flex-col">
    <TouchPanel onretap={step} />
  </div>
</section>
