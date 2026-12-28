<script lang="ts">
  import type { ImportItem } from '#lib/import/shots.ts';
  import { tilePicture } from '#lib/import/tilePicture.svelte.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { Icon } from '@immich/ui';
  import { mdiCheckCircle } from '@mdi/js';

  let { item, checked }: { item: ImportItem; checked: boolean } = $props();

  const picture = tilePicture(() => item);
</script>

{#if picture.src}
  <img
    in:appear
    src={picture.src}
    alt=""
    draggable="false"
    class="h-full w-full object-cover transition-opacity duration-base {checked
      ? ''
      : 'opacity-35'}"
  />
{/if}
{#if checked}
  <span class="absolute top-0.5 left-0.5 text-primary drop-shadow-md" transition:appear>
    <Icon icon={mdiCheckCircle} size="14px" aria-hidden="true" />
  </span>
{/if}
