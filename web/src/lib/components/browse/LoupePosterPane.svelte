<script lang="ts">
  import { immichPreviewUrl } from '#lib/api/assets.ts';
  import { selectViewMode } from '#lib/browse/loupeNav.ts';
  import LoupePaneBadges from '#lib/components/browse/LoupePaneBadges.svelte';
  import TileVideoBadge from '#lib/components/browse/tile/TileVideoBadge.svelte';
  import { IconButton } from '@immich/ui';
  import { mdiPlay } from '@mdi/js';

  let {
    assetId,
    thumbhash = null,
    checksum = null,
    alt,
    duration,
    focused = false,
    badge,
    caption,
    rejected = false,
    onFocus
  }: {
    assetId: string;
    thumbhash?: string | null;
    checksum?: string | null;
    alt: string;
    duration: number | null;
    focused?: boolean;
    badge?: string;
    caption?: string;
    rejected?: boolean;
    onFocus?: () => void;
  } = $props();

  function play(): void {
    onFocus?.();
    selectViewMode('single');
  }
</script>

<div
  role="group"
  aria-label={alt}
  data-testid="loupe-poster-pane"
  class="no-callout relative flex min-h-0 min-w-0 flex-1 items-center justify-center overflow-hidden rounded-sm border-2 bg-image-canvas transition-colors duration-fast {focused
    ? 'border-primary'
    : 'border-white/20 hover:border-white/35'}"
  onpointerdown={() => onFocus?.()}
>
  <LoupePaneBadges {badge} {caption} {rejected} {focused} />
  <img
    src={immichPreviewUrl({ id: assetId, thumbhash, checksum })}
    {alt}
    draggable="false"
    class="pointer-events-none absolute inset-0 h-full w-full object-contain select-none {rejected
      ? 'opacity-40 grayscale'
      : ''}"
  />
  <IconButton
    type="button"
    size="giant"
    variant="ghost"
    color="secondary"
    shape="round"
    class="relative bg-black/55 text-white hover:bg-black/75 touch:size-14"
    icon={mdiPlay}
    title="Play in Single view"
    aria-label="Play in Single view"
    onclick={play}
  />
  <div class="pointer-events-none absolute right-2 bottom-2 text-white">
    <TileVideoBadge {duration} />
  </div>
</div>
