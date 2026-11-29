<script lang="ts">
  import Popover from '#lib/components/Popover.svelte';
  import { Button, Icon } from '@immich/ui';
  import { mdiChevronDown } from '@mdi/js';
  import type { Snippet } from 'svelte';

  let {
    open,
    onOpenChange,
    label,
    icon,
    disabled = false,
    contentClass = 'w-60 py-1',
    children
  }: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    label: string;
    icon: string;
    disabled?: boolean;
    contentClass?: string;
    children: Snippet;
  } = $props();
</script>

<Popover {open} anchor="bottom" align="start" {onOpenChange} title={label} {contentClass}>
  {#snippet trigger(props)}
    <Button
      {...props}
      size="small"
      variant="ghost"
      color={open ? 'primary' : 'secondary'}
      class="shrink-0 gap-1.5 px-2.5 {open ? 'bg-primary/10' : ''}"
      aria-label={label}
      {disabled}
    >
      <Icon {icon} size="16px" class="shrink-0" aria-hidden="true" />
      <span>{label}</span>
      <Icon icon={mdiChevronDown} size="14px" class="shrink-0 opacity-60" aria-hidden="true" />
    </Button>
  {/snippet}
  {@render children()}
</Popover>
