<script lang="ts">
  import SwipeTrack from '#lib/components/browse/SwipeTrack.svelte';
  import ImportPhoto from '#lib/components/import/ImportPhoto.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { pictures } from '#lib/import/pictures.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import type { ImportItem } from '#lib/import/shots.ts';
  import { tilePicture } from '#lib/import/tilePicture.svelte.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { Icon, IconButton } from '@immich/ui';
  import { mdiChevronLeft, mdiChevronRight, mdiImageOutline } from '@mdi/js';
  import { untrack } from 'svelte';

  let { scan, item }: { scan: CardScan; item: ImportItem } = $props();

  let shown = $state.raw<{ file: File; src: string | null } | null>(null);
  let playable = $state(true);

  const file = $derived(item.look.file);
  const src = $derived(shown?.file === file ? shown.src : pictures.held(item));
  const missing = $derived(shown?.file === file && shown.src === null);
  const unreachable = $derived(scan.removed && (!src || missing));
  const swipes = $derived(!item.video && !missing && !unreachable);
  const arrows = $derived(!layout.compact || !swipes);
  const edge =
    'absolute top-1/2 -translate-y-1/2 bg-black/40 text-white transition-opacity duration-base hover:bg-black/70 touch:size-11';

  const sides = ([-1, 1] as const).map((side) => ({
    side,
    picture: tilePicture(() => importView.near(side))
  }));
  const neighbours = $derived(
    sides
      .filter(({ side }) => importView.near(side))
      .map(({ side, picture }) => ({ side, src: picture.src }))
  );

  $effect(() => {
    if (scan.removed) return;
    const wanted = file;
    let made: string | null = null;
    let stopped = false;
    playable = true;
    void pictures.large(untrack(() => item)).then((found) => {
      if (stopped) {
        if (found) URL.revokeObjectURL(found);
        return;
      }
      made = found;
      shown = { file: wanted, src: found };
    });
    return () => {
      stopped = true;
      if (made) URL.revokeObjectURL(made);
    };
  });
</script>

<div class="relative flex min-h-0 min-w-0 flex-1">
  <SwipeTrack
    {neighbours}
    canStep={(delta) => importView.near(delta) !== null}
    current={() => importView.current?.id ?? null}
    step={importView.step}
    dismiss={importView.toGrid}
  >
    {#snippet children(stage)}
      <div class="h-full w-full {layout.compact ? '' : 'p-2'}">
        {#key item.id}
          {#if missing || unreachable || (item.video && !playable)}
            <div
              in:appear
              class="flex h-full flex-col items-center justify-center gap-2 text-sm text-dark/65"
            >
              <Icon icon={mdiImageOutline} size="40px" aria-hidden="true" />
              {unreachable
                ? 'The file can no longer be read.'
                : item.video
                  ? 'This browser cannot play the video.'
                  : 'The file holds no preview.'}
            </div>
          {:else if item.video}
            <video
              in:appear
              src={shown?.file === file ? shown.src : undefined}
              controls
              playsinline
              aria-label={item.name}
              class="h-full w-full object-contain"
              onerror={() => (playable = false)}
            >
              <track kind="captions" />
            </video>
          {:else if src}
            <ImportPhoto {src} alt={item.name} {stage} />
          {/if}
        {/key}
      </div>
    {/snippet}
  </SwipeTrack>
  {#if arrows && importView.near(-1)}
    <IconButton
      size="medium"
      variant="ghost"
      color="secondary"
      shape="round"
      class="{edge} left-2"
      icon={mdiChevronLeft}
      title={hint('Previous', 'importStep')}
      aria-label="Previous"
      onclick={() => importView.step(-1)}
    />
  {/if}
  {#if arrows && importView.near(1)}
    <IconButton
      size="medium"
      variant="ghost"
      color="secondary"
      shape="round"
      class="{edge} right-2"
      icon={mdiChevronRight}
      title={hint('Next', 'importStep')}
      aria-label="Next"
      onclick={() => importView.step(1)}
    />
  {/if}
</div>
