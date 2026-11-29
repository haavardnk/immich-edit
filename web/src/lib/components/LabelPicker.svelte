<script lang="ts">
  import LabelSwatches from '#lib/components/LabelSwatches.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { LABEL_NAMES, type LabelColor } from '#lib/stores/labels.ts';
  import { labelLook } from '#lib/browse/bulk/bulkMarks.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { IconButton } from '@immich/ui';
  import type { Snippet } from 'svelte';

  let {
    label,
    onchange,
    disabled = false,
    size = 'tiny',
    class: className = '',
    canOpen,
    trigger: customTrigger
  }: {
    label: LabelColor | null;
    onchange: (color: LabelColor | null) => void;
    disabled?: boolean;
    size?: 'tiny' | 'small' | 'medium';
    class?: string;
    canOpen?: () => boolean;
    trigger?: Snippet<[Record<string, unknown>]>;
  } = $props();

  let open = $state(false);

  function setOpen(next: boolean): void {
    if (next && canOpen && !canOpen()) return;
    open = next;
  }

  function pick(color: LabelColor | null): void {
    open = false;
    onchange(color);
  }
</script>

<Popover
  {open}
  onOpenChange={setOpen}
  appearance="control"
  anchor="top"
  title="Colour label"
  tooltip={customTrigger
    ? undefined
    : hint(label ? `${LABEL_NAMES[label]} label` : 'Colour label', 'label')}
>
  {#snippet trigger(popoverProps)}
    {#if customTrigger}
      {@render customTrigger(popoverProps)}
    {:else}
      <IconButton
        {...popoverProps}
        {size}
        data-label={label ?? undefined}
        variant="ghost"
        color="secondary"
        class="{labelLook(label).tone} {className}"
        icon={labelLook(label).icon}
        title=""
        aria-label={label ? `${LABEL_NAMES[label]} label` : 'Colour label'}
        aria-expanded={open}
        {disabled}
      />
    {/if}
  {/snippet}
  <LabelSwatches {label} size={layout.mode === 'touch' ? 'large' : 'tiny'} onpick={pick} />
</Popover>
