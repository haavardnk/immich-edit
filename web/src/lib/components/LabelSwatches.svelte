<script lang="ts">
  import LabelDots from '#lib/components/LabelDots.svelte';
  import type { LabelColor } from '#lib/stores/labels.ts';
  import { IconButton } from '@immich/ui';
  import { mdiCircleOffOutline } from '@mdi/js';

  let {
    label,
    onpick,
    size = 'tiny'
  }: {
    label: LabelColor | null;
    onpick: (color: LabelColor | null) => void;
    size?: 'tiny' | 'large';
  } = $props();
</script>

<LabelDots {label} {size} {onpick} />
<IconButton
  {size}
  variant="ghost"
  color="secondary"
  icon={mdiCircleOffOutline}
  title="No label"
  aria-label="No label"
  aria-pressed={label === null}
  onclick={() => onpick(null)}
/>
