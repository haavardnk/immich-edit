<script lang="ts">
  import { immichPreviewUrl } from '#lib/api/assets.ts';
  import { canStepLoupe, stepLoupe } from '#lib/browse/loupeNav.ts';
  import { captureLoupe } from '#lib/browse/loupeZoom.ts';
  import type { LoupeStage } from '#lib/browse/loupeStage.ts';
  import type { StepDelta } from '#lib/browse/loupeSwipe.ts';
  import { runCommand } from '#lib/commands/command.ts';
  import { loupeClose } from '#lib/commands/loupe/dismiss.ts';
  import SwipeTrack from '#lib/components/browse/SwipeTrack.svelte';
  import { browseView } from '#lib/stores/browseView.svelte.ts';
  import { browsing } from '#lib/stores/browsing.svelte.ts';
  import type { AssetSummary } from '#lib/types/album.ts';
  import type { Snippet } from 'svelte';

  let {
    id,
    scrim,
    children
  }: {
    id: string;
    scrim: () => HTMLElement | null;
    children: Snippet<[LoupeStage]>;
  } = $props();

  const neighbours = $derived([
    ...neighbour(-1, browsing.prevOf(id)),
    ...neighbour(1, browsing.nextOf(id))
  ]);

  function neighbour(side: StepDelta, asset: AssetSummary | null) {
    return asset ? [{ side, src: immichPreviewUrl(asset) }] : [];
  }

  function dismiss(): void {
    captureLoupe(id);
    runCommand(loupeClose);
  }
</script>

<SwipeTrack
  {neighbours}
  {scrim}
  canStep={(delta) => canStepLoupe(id, delta)}
  current={() => browseView.loupeId}
  step={stepLoupe}
  {dismiss}
  openInfo={() => browseView.setLoupeInfoOpen(true)}
  {children}
/>
