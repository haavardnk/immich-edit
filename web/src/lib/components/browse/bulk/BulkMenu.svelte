<script lang="ts">
  import { SPLIT } from '#lib/browse/bulk/bulkBarFit.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import Popover from '#lib/components/Popover.svelte';
  import { chipMenu } from '#lib/components/chips/chipStyles.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiChevronDown } from '@mdi/js';
  import type { Snippet } from 'svelte';

  let {
    open,
    onOpenChange,
    label,
    icon,
    disabled = false,
    blocked = false,
    contentClass = 'w-60 py-1',
    children
  }: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    label: string;
    icon: string;
    disabled?: boolean;
    blocked?: boolean;
    contentClass?: string;
    children: Snippet;
  } = $props();
</script>

<Popover
  {open}
  anchor="bottom"
  align="start"
  {onOpenChange}
  title={label}
  subtitle={countOf(bulkScope.targetCount, 'photo')}
  {contentClass}
>
  {#snippet trigger(props)}
    {#if layout.mode === 'touch'}
      <button
        {...props}
        type="button"
        class="{chipMenu} {SPLIT.fill} {blocked ? 'opacity-50' : ''}"
        aria-label={label}
        aria-disabled={blocked || undefined}
        {disabled}
      >
        <span class="truncate">{label}</span>
        <Icon icon={mdiChevronDown} size="1.15em" class="shrink-0 opacity-60" aria-hidden="true" />
      </button>
    {:else}
      <Button
        {...props}
        size="small"
        variant="ghost"
        color={open ? 'primary' : 'secondary'}
        class="shrink-0 gap-1.5 px-2.5 {open ? 'bg-primary/10' : ''}"
        aria-label={label}
        disabled={disabled || blocked}
      >
        <Icon {icon} size="16px" class="shrink-0" aria-hidden="true" />
        <span>{label}</span>
        <Icon icon={mdiChevronDown} size="14px" class="shrink-0 opacity-60" aria-hidden="true" />
      </Button>
    {/if}
  {/snippet}
  {@render children()}
</Popover>
