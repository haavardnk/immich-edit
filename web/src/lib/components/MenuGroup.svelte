<script lang="ts">
  import type { Snippet } from 'svelte';

  let { label, children }: { label: string; children: Snippet } = $props();
</script>

<div
  class="flex flex-col touch:not-last:[&>[data-menu-row]:last-child]:border-b"
  role="group"
  aria-label={label}
>
  {@render children()}
</div>
