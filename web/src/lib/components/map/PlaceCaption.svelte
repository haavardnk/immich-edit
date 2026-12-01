<script lang="ts">
  import type { Spot } from '#lib/api/places.ts';
  import { placeCaption } from '#lib/geotag/placeCaption.ts';

  let { count, spot }: { count: number; spot: Spot } = $props();
</script>

<p class="truncate text-caption text-dark/65 tabular-nums touch:text-label" data-place-caption>
  {placeCaption(count, spot)}
</p>
