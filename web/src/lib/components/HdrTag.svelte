<script lang="ts">
  import { appear } from '#lib/motion/reveal.ts';

  let { class: className = '' }: { class?: string } = $props();
</script>

<span
  transition:appear
  class="inline-flex h-4.5 items-center rounded-md bg-dark px-1.5 text-micro font-semibold tracking-wide text-light {className}"
  data-hdr-badge
>
  HDR
</span>
