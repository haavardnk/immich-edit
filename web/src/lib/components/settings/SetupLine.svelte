<script lang="ts">
  import { copyText } from '#lib/utils/copyText.ts';
  import { IconButton } from '@immich/ui';
  import { mdiContentCopy } from '@mdi/js';
  import type { Snippet } from 'svelte';

  let { copy, name, children }: { copy: string; name: string; children: Snippet } = $props();
</script>

<div
  class="@container flex items-center gap-2 rounded-lg bg-light py-1 ps-3 pe-1 font-mono text-xs text-light-950"
>
  <code class="min-w-0 flex-1 wrap-anywhere @max-[17rem]:text-micro">{@render children()}</code>
  <IconButton
    size="tiny"
    variant="ghost"
    color="secondary"
    class="shrink-0 touch:size-11"
    icon={mdiContentCopy}
    title="Copy"
    aria-label={`Copy the ${name}`}
    onclick={() => void copyText(copy, name)}
  />
</div>
