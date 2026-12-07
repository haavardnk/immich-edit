<script lang="ts">
  import type { ToolSelection } from '#lib/editor/toolSelection.svelte.ts';
  import { Button } from '@immich/ui';

  let { tools }: { tools: ToolSelection } = $props();
</script>

<Button
  size="tiny"
  variant="ghost"
  color="secondary"
  class="touch:h-11 touch:text-body touch:text-primary"
  aria-label="Check all"
  onclick={() => tools.setAll(true)}
>
  <span class="touch:hidden">Check all</span>
  <span class="hidden touch:inline">All</span>
</Button>
<Button
  size="tiny"
  variant="ghost"
  color="secondary"
  class="touch:h-11 touch:text-body touch:text-primary"
  aria-label="Check none"
  onclick={() => tools.setAll(false)}
>
  <span class="touch:hidden">Check none</span>
  <span class="hidden touch:inline">None</span>
</Button>
