<script lang="ts">
  let { summary, replaces }: { summary: string; replaces: boolean } = $props();
</script>

{#if replaces}
  <span class="text-warning-800">Replaces original</span>{` · ${summary}`}
{:else}
  {summary}
{/if}
