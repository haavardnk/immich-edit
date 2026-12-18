<script lang="ts">
  import HdrTag from '#lib/components/HdrTag.svelte';

  let {
    text,
    hdr = false,
    class: className = ''
  }: { text: string; hdr?: boolean; class?: string } = $props();
</script>

<div class="pointer-events-none absolute top-2.5 flex max-w-[45%] items-center gap-1.5 {className}">
  <span
    data-compare-label
    class="min-w-0 truncate rounded-full bg-black/55 px-2 py-0.5 text-caption font-medium text-white"
  >
    {text}
  </span>
  {#if hdr}
    <HdrTag class="shrink-0" />
  {/if}
</div>
