<script lang="ts">
  import { resizeGrid } from '#lib/browse/gridResize.ts';
  import { GRID_SIZE_OPTIONS } from '#lib/browse/viewOptions.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { browseView } from '#lib/stores/browseView.svelte.ts';
  import { Button } from '@immich/ui';
</script>

{#each GRID_SIZE_OPTIONS as opt (opt.value)}
  <Button
    size="tiny"
    variant={browseView.gridSize === opt.value ? 'filled' : 'ghost'}
    color={browseView.gridSize === opt.value ? 'primary' : 'secondary'}
    class="min-w-7 px-1.5 sm:min-w-8 sm:px-2 touch:h-11 touch:min-w-11"
    title={hint(opt.title, 'gridSize')}
    aria-label={opt.title}
    aria-pressed={browseView.gridSize === opt.value}
    onclick={() => resizeGrid(opt.value)}
  >
    {opt.label}
  </Button>
{/each}
