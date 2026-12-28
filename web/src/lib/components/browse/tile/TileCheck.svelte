<script lang="ts">
  import { Icon } from '@immich/ui';
  import { mdiCheck } from '@mdi/js';

  let {
    marked,
    pressed,
    label,
    class: className = '',
    onclick
  }: {
    marked: boolean;
    pressed: boolean;
    label: string;
    class?: string;
    onclick: (event: MouseEvent) => void;
  } = $props();
</script>

{#if marked && !pressed}
  <div class="pointer-events-none absolute inset-0 bg-primary/25" aria-hidden="true"></div>
{/if}
<button
  type="button"
  {onclick}
  aria-label={label}
  aria-pressed={pressed}
  class="absolute top-2 left-2 flex size-6 items-center justify-center rounded-full border-2 border-white bg-black/35 text-white drop-shadow-md transition-[opacity,background-color,border-color,transform] duration-fast hover:scale-105 focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary {className}"
  class:border-primary={marked}
  class:bg-primary={marked}
>
  {#if marked}
    <Icon icon={mdiCheck} size="16px" aria-hidden="true" />
  {/if}
</button>
