<script lang="ts">
  import type { AssetFace } from '#lib/api/faces.ts';
  import { faceAvatar } from '#lib/panels/maskPeople.ts';
  import { Icon } from '@immich/ui';
  import { mdiAccountMultipleOutline } from '@mdi/js';

  let {
    assetId,
    face,
    icon = mdiAccountMultipleOutline,
    muted = false
  }: { assetId: string | null; face: AssetFace | null; icon?: string; muted?: boolean } = $props();

  const avatar = $derived(face && assetId ? faceAvatar(assetId, face) : null);
</script>

<span
  class="relative grid size-4.5 shrink-0 place-items-center overflow-hidden rounded-full touch:size-8 {face
    ? 'bg-light-200'
    : 'bg-ghost text-dark ring-1 ring-hairline ring-inset'} {muted ? 'opacity-50' : ''}"
  aria-hidden="true"
>
  {#if !face}
    <Icon {icon} size="12px" class="touch:size-4" />
  {:else if avatar?.kind === 'person'}
    <img src={avatar.src} alt="" loading="lazy" class="size-full object-cover" />
  {:else if avatar}
    <img
      src={avatar.src}
      alt=""
      loading="lazy"
      class="absolute max-w-none"
      style:left={avatar.left}
      style:top={avatar.top}
      style:width={avatar.width}
      style:height={avatar.height}
    />
  {/if}
</span>
