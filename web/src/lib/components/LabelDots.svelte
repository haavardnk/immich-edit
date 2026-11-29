<script lang="ts">
  import {
    LABEL_COLORS,
    LABEL_NAMES,
    LABEL_TEXT,
    labelKey,
    type LabelColor
  } from '#lib/stores/labels.ts';
  import { IconButton } from '@immich/ui';
  import { mdiCircle, mdiCircleSlice8 } from '@mdi/js';

  let {
    label,
    onpick,
    disabled = false,
    size = 'tiny',
    class: className = ''
  }: {
    label: LabelColor | null;
    onpick: (color: LabelColor) => void;
    disabled?: boolean;
    size?: 'tiny' | 'small' | 'medium' | 'large';
    class?: string;
  } = $props();

  function title(color: LabelColor): string {
    const key = labelKey(color);
    return key ? `${LABEL_NAMES[color]} label (${key})` : `${LABEL_NAMES[color]} label`;
  }
</script>

{#each LABEL_COLORS as color (color)}
  <IconButton
    {size}
    variant="ghost"
    color="secondary"
    class="{LABEL_TEXT[color]} {className}"
    icon={label === color ? mdiCircleSlice8 : mdiCircle}
    title={title(color)}
    aria-label={`${LABEL_NAMES[color]} label`}
    aria-pressed={label === color}
    {disabled}
    onclick={() => onpick(color)}
  />
{/each}
