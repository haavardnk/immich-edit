<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    edge,
    concealed,
    onwake,
    onheight,
    children
  }: {
    edge: 'top' | 'bottom';
    concealed: boolean;
    onwake: () => void;
    onheight?: (height: number) => void;
    children: Snippet;
  } = $props();

  let height = $state(0);
  const top = $derived(edge === 'top');

  $effect(() => {
    onheight?.(height);
  });
</script>

<div
  role="presentation"
  data-immersive-chrome={edge}
  bind:clientHeight={height}
  class="dark absolute inset-x-0 z-20 text-dark transition-opacity duration-base ease-standard motion-safe:transition-[opacity,translate] {top
    ? 'top-0'
    : 'bottom-0 pb-(--safe-bottom)'} {concealed
    ? `pointer-events-none opacity-0 ${top ? '-translate-y-2' : 'translate-y-2'}`
    : ''}"
  inert={concealed}
  onpointerdown={onwake}
>
  <div
    aria-hidden="true"
    class="pointer-events-none absolute inset-0 -z-10 from-black/70 to-transparent {top
      ? 'bg-linear-to-b'
      : 'bg-linear-to-t'}"
  ></div>
  {@render children()}
</div>
